#![cfg(all(feature = "std", feature = "validated-thing"))]
//! Public preparation accounting; this test Binding performs no native I/O.
use clinkz_wot_core::{consumer_action::*, host_accounts::*, security::SecurityRequirement, *};
use clinkz_wot_foundation::*;
use clinkz_wot_planning::open_consumer::*;
use clinkz_wot_td::thing::Thing;
use serde_json::{Value, json};
use std::{
    any::Any,
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

struct Compiler {
    calls: Arc<AtomicUsize>,
    temporary_bytes: u64,
}
impl ConsumerActionPreparation for Compiler {
    fn binding(&self) -> BindingId {
        BindingId::new(1)
    }
    fn bounds(&self) -> ConsumerPreparationBounds {
        ConsumerPreparationBounds {
            work: 1,
            temporary_bytes: self.temporary_bytes,
            retained_bytes: 0,
        }
    }
    fn compile_action(
        &self,
        input: ConsumerActionPreparationInput<'_>,
    ) -> CoreResult<Option<Box<dyn ConsumerActionProgram>>> {
        assert_eq!(input.operation, Operation::InvokeAction);
        self.calls.fetch_add(1, Ordering::Relaxed);
        let scratch = vec![0xa5_u8; self.temporary_bytes as usize];
        std::hint::black_box(&scratch);
        Ok(Some(Box::new(Mapping)))
    }
}
struct Mapping;
impl ConsumerActionProgram for Mapping {
    fn operation(&self) -> Operation {
        Operation::InvokeAction
    }
    fn native_definition(&self) -> &dyn Any {
        self
    }
}
fn registry(count: &Arc<AtomicUsize>, temporary_bytes: u64) -> ConsumerActionRegistry {
    ConsumerActionRegistry::try_new_fixed(vec![ConsumerActionRegistration::new(
        Compiler {
            calls: count.clone(),
            temporary_bytes,
        },
        |_| true,
    )])
    .unwrap()
}
fn prepare(
    registry: &ConsumerActionRegistry,
    media: &str,
    limits: &ResourceLimits,
    bank: Arc<HostResourceAccounts>,
) -> CoreResult<ConsumerActionDefinition> {
    let thing: Thing = serde_json::from_value(serde_json::json!({
        "@context":"https://www.w3.org/2022/wot/td/v1.1", "title":"media backing",
        "security":["n"], "securityDefinitions":{"n":{"scheme":"nosec"}},
        "actions":{"run":{"synchronous":false,"forms":[{
            "href":"test://action/run", "op":"invokeaction", "contentType":media
        }]}}
    }))
    .unwrap();
    let mut work = WorkClass::ALL
        .into_iter()
        .fold(WorkBudget::new(), |b, w| b.with_remaining(w, 1_000_000));
    registry.prepare_action(
        &thing,
        "run",
        ConsumerActionSelectors::default(),
        limits,
        bank,
        &mut work,
    )
}
fn large_media() -> String {
    format!(
        "application/json;profile=\"https://example.com/{}\"",
        "a".repeat(4096)
    )
}
fn live(bank: &HostResourceAccounts) -> u64 {
    bank.account(ResourceKind::EngineLiveBytesGlobalMax).used()
}
fn clean(bank: &HostResourceAccounts) {
    for k in ResourceKind::ALL {
        assert_eq!(bank.account(k).used(), 0, "{k:?}");
    }
}
fn measure(media: &str) -> (u64, u64) {
    let definition_bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let count = Arc::new(AtomicUsize::new(0));
    let registry = registry(&count, 0);
    let definition = prepare(
        &registry,
        media,
        GatewayDefaultV1::LIMITS,
        definition_bank.clone(),
    )
    .unwrap();
    assert_eq!(&*definition.input().invoke.request_media, media);
    assert_eq!(count.load(Ordering::Relaxed), 1);
    let charge = live(&definition_bank);
    drop(registry);
    assert_eq!(live(&definition_bank), charge);
    drop(definition);
    clean(&definition_bank);
    (
        charge,
        definition_bank
            .account(ResourceKind::EngineLiveBytesGlobalMax)
            .peak(),
    )
}
#[test]
fn copied_media_snapshot_has_independent_definition_funding() {
    let short = "application/json";
    let large = large_media();
    assert!(large.len() > 4096);
    let (small_charge, _) = measure(short);
    let (large_charge, _) = measure(&large);
    assert_eq!(
        large_charge - small_charge,
        (large.len() - short.len()) as u64
    );
    assert!(large_charge >= large.len() as u64);
}
#[test]
fn unfunded_media_copy_refuses_before_compilation_and_refunds_partial_preparation() {
    let large = large_media();
    let (required, _) = measure(&large);
    let (_, smaller_peak) = measure("application/json");
    let limits = GatewayDefaultV1::LIMITS
        .clone()
        .with_limit(ResourceKind::EngineLiveBytesGlobalMax, Some(smaller_peak));
    let definition_bank = Arc::new(HostResourceAccounts::new(&limits));
    let count = Arc::new(AtomicUsize::new(0));
    let registry = registry(&count, 0);
    let result = prepare(&registry, &large, &limits, definition_bank.clone());
    assert!(matches!(result, Err(CoreError::LimitExceeded {
        resource: ResourceKind::EngineLiveBytesGlobalMax, requested: Some(bytes), ..
    }) if bytes == required));
    assert_eq!(
        count.load(Ordering::Relaxed),
        0,
        "reserve the copy before native compilation/allocation"
    );
    clean(&definition_bank);
}

#[test]
fn native_scratch_fits_beside_td_selection_and_retained_backing() {
    let base = GatewayDefaultV1::LIMITS.clone().with_limit(
        ResourceKind::AdmissionTemporaryBytesPerOperationMax,
        Some(1 << 20),
    );
    for kind in [
        ResourceKind::AdmissionTemporaryBytesPerOperationMax,
        ResourceKind::AdmissionTemporaryBytesGlobalMax,
        ResourceKind::PeakLiveBytesPerAdmissionMax,
        ResourceKind::AdmissionPeakLiveBytesGlobalMax,
    ] {
        let ceiling = 64 * 1024;
        let limits = base.clone().with_limit(kind, Some(ceiling));
        let bank = Arc::new(HostResourceAccounts::new(&limits));
        let count = Arc::new(AtomicUsize::new(0));
        let attempt = |native_bytes| {
            let registry = registry(&count, native_bytes);
            prepare(&registry, "application/json", &limits, bank.clone())
        };
        let probe = 128 * 1024;
        let available = match attempt(probe) {
            Err(CoreError::LimitExceeded {
                resource,
                limit,
                requested: Some(bytes),
                ..
            }) => {
                assert_eq!((resource, bytes), (kind, probe));
                limit
            }
            _ => panic!(
                "compiler scratch must fit beside the TD and selection storage under {kind:?}"
            ),
        };
        assert!(available > 0 && available < ceiling);
        assert!(
            matches!(attempt(available + 1), Err(CoreError::LimitExceeded {resource, limit, ..}) if resource == kind && limit == available)
        );
        assert_eq!(count.load(Ordering::Relaxed), 0);
        clean(&bank);
        // Retained candidates still need rollback scratch as their index
        // grows. Measure the largest complete admission under the same cap.
        let (mut low, mut high) = (0, available);
        while low < high {
            let mid = low + (high - low).div_ceil(2);
            match attempt(mid) {
                Ok(_) => low = mid,
                Err(CoreError::LimitExceeded { resource, .. }) if resource == kind => {
                    high = mid - 1
                }
                Err(error) => panic!("{error:?}"),
            }
            clean(&bank);
        }
        assert!(low > 0);
        let calls = count.load(Ordering::Relaxed);
        drop(attempt(low).unwrap());
        assert_eq!(count.load(Ordering::Relaxed), calls + 1);
        assert!(
            matches!(attempt(low + 1), Err(CoreError::LimitExceeded {resource, ..}) if resource == kind)
        );
        clean(&bank);
    }
}

#[test]
fn increasing_the_scratch_ceiling_preserves_a_fit_in_an_occupied_bank() {
    use ResourceKind::*;
    let limits = GatewayDefaultV1::LIMITS
        .clone()
        .with_limit(EngineLiveBytesGlobalMax, Some(64 << 10))
        .with_limit(AdmissionPeakLiveBytesGlobalMax, Some(64 << 10));
    let count = Arc::new(AtomicUsize::new(0));
    let registry = registry(&count, 1024);
    let mut peaks = Vec::new();
    for ceiling in [48 << 10, 1 << 20] {
        let bank = Arc::new(HostResourceAccounts::new(&limits));
        let other = bank.reserve(AdmissionPeakLiveBytesGlobalMax, 1024).unwrap();
        let limits = limits
            .clone()
            .with_limit(AdmissionTemporaryBytesPerOperationMax, Some(ceiling));
        let definition = prepare(&registry, "application/json", &limits, bank.clone()).unwrap();
        assert_eq!(bank.account(AdmissionPeakLiveBytesGlobalMax).used(), 1024);
        assert_eq!(bank.account(AdmissionTemporaryBytesGlobalMax).used(), 0);
        assert!(live(&bank) > 0);
        peaks.push(bank.account(EngineLiveBytesGlobalMax).peak());
        drop((definition, other));
        clean(&bank);
    }
    assert_eq!(peaks[0], peaks[1]);
    assert_eq!(count.load(Ordering::Relaxed), 2);
    drop(registry);
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Branch {
    operation: Operation,
    form: u32,
    protected: bool,
}
type ContinuationLog = Rc<RefCell<Vec<(u8, u8)>>>;
const INVOKE_ROLLBACK_BYTES: u64 = 32 << 10;

#[derive(Clone)]
struct InvokeRollback {
    bank: Arc<HostResourceAccounts>,
    observed: Rc<Cell<Option<(u64, u64)>>>,
}

struct BranchProgram {
    operation: Operation,
    token: u8,
    probes: Option<ContinuationLog>,
    invoke_rollback: Option<InvokeRollback>,
}
impl Drop for BranchProgram {
    fn drop(&mut self) {
        if let Some(rollback) = &self.invoke_rollback {
            let scratch = rollback
                .bank
                .account(ResourceKind::AdmissionTemporaryBytesGlobalMax)
                .used();
            let slots = rollback.bank.account(ResourceKind::CleanupItemsMax).used();
            rollback.observed.set(Some((scratch, slots)));
            let temporary = vec![0xa5_u8; INVOKE_ROLLBACK_BYTES as usize];
            std::hint::black_box(&temporary);
        }
    }
}
impl ConsumerActionProgram for BranchProgram {
    fn operation(&self) -> Operation {
        self.operation
    }
    fn native_definition(&self) -> &dyn Any {
        self
    }
    fn supports_continuation(&self, invoke: &dyn ConsumerActionProgram) -> CoreResult<()> {
        if invoke
            .native_definition()
            .downcast_ref::<Self>()
            .is_some_and(|origin| {
                if let Some(probes) = &self.probes {
                    probes.borrow_mut().push((self.token, origin.token));
                }
                origin.operation == Operation::InvokeAction
                    && (origin.token == self.token || self.token == u8::MAX)
            })
        {
            Ok(())
        } else {
            Err(CoreError::UnsupportedOperation(ErrorContext::new(
                ErrorPhase::Binding,
                RetryClass::Never,
            )))
        }
    }
}
type BranchLog = Rc<RefCell<Vec<Branch>>>;
struct BranchCompiler<F> {
    binding: BindingId,
    calls: BranchLog,
    continuation_probes: Option<ContinuationLog>,
    invoke_rollback: Option<InvokeRollback>,
    compile: F,
}
impl<F: Fn(Branch, &SecurityRequirement) -> CoreResult<Option<u8>>> ConsumerActionPreparation
    for BranchCompiler<F>
{
    fn binding(&self) -> BindingId {
        self.binding
    }
    fn bounds(&self) -> ConsumerPreparationBounds {
        let temporary_bytes = INVOKE_ROLLBACK_BYTES * u64::from(self.invoke_rollback.is_some());
        ConsumerPreparationBounds {
            work: 32,
            temporary_bytes,
            retained_bytes: 64 + temporary_bytes,
        }
    }
    fn compile_action(
        &self,
        input: ConsumerActionPreparationInput<'_>,
    ) -> CoreResult<Option<Box<dyn ConsumerActionProgram>>> {
        let branch = Branch {
            operation: input.operation,
            form: input.form,
            protected: *input.requirements.security != SecurityRequirement::NOSEC,
        };
        self.calls.borrow_mut().push(branch);
        Ok(
            (self.compile)(branch, input.requirements.security)?.map(|token| {
                Box::new(BranchProgram {
                    operation: branch.operation,
                    token,
                    probes: self.continuation_probes.clone(),
                    invoke_rollback: if branch.operation == Operation::InvokeAction {
                        self.invoke_rollback.clone()
                    } else {
                        None
                    },
                }) as Box<dyn ConsumerActionProgram>
            }),
        )
    }
}

fn branch_target(
    id: u32,
    calls: &BranchLog,
    compile: impl Fn(Branch) -> CoreResult<Option<u8>> + 'static,
    supports: impl Fn(ConsumerActionRequirements<'_>) -> bool + 'static,
) -> ConsumerActionRegistration {
    ConsumerActionRegistration::new(
        BranchCompiler {
            binding: BindingId::new(id),
            calls: calls.clone(),
            continuation_probes: None,
            invoke_rollback: None,
            compile: move |branch, _: &SecurityRequirement| compile(branch),
        },
        supports,
    )
}
fn branch_form(operation: &str, security: &str) -> Value {
    json!({ "href": "test://action/run", "op": operation, "security": [security] })
}
fn branch_td(forms: impl IntoIterator<Item = Value>) -> Thing {
    serde_json::from_value(branch_document(forms)).unwrap()
}
fn branch_document(forms: impl IntoIterator<Item = Value>) -> Value {
    json!({
        "@context":"https://www.w3.org/2022/wot/td/v1.1", "title":"Action security branches",
        "security":["n"], "securityDefinitions":{
            "n":{"scheme":"nosec"}, "unavailable":{"scheme":"auto"},
            "key":{"scheme":"apikey","in":"header","name":"X-Action-Key"},
            "either":{"scheme":"combo","oneOf":["n","key"]},
            "unavailableFirst":{"scheme":"combo","oneOf":["unavailable","n"]}
        },
        "actions":{"run":{"forms":forms.into_iter().collect::<Vec<_>>()}}
    })
}
fn branch_work(lowerings: u64) -> WorkBudget {
    WorkClass::ALL
        .into_iter()
        .fold(WorkBudget::new(), |work, class| {
            work.with_remaining(class, 1_000_000)
        })
        .with_remaining(WorkClass::BindingPolls, lowerings * 32)
}
fn binding_error() -> CoreError {
    CoreError::Binding(ErrorContext::new(ErrorPhase::Binding, RetryClass::Never))
}

#[test]
fn unavailable_security_branches_spend_no_target_credit() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    for strict in [false, true] {
        let calls = BranchLog::default();
        let supports = Rc::new(RefCell::new(Vec::new()));
        let target = branch_target(1, &calls, |_| Ok(Some(0)), {
            let supports = supports.clone();
            move |requirements| {
                let executable = requirements.security.is_conjunction();
                supports.borrow_mut().push(executable);
                !strict || executable
            }
        });
        let registry = ConsumerActionRegistry::try_new_fixed(vec![target]).unwrap();
        let definition = registry
            .prepare_action(
                &branch_td([branch_form("invokeaction", "unavailableFirst")]),
                "run",
                Default::default(),
                GatewayDefaultV1::LIMITS,
                bank.clone(),
                &mut branch_work(1),
            )
            .unwrap();
        assert_eq!(
            definition.input().invoke.security,
            SecurityRequirement::NOSEC
        );
        assert_eq!(supports.borrow().as_slice(), [true]);
        assert_eq!(calls.borrow().len(), 1);
        drop(definition);
        clean(&bank);

        let mut work = branch_work(0).with_remaining(WorkClass::ProviderProbes, 2);
        assert!(matches!(
            registry.prepare_action(
                &branch_td([branch_form("invokeaction", "unavailable")]),
                "run",
                Default::default(),
                GatewayDefaultV1::LIMITS,
                bank.clone(),
                &mut work,
            ),
            Err(CoreError::UnsupportedOperation(_))
        ));
        assert_eq!(supports.borrow().as_slice(), [true]);
        assert_eq!(calls.borrow().len(), 1);
        clean(&bank);
    }
}

#[test]
fn a_settled_tuple_skips_lower_branches_with_exact_or_excess_credit() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    for operations in [
        &["invokeaction", "queryaction"][..],
        &["invokeaction", "queryaction", "cancelaction"][..],
    ] {
        let td = branch_td(operations.iter().map(|op| branch_form(op, "either")));
        let calls = BranchLog::default();
        let registry = ConsumerActionRegistry::try_new_fixed(vec![branch_target(
            1,
            &calls,
            |branch| {
                if branch.protected {
                    Err(binding_error())
                } else {
                    Ok(Some(1))
                }
            },
            |_| true,
        )])
        .unwrap();
        for credit in [operations.len() as u64, 20] {
            calls.borrow_mut().clear();
            drop(
                registry
                    .prepare_action(
                        &td,
                        "run",
                        Default::default(),
                        GatewayDefaultV1::LIMITS,
                        bank.clone(),
                        &mut branch_work(credit),
                    )
                    .unwrap(),
            );
            assert_eq!(calls.borrow().len(), operations.len());
            assert!(calls.borrow().iter().all(|branch| !branch.protected));
            clean(&bank);
        }
    }
}

#[test]
fn a_later_origin_resumes_a_cached_control_at_its_unexamined_branch() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let td = branch_td([
        branch_form("invokeaction", "n"),
        branch_form("invokeaction", "n"),
        branch_form("queryaction", "either"),
        branch_form("cancelaction", "n"),
    ]);
    let calls = BranchLog::default();
    let registry = ConsumerActionRegistry::try_new_fixed(vec![branch_target(
        1,
        &calls,
        |branch| {
            Ok(Some(match branch.operation {
                Operation::InvokeAction => branch.form as u8,
                Operation::QueryAction => u8::from(branch.protected),
                Operation::CancelAction => 1,
                _ => unreachable!(),
            }))
        },
        |_| true,
    )])
    .unwrap();
    let definition = registry
        .prepare_action(
            &td,
            "run",
            Default::default(),
            GatewayDefaultV1::LIMITS,
            bank.clone(),
            &mut branch_work(5),
        )
        .unwrap();
    assert_eq!(definition.input().invoke.form, 1);
    assert_ne!(
        definition.input().query.as_ref().unwrap().security,
        SecurityRequirement::NOSEC
    );
    let order: Vec<_> = calls
        .borrow()
        .iter()
        .map(|branch| (branch.form, branch.protected))
        .collect();
    assert_eq!(
        order,
        [(0, false), (2, false), (3, false), (1, false), (2, true)]
    );
    drop(definition);
    clean(&bank);
}

#[test]
fn another_invoke_branch_can_expose_a_distinct_control_assignment() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let td = branch_td([
        branch_form("invokeaction", "either"),
        branch_form("queryaction", "n"),
    ]);
    let calls = BranchLog::default();
    let registry = ConsumerActionRegistry::try_new_fixed(vec![
        branch_target(
            1,
            &calls,
            |branch| {
                Ok((branch.operation == Operation::InvokeAction)
                    .then_some(u8::from(branch.protected)))
            },
            |_| true,
        ),
        branch_target(
            2,
            &calls,
            |branch| Ok((branch.operation == Operation::QueryAction).then_some(0)),
            |_| true,
        ),
        branch_target(
            3,
            &calls,
            |branch| Ok((branch.operation == Operation::QueryAction).then_some(1)),
            |_| true,
        ),
    ])
    .unwrap();
    let selectors = ConsumerActionSelectors {
        invoke: ConsumerSelector {
            binding: Some(BindingId::new(1)),
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(matches!(
        registry.prepare_action(
            &td,
            "run",
            selectors,
            GatewayDefaultV1::LIMITS,
            bank.clone(),
            &mut branch_work(5),
        ),
        Err(CoreError::Selection {
            reason: SelectionFailureReason::AmbiguousBindingOwner,
            ..
        })
    ));
    clean(&bank);
}

#[test]
fn an_earlier_control_form_checks_a_needed_invoke_branch_before_falling_back() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let td = branch_td([
        branch_form("invokeaction", "either"),
        branch_form("queryaction", "n"),
        branch_form("queryaction", "n"),
    ]);
    for fail_required_branch in [false, true] {
        let calls = BranchLog::default();
        let target = branch_target(
            1,
            &calls,
            move |branch| match branch.form {
                0 if branch.protected && fail_required_branch => Err(binding_error()),
                0 => Ok(Some(u8::from(branch.protected))),
                1 => Ok(Some(1)),
                _ => panic!("a later Form cannot improve the earlier tuple"),
            },
            |_| true,
        );
        let registry = ConsumerActionRegistry::try_new_fixed(vec![target]).unwrap();
        let result = registry.prepare_action(
            &td,
            "run",
            Default::default(),
            GatewayDefaultV1::LIMITS,
            bank.clone(),
            &mut branch_work(4),
        );
        if fail_required_branch {
            assert!(matches!(result, Err(CoreError::Binding(_))));
        } else {
            let definition = result.unwrap();
            assert_ne!(
                definition.input().invoke.security,
                SecurityRequirement::NOSEC
            );
            assert_eq!(definition.input().query.as_ref().unwrap().form, 1);
        }
        let order: Vec<_> = calls
            .borrow()
            .iter()
            .map(|branch| (branch.form, branch.protected))
            .collect();
        assert_eq!(order, [(0, false), (1, false), (0, true)]);
        clean(&bank);
    }
}

#[test]
fn exhaustive_control_rejection_releases_an_invoke_before_its_next_branch() {
    for with_cancel in [false, true] {
        let slots = 2 + u64::from(with_cancel);
        let limits = GatewayDefaultV1::LIMITS
            .clone()
            .with_limit(ResourceKind::CleanupItemsMax, Some(slots));
        let bank = Arc::new(HostResourceAccounts::new(&limits));
        let mut forms = vec![
            branch_form("invokeaction", "either"),
            branch_form("queryaction", "n"),
        ];
        if with_cancel {
            forms.push(branch_form("cancelaction", "n"));
        }
        let calls = BranchLog::default();
        let registry = ConsumerActionRegistry::try_new_fixed(vec![branch_target(
            1,
            &calls,
            move |branch| {
                Ok(Some(match branch.operation {
                    Operation::InvokeAction => u8::from(branch.protected),
                    Operation::QueryAction if with_cancel => u8::MAX,
                    _ => 1,
                }))
            },
            |_| true,
        )])
        .unwrap();
        let prepared = registry
            .prepare_action(
                &branch_td(forms),
                "run",
                Default::default(),
                &limits,
                bank.clone(),
                &mut branch_work(slots + 1),
            )
            .unwrap();
        assert_eq!(prepared.input().invoke.form, 0);
        assert_ne!(prepared.input().invoke.security, SecurityRequirement::NOSEC);
        assert_eq!(bank.account(ResourceKind::CleanupItemsMax).peak(), slots);
        assert_eq!(calls.borrow().len() as u64, slots + 1);
        drop(prepared);
        clean(&bank);
    }
}

#[test]
fn query_rejection_releases_an_invoke_before_compiling_cancel() {
    release_invoke_before_next_control_form(false);
}

#[test]
fn cancel_rejection_releases_an_invoke_before_compiling_a_later_query() {
    release_invoke_before_next_control_form(true);
}

fn release_invoke_before_next_control_form(later_query: bool) {
    let slots = 3 + u64::from(later_query);
    let limits = GatewayDefaultV1::LIMITS
        .clone()
        .with_limit(ResourceKind::CleanupItemsMax, Some(slots));
    let mut forms = vec![
        branch_form("invokeaction", "n"),
        branch_form("queryaction", "n"),
    ];
    if later_query {
        forms.push(branch_form("queryaction", "n"));
    }
    forms.push(branch_form("cancelaction", "n"));
    let td = branch_td(forms);
    let winner = if later_query { 1 } else { 2 };

    for bindings in [[1, 2], [2, 1]] {
        let bank = Arc::new(HostResourceAccounts::new(&limits));
        let rollback = InvokeRollback {
            bank: bank.clone(),
            observed: Rc::new(Cell::new(None)),
        };
        let targets = bindings.map(|id| {
            let observed = rollback.observed.clone();
            ConsumerActionRegistration::new(
                BranchCompiler {
                    binding: BindingId::new(id),
                    calls: BranchLog::default(),
                    continuation_probes: None,
                    invoke_rollback: (id != winner).then(|| rollback.clone()),
                    compile: move |branch: Branch, _: &SecurityRequirement| {
                        // Form 2 is the next Cancel in the first case and
                        // the fallback Query after Cancel in the second.
                        if branch.form == 2 {
                            let (scratch, held_slots) = observed.get().expect("Invoke retired");
                            assert!(scratch >= INVOKE_ROLLBACK_BYTES);
                            assert_eq!(held_slots, slots);
                        }
                        Ok(Some(match branch.operation {
                            Operation::InvokeAction => (id - 1) as u8,
                            Operation::QueryAction if branch.form == 1 => 1,
                            _ => u8::from(!later_query),
                        }))
                    },
                },
                move |requirements| id == 2 || requirements.operation == Operation::InvokeAction,
            )
        });
        let registry = ConsumerActionRegistry::try_new_fixed(Vec::from(targets)).unwrap();
        let prepared = registry
            .prepare_action(
                &td,
                "run",
                Default::default(),
                &limits,
                bank.clone(),
                &mut branch_work(2 * slots),
            )
            .unwrap();
        let input = prepared.input();
        assert_eq!(input.invoke.binding, BindingId::new(winner));
        assert_eq!(
            input.query.as_ref().unwrap().form,
            1 + u32::from(later_query)
        );
        assert_eq!(
            input.cancel.as_ref().unwrap().form,
            2 + u32::from(later_query)
        );
        assert_eq!(bank.account(ResourceKind::CleanupItemsMax).peak(), slots);
        assert_eq!(bank.account(ResourceKind::CleanupItemsMax).used(), 3);
        drop(prepared);
        clean(&bank);
    }
}

#[test]
fn resumed_invoke_branches_share_settled_continuation_checks_and_keep_fallback_origins() {
    let mut document = branch_document([
        branch_form("invokeaction", "four"),
        branch_form("queryaction", "n"),
        branch_form("queryaction", "n"),
    ]);
    let definitions = document["securityDefinitions"].as_object_mut().unwrap();
    for key in ["a", "b", "c", "d"] {
        definitions.insert(
            key.into(),
            json!({"scheme":"apikey","in":"header","name":key}),
        );
    }
    definitions.insert(
        "four".into(),
        json!({"scheme":"combo","oneOf":["a","b","c","d"]}),
    );
    let td: Thing = serde_json::from_value(document).unwrap();
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    for preferred in [true, false] {
        let early = if preferred { 3 } else { 4 };
        let calls = BranchLog::default();
        let continuation_probes = ContinuationLog::default();
        let registry =
            ConsumerActionRegistry::try_new_fixed(vec![ConsumerActionRegistration::new(
                BranchCompiler {
                    binding: BindingId::new(1),
                    calls: calls.clone(),
                    continuation_probes: Some(continuation_probes.clone()),
                    invoke_rollback: None,
                    compile: move |branch: Branch, security: &SecurityRequirement| {
                        let token = match branch.form {
                            0 => {
                                let SecurityRequirement::Scheme { parameters, .. } = security
                                else {
                                    unreachable!()
                                };
                                let key = parameters.iter().find(|(key, _)| key == "name").unwrap();
                                key.1.as_bytes()[0] - b'a'
                            }
                            1 => early,
                            2 => u8::MAX,
                            _ => unreachable!(),
                        };
                        Ok(Some(token))
                    },
                },
                |_| true,
            )])
            .unwrap();
        let target_probes = if preferred { 5 } else { 6 };
        let distinct_pairs = if preferred { 4 } else { 5 };
        // Also fund the final construction check and both configuration observations.
        let mut budget = branch_work(target_probes).with_remaining(
            WorkClass::ProviderProbes,
            target_probes + distinct_pairs + 3,
        );
        let prepared = registry
            .prepare_action(
                &td,
                "run",
                Default::default(),
                GatewayDefaultV1::LIMITS,
                bank.clone(),
                &mut budget,
            )
            .unwrap();
        let expected = if preferred { (1, 3) } else { (2, 0) };
        assert_eq!(prepared.input().query.as_ref().unwrap().form, expected.0);
        let invoke = prepared
            .input()
            .invoke
            .program
            .native_definition()
            .downcast_ref::<BranchProgram>()
            .unwrap();
        assert_eq!(invoke.token, expected.1);
        assert_eq!(budget.remaining(WorkClass::ProviderProbes), 0);
        assert_eq!(calls.borrow().len() as u64, target_probes);
        let mut probes = (0..4).map(|origin| (early, origin)).collect::<Vec<_>>();
        if !preferred {
            probes.push((u8::MAX, 0));
        }
        probes.push(if preferred { (3, 3) } else { (u8::MAX, 0) });
        assert_eq!(*continuation_probes.borrow(), probes);
        drop(prepared);
        clean(&bank);
    }
}
