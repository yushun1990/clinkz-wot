#![cfg(all(feature = "std", target_has_atomic = "ptr"))]
//! Source-free lifecycle, slot-recycling, OOM-rollback, dependency-recheck,
//! visitor-reentrancy, and atomic admission invariants for [`ConsumerOwner`],
//! [`ConsumedThing`], [`PreparedConsumerInterface`], and [`QualifiedConsumerInterface`].
use clinkz_wot_core::{
    BindingArtifact, BindingArtifactCompatibility, BindingArtifactFootprint,
    BindingConfigurationDigest, BindingGeneration, BindingId, BindingInputRejection,
    BindingLifetimeFootprint, BindingOperationalError, BindingRegistrationIdentity,
    BindingResourceDeclarations, CoreError, CoreResult, Deadline, ErrorContext, ErrorPhase,
    HostBindingArtifact, HostBindingCallBox, HostConsumerBindingRegistration,
    HostConsumerBindingRegistrationInput, InteractionOutput, Operation, OutboundRequest, Payload,
    PlanId, RetryClass, ThingSlotId,
    artifact::ConsumerBindingConfiguration,
    binding::ClientBinding,
    consumer::{
        ConsumerAccessService, ConsumerAvailability, ConsumerAvailabilityState, ConsumerDataBody,
        ConsumerDataPolicy, ConsumerDataService, ConsumerDefinition, ConsumerDefinitionInput,
        ConsumerExecutionContent, ConsumerExecutionInput, ConsumerExecutionRegistry,
        ConsumerFiniteSchemas, ConsumerInstance, ConsumerInstanceRef, ConsumerInterfaceBuilder,
        ConsumerServices, PreparedConsumerContent, PreparedConsumerInterface,
        QualifiedConsumerInterface, ValueSchemas,
    },
    data_schema::PreparedSchema,
    host_accounts::HostResourceAccounts,
    security::SecurityRequirement,
    thing::AffordanceTarget,
};
use clinkz_wot_foundation::*;
use clinkz_wot_servient_finite::consumer::{
    ConsumedThing, ConsumerAdmitError, ConsumerCalls, ConsumerKeySpec, ConsumerOwner,
    ConsumerThingKey,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::{Cell, RefCell},
    rc::Rc,
};

thread_local! {
    static AFTER_DEPENDENCY_CHECK: RefCell<Option<Box<dyn FnOnce()>>> = RefCell::new(None);
    static REFUSE_ALLOCATION: Cell<bool> = const { Cell::new(false) };
}

struct TestAllocator;
#[global_allocator]
static ALLOCATOR: TestAllocator = TestAllocator;
unsafe impl GlobalAlloc for TestAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if REFUSE_ALLOCATION.try_with(Cell::get).unwrap_or(false) {
            return core::ptr::null_mut();
        }
        // SAFETY: delegate the original layout to the system allocator.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        // SAFETY: the pointer was allocated by System with this layout.
        unsafe { System.dealloc(p, layout) }
    }
}

const COMPAT: BindingArtifactCompatibility =
    BindingArtifactCompatibility::new(*b"sf-lifecycle-v01");

fn root(slot: u32, generation: Generation) -> ConsumerInstance {
    ConsumerInstance::new(ThingSlotId::new(SlotIndex::new(slot), generation))
}

fn clean(bank: &HostResourceAccounts) {
    for kind in ResourceKind::ALL {
        assert_eq!(bank.account(kind).used(), 0, "{kind:?}");
    }
}

fn config() -> ConsumerBindingConfiguration {
    ConsumerBindingConfiguration::for_semantic_host(
        128,
        BindingConfigurationDigest::new([7; 32]),
        COMPAT,
        256,
        256,
        32,
    )
    .unwrap()
}

struct StubData {
    available: Arc<ConsumerAvailabilityState>,
}
impl ConsumerDataService for StubData {
    fn minimum_body_bytes(&self, body: ConsumerDataBody<'_>, _: &str) -> Option<u64> {
        match body {
            ConsumerDataBody::Value(schema)
                if schema.accepts_kind(clinkz_wot_core::data_schema::ValueType::Integer) =>
            {
                Some(1)
            }
            _ => None,
        }
    }
    fn qualification_revision(&self) -> u64 {
        0
    }
    fn content_type(&self) -> &str {
        "application/json"
    }
    fn supports_schema(&self, _: &PreparedSchema) -> bool {
        true
    }
    fn availability(&self) -> ConsumerAvailability {
        let sampled = self.available.snapshot();
        let after = AFTER_DEPENDENCY_CHECK.with(|slot| slot.borrow_mut().take());
        if let Some(after) = after {
            after();
        }

        sampled
    }
    fn validate(&self, _: &PreparedSchema, _: &Payload) -> CoreResult<()> {
        Ok(())
    }
    fn policy(&self) -> ConsumerDataPolicy {
        ConsumerDataPolicy {
            retained_bytes: 16,
            temporary_bytes: 256,
            body_bytes: 256,
            encoded_selection_bytes: 256,
            validation_work: 64,
        }
    }
}

struct StubAccess;
impl ConsumerAccessService for StubAccess {
    fn qualification_revision(&self) -> u64 {
        0
    }
    fn authorize(&self, _: BindingRegistrationIdentity, _: &str, _: Operation) -> CoreResult<()> {
        Ok(())
    }
    fn authorize_instance(
        &self,
        _: &ConsumerInstanceRef,
        _: BindingRegistrationIdentity,
        _: &str,
        _: Operation,
    ) -> CoreResult<()> {
        Ok(())
    }
    fn retained_bytes(&self) -> u64 {
        16
    }
    fn work(&self) -> u64 {
        16
    }
}

struct StubClient {
    reject_qualify: Arc<AtomicBool>,
}

impl ClientBinding for StubClient {
    fn qualification_revision(&self) -> u64 {
        0
    }
    fn supports_operation(&self, op: Operation) -> bool {
        op == Operation::ReadProperty
    }
    fn artifact_compatibility(&self) -> BindingArtifactCompatibility {
        COMPAT
    }
    fn consumer_configuration(&self) -> Option<ConsumerBindingConfiguration> {
        Some(config())
    }
    fn qualify_finite(
        &self,
        _: &ConsumerDefinition,
        _: &dyn ConsumerDataService,
        _: &dyn ConsumerAccessService,
    ) -> CoreResult<()> {
        if self.reject_qualify.load(Ordering::Acquire) {
            Err(CoreError::Validation(ErrorContext::new(
                ErrorPhase::Admission,
                RetryClass::Never,
            )))
        } else {
            Ok(())
        }
    }
    fn invoke(
        &self,
        request: OutboundRequest,
        _: &BindingArtifact<HostBindingArtifact>,
    ) -> Result<
        HostBindingCallBox<CoreResult<InteractionOutput>>,
        BindingInputRejection<OutboundRequest>,
    > {
        Err(BindingInputRejection::new(
            request,
            BindingOperationalError::new(CoreError::UnsupportedOperation(ErrorContext::new(
                ErrorPhase::Admission,
                RetryClass::Never,
            ))),
        ))
    }
}

struct Fixture {
    execution: ConsumerExecutionRegistry,
    bank: Arc<HostResourceAccounts>,
    calls: ConsumerCalls,
    two_defs: bool,
    reject_last: Arc<AtomicBool>,
    data_available: Arc<ConsumerAvailabilityState>,
    last_data_available: Arc<ConsumerAvailabilityState>,
}

impl Fixture {
    fn new(bank: &Arc<HostResourceAccounts>) -> Self {
        Self::with_two_workers(bank, false)
    }

    fn with_two_workers(bank: &Arc<HostResourceAccounts>, two_defs: bool) -> Self {
        let cfg = config();
        let data_available = Arc::new(ConsumerAvailabilityState::new(true));
        let last_data_available = Arc::new(ConsumerAvailabilityState::new(true));
        let make_reg = |id: u32, reject: Arc<AtomicBool>, available| {
            let binding_id = BindingId::new(id);
            let identity = BindingRegistrationIdentity::new(
                binding_id,
                BindingGeneration::INITIAL,
                cfg.configuration(),
                COMPAT,
                id,
            );
            let resources = BindingResourceDeclarations::new(
                BindingLifetimeFootprint::new(1, 64),
                BindingLifetimeFootprint::new(1, 64),
            );
            let execution =
                HostConsumerBindingRegistration::new(HostConsumerBindingRegistrationInput::new(
                    identity,
                    Box::new(StubClient {
                        reject_qualify: reject,
                    }),
                    resources,
                ))
                .unwrap_or_else(|e| panic!("{:?}", e.error()));
            ConsumerExecutionInput {
                execution,
                services: ConsumerServices {
                    data: Arc::new(StubData { available }),
                    access: Arc::new(StubAccess),
                },
            }
        };
        let reject_first = Arc::new(AtomicBool::new(false));
        let reject_last = Arc::new(AtomicBool::new(false));
        let inputs = if two_defs {
            vec![
                make_reg(1, reject_first, data_available.clone()),
                make_reg(2, reject_last.clone(), last_data_available.clone()),
            ]
        } else {
            vec![make_reg(1, reject_last.clone(), data_available.clone())]
        };
        let execution = ConsumerExecutionRegistry::try_new(inputs, bank)
            .unwrap_or_else(|e| panic!("{:?}", e.error()));
        Self {
            execution,
            bank: bank.clone(),
            calls: ConsumerCalls::try_new(bank.clone(), 1).unwrap(),
            two_defs,
            reject_last,
            data_available,
            last_data_available,
        }
    }

    fn interface(&self, described_id: Option<&str>) -> CoreResult<PreparedConsumerInterface> {
        use clinkz_wot_core::thing::AffordanceSite::Property;
        let declared = [
            (Property("a"), Operation::ReadProperty),
            (Property("b"), Operation::ReadProperty),
        ];
        self.authoring()?
            .finish(described_id, &declared[..if self.two_defs { 2 } else { 1 }])
    }

    fn authoring(&self) -> CoreResult<ConsumerInterfaceBuilder> {
        let mut builder = ConsumerInterfaceBuilder::new(&self.bank);
        builder.push(self.definition_input(1, "a", 0))?;
        if self.two_defs {
            builder.push(self.definition_input(2, "b", 1))?;
        }
        Ok(builder)
    }

    fn definition_input(&self, id: u32, prop: &str, plan_slot: u32) -> ConsumerDefinitionInput {
        let cfg = config();
        let binding_id = BindingId::new(id);
        let content = ConsumerExecutionContent::try_new_with_security(
            AffordanceTarget::Property(Arc::from(prop)),
            Operation::ReadProperty,
            ConsumerFiniteSchemas::Value(ValueSchemas {
                input: None,
                output: Some(PreparedSchema::Integer {
                    minimum: None,
                    exclusive_minimum: None,
                    maximum: None,
                    exclusive_maximum: None,
                }),
            }),
            SecurityRequirement::NOSEC,
        )
        .unwrap();
        let content = PreparedConsumerContent::try_new(content, &self.bank)
            .unwrap_or_else(|e| panic!("{:?}", e.error()));
        let payload = HostBindingArtifact::try_from_storage(Box::new(Some(())))
            .ok()
            .unwrap();
        let artifact = BindingArtifact::new(COMPAT, BindingArtifactFootprint::new(1, 16), payload);
        ConsumerDefinitionInput {
            content,
            binding: binding_id,
            form: 0,
            plan: PlanId::new(SlotIndex::new(plan_slot), Generation::INITIAL),
            target: format!("stub://{prop}").into(),
            artifact,
            configuration: cfg,
            content_type: "application/json".into(),
            funding: Vec::new(),
        }
    }

    fn admit(&self, owner: &ConsumerOwner, id: &str) -> CoreResult<ConsumedThing> {
        let iface = self.interface(Some(id))?;
        owner.admit(ConsumerKeySpec::PublicId(id), &iface, &self.execution)
    }

    fn qualified(
        &self,
        described_id: Option<&str>,
        bank: &Arc<HostResourceAccounts>,
    ) -> QualifiedConsumerInterface {
        let iface = self.interface(described_id).unwrap();
        self.execution
            .qualify_interface(&iface, bank.clone())
            .unwrap()
    }
}

fn id_key(id: &str) -> ConsumerThingKey {
    ConsumerThingKey::public_id(id).unwrap()
}

#[test]
fn static_builder_funds_its_definition_until_the_last_reference() {
    use clinkz_wot_core::thing::AffordanceSite::Property;
    let input_bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Fixture::new(&input_bank);
    let live = ResourceKind::EngineLiveBytesGlobalMax;
    let small = Arc::new(HostResourceAccounts::new(
        &GatewayDefaultV1::LIMITS.clone().with_limit(live, Some(192)),
    ));
    let mut authoring = ConsumerInterfaceBuilder::new(&small);
    assert!(
        matches!(authoring.push(fx.definition_input(1, "a", 0)), Err(CoreError::LimitExceeded { resource, .. }) if resource == live)
    );
    drop(authoring);
    clean(&small);

    let builder_bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let mut authoring = ConsumerInterfaceBuilder::new(&builder_bank);
    authoring.push(fx.definition_input(1, "a", 0)).unwrap();
    let interface = authoring
        .finish(
            Some("urn:static"),
            &[(Property("a"), Operation::ReadProperty)],
        )
        .unwrap();
    let def = interface.definitions()[0].clone();
    drop(interface);
    assert!(builder_bank.account(live).used() >= core::mem::size_of::<ConsumerDefinition>() as u64);
    drop((def, fx));
    clean(&builder_bank);
    clean(&input_bank);
}

#[test]
fn shared_worker_backing_is_counted_once_for_the_complete_interface() {
    use clinkz_wot_core::thing::AffordanceSite::Property;
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Fixture::new(&bank);
    let mut authoring = ConsumerInterfaceBuilder::new(&bank);
    authoring.push(fx.definition_input(1, "a", 0)).unwrap();
    authoring.push(fx.definition_input(1, "b", 1)).unwrap();
    let interface = authoring
        .finish(
            None,
            &[
                (Property("a"), Operation::ReadProperty),
                (Property("b"), Operation::ReadProperty),
            ],
        )
        .unwrap();
    let qualified = fx
        .execution
        .qualify_interface(&interface, bank.clone())
        .unwrap();
    drop((interface, fx));
    for kind in [
        ResourceKind::EngineLiveBytesGlobalMax,
        ResourceKind::CleanupItemsMax,
    ] {
        assert_eq!(
            qualified.retained_on(&bank, [kind]),
            [bank.account(kind).used()]
        );
    }
    drop(qualified);
    clean(&bank);
}

#[test]
fn publication_rejects_worker_samples_that_were_never_available_together() {
    fn switch_after_sample(
        signal: std::sync::mpsc::SyncSender<()>,
        sampled: std::sync::mpsc::Receiver<()>,
    ) {
        AFTER_DEPENDENCY_CHECK.with(|cb| {
            cb.replace(Some(Box::new(move || {
                signal.send(()).unwrap();
                sampled.recv().unwrap();
                switch_after_sample(signal, sampled);
            })))
        });
    }
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let incumbents = Fixture::with_two_workers(&bank, true);
    let owner = ConsumerOwner::try_new(bank.clone(), 2, &incumbents.calls).unwrap();
    let incumbent = incumbents.admit(&owner, "urn:pump").unwrap();
    let workers = Fixture::with_two_workers(&bank, true);
    let mut candidate = workers.qualified(Some("urn:pump"), &bank);
    let first_def = candidate.bindings()[0].definition().clone();
    for replace in [false, true] {
        workers.last_data_available.set_available(false);
        workers.data_available.set_available(true);
        let (signal, wait) = std::sync::mpsc::sync_channel(0);
        let (done, sampled) = std::sync::mpsc::sync_channel(0);
        let first = workers.data_available.clone();
        let second = workers.last_data_available.clone();
        let change = std::thread::spawn(move || {
            let (mut online, mut offline) = (first, second);
            while wait.recv().is_ok() {
                online.set_available(false);
                offline.set_available(true);
                core::mem::swap(&mut online, &mut offline);
                done.send(()).unwrap();
            }
        });
        // Every individual observation is available. Only its generation
        // reveals the intervening loss. Drop the hook before probing the incumbent.
        switch_after_sample(signal, sampled);
        let refusal = if replace {
            owner.replace_qualified_if_current(&incumbent, candidate)
        } else {
            owner.admit_qualified(ConsumerKeySpec::Alias("candidate"), candidate)
        }
        .err()
        .expect("the complete candidate was never available");
        AFTER_DEPENDENCY_CHECK.with(|cb| drop(cb.replace(None)));
        change.join().unwrap();
        assert_eq!(owner.len(), 1);
        assert!(incumbent.is_current());
        assert!(incumbent.bind_property_read("a").is_ok());
        candidate = refusal.into_input();
        assert_eq!(candidate.described_id(), Some("urn:pump"));
        assert_eq!(candidate.bindings().len(), 2);
        assert!(Arc::ptr_eq(
            candidate.bindings()[0].definition(),
            &first_def
        ));
    }
    workers.data_available.set_available(true);
    workers.last_data_available.set_available(true);
    assert!(
        owner
            .replace_qualified_if_current(&incumbent, candidate)
            .is_ok()
    );
    drop((first_def, incumbent, workers, owner, incumbents));
    clean(&bank);
}

#[test]
fn key_visitor_handles_populations_above_the_list_allocation_ceiling() {
    let largest = ResourceKind::LargestContiguousAllocationBytesMax;
    let bank = Arc::new(HostResourceAccounts::new(
        &GatewayDefaultV1::LIMITS
            .clone()
            .with_limit(largest, Some(2048)),
    ));
    let fx = Fixture::new(&bank);
    let owner = ConsumerOwner::try_new(bank.clone(), 180, &fx.calls).unwrap();
    let prepared = fx.interface(None).unwrap();
    for _ in 0..180 {
        owner
            .admit(ConsumerKeySpec::AllocateLocal, &prepared, &fx.execution)
            .unwrap();
    }
    assert!(
        matches!(owner.list(), Err(CoreError::LimitExceeded { resource, .. }) if resource == largest)
    );
    let mut count = 0;
    REFUSE_ALLOCATION.set(true);
    let visit = owner.visit_keys(|key| {
        assert_eq!(key.local_id(), Some(count));
        count += 1;
    });
    REFUSE_ALLOCATION.set(false);
    visit.unwrap();
    assert_eq!(count, 180);
    drop((owner, prepared, fx));
    clean(&bank);
}

#[test]
fn static_interface_must_cover_each_independently_declared_site() {
    use clinkz_wot_core::thing::AffordanceSite::Property;
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Fixture::with_two_workers(&bank, true);
    for names in [["a", "a"], ["a", "c"]] {
        let declared = names.map(|name| (Property(name), Operation::ReadProperty));
        assert!(matches!(
            fx.authoring()
                .unwrap()
                .finish(Some("urn:static"), &declared),
            Err(CoreError::Validation(_))
        ));
    }
    let complete = fx.interface(Some("urn:static")).unwrap();
    let owner = ConsumerOwner::try_new(bank.clone(), 1, &fx.calls).unwrap();
    let thing = owner
        .admit(
            ConsumerKeySpec::PublicId("urn:static"),
            &complete,
            &fx.execution,
        )
        .unwrap();
    let alternate = ConsumerCalls::try_new(bank.clone(), 1).unwrap();
    assert!(matches!(
        thing.read_property(
            &alternate,
            "a",
            Deadline::NONE,
            MonotonicInstant::new(ClockId::new(1), 1)
        ),
        Err(CoreError::Validation(_))
    ));
    let selected = thing.bind_property_read("b").unwrap();
    assert!(matches!(
        selected.read(
            &alternate,
            Deadline::NONE,
            MonotonicInstant::new(ClockId::new(1), 1)
        ),
        Err(CoreError::Validation(_))
    ));
    // Explicit independent execution retains the caller's own time and slots.
    assert!(matches!(
        thing.association().read_property(
            &alternate,
            "b",
            Deadline::NONE,
            MonotonicInstant::new(ClockId::new(1), 1)
        ),
        Err(CoreError::UnsupportedOperation(_)),
    ));
    drop((alternate, selected, thing, owner, complete, fx));
    clean(&bank);
}

#[test]
fn managed_admission_refusal_and_wrong_owner_snapshot_preserve_current_authority() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Fixture::new(&bank);
    let a = ConsumerOwner::try_new(bank.clone(), 1, &fx.calls).unwrap();
    let b = ConsumerOwner::try_new(bank.clone(), 1, &fx.calls).unwrap();
    let id = fx.admit(&a, "urn:pump").unwrap();
    let other = fx.admit(&b, "urn:pump").unwrap();
    assert_ne!(id.consumer(), other.consumer());
    assert!(matches!(
        a.remove_if_current(&other),
        Err(CoreError::StaleHandle(_))
    ));
    let before = bank.account(ResourceKind::EngineLiveBytesGlobalMax).used();
    assert!(matches!(
        fx.admit(&a, "urn:other"),
        Err(CoreError::Backpressure(_))
    ));
    assert_eq!(
        bank.account(ResourceKind::EngineLiveBytesGlobalMax).used(),
        before
    );
    assert!(id.is_current() && other.is_current());
    a.remove(&id_key("urn:pump")).unwrap();
    let fresh = fx.admit(&a, "urn:pump").unwrap();
    assert_ne!(fresh.consumer(), id.consumer());
    assert!(matches!(
        a.remove_if_current(&id),
        Err(CoreError::StaleHandle(_))
    ));
    drop((a, b, id, other, fresh, fx));
    clean(&bank);
}

#[test]
fn late_worker_incompatibility_exposes_no_thing_leaks_nothing_and_allows_compatible_retry() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Fixture::with_two_workers(&bank, true);
    let owner = ConsumerOwner::try_new(bank.clone(), 2, &fx.calls).unwrap();
    let iface = fx.interface(Some("urn:pump")).unwrap();
    let before = bank.account(ResourceKind::EngineLiveBytesGlobalMax).used();

    // Make the last worker (definition 1 / property "b") reject actual qualification.
    fx.reject_last.store(true, Ordering::Release);
    let err = owner
        .admit_located(ConsumerKeySpec::PublicId("urn:pump"), &iface, &fx.execution)
        .unwrap_err();
    assert!(matches!(
        err,
        ConsumerAdmitError::WorkerQualification {
            definition_index: Some(1),
            ..
        }
    ));
    assert!(matches!(
        owner.get(&id_key("urn:pump")),
        Err(CoreError::NotFound(_))
    ));
    assert!(owner.list().unwrap().is_empty());
    assert_eq!(
        bank.account(ResourceKind::EngineLiveBytesGlobalMax).used(),
        before
    );

    // Compatible retry at the exact same key succeeds immediately.
    fx.reject_last.store(false, Ordering::Release);
    let view = owner
        .admit(ConsumerKeySpec::PublicId("urn:pump"), &iface, &fx.execution)
        .unwrap();
    let key = view.key().clone();
    drop(view);
    let recovered = owner.get(&key).unwrap();
    assert!(recovered.is_current());
    assert_eq!(owner.list().unwrap(), vec![key]);

    drop((recovered, iface, owner, fx));
    clean(&bank);
}

#[test]
fn qualified_admit_and_replace_recheck_dependencies_and_return_intact_bundle_on_oom() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Fixture::with_two_workers(&bank, true);
    let owner = ConsumerOwner::try_new(bank.clone(), 2, &fx.calls).unwrap();

    // 1. Stale dependencies on pre-qualified bundle refuse admit_qualified and
    //    replace_qualified_if_current, preserving healthy incumbent and returning bundle.
    let incumbent = fx.admit(&owner, "urn:pump").unwrap();
    let candidate_worker = Fixture::with_two_workers(&bank, true);
    let candidate = candidate_worker.qualified(Some("urn:pump"), &bank);
    assert_eq!(candidate.bindings().len(), 2);
    candidate_worker.data_available.set_available(false);
    assert!(candidate.bindings()[0].check_dependencies().is_err());

    let rejected_admit = owner
        .admit_qualified(ConsumerKeySpec::Alias("candidate"), candidate)
        .err()
        .expect("unavailable data service must fail admit_qualified");
    let candidate = rejected_admit.into_input();
    assert_eq!(candidate.bindings().len(), 2);

    let rejected_replace = owner
        .replace_qualified_if_current(&incumbent, candidate)
        .err()
        .expect("unavailable data service must fail replace_qualified_if_current");
    let candidate = rejected_replace.into_input();
    assert_eq!(candidate.bindings().len(), 2);
    assert!(incumbent.is_current(), "healthy incumbent must remain live");
    assert!(incumbent.bind_property_read("a").is_ok());

    // 2. Late registry node allocation failure during admit_qualified returns
    //    all original bindings and backing intact so caller can retry cleanly.
    candidate_worker.data_available.set_available(true);
    let kind = ResourceKind::EngineLiveBytesGlobalMax;
    let account = bank.account(kind);
    let hold = bank
        .reserve(kind, account.limit() - account.used() - 16)
        .unwrap();
    let oom_rejected = owner
        .admit_qualified(ConsumerKeySpec::Alias("oom-retry"), candidate)
        .err()
        .expect("tight registry backing must fail admit_qualified");
    let candidate = oom_rejected.into_input();
    assert_eq!(
        candidate.bindings().len(),
        2,
        "all supplied bindings must be returned intact on late allocation failure"
    );
    drop(hold);

    // Retry with the exact returned QualifiedConsumerInterface succeeds.
    let admitted = owner
        .admit_qualified(ConsumerKeySpec::Alias("oom-retry"), candidate)
        .unwrap_or_else(|e| panic!("{:?}", e.error()));
    assert!(admitted.is_current());

    drop((admitted, incumbent, owner, candidate_worker, fx));
    clean(&bank);
}

#[test]
fn independently_driven_worker_qualification_rejects_recursive_entry() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Rc::new(Fixture::with_two_workers(&bank, true));
    let prepared = fx.interface(Some("urn:original")).unwrap();
    let nested = fx.interface(Some("urn:nested")).unwrap();
    let worker = fx.clone();
    let nested_bank = bank.clone();
    AFTER_DEPENDENCY_CHECK.with(|slot| {
        *slot.borrow_mut() = Some(Box::new(move || {
            assert!(matches!(
                worker.execution.qualify_interface(&nested, nested_bank),
                Err((None, CoreError::Lifecycle(_)))
            ));
        }))
    });
    let qualified = fx
        .execution
        .qualify_interface(&prepared, bank.clone())
        .unwrap();
    assert_eq!(qualified.described_id(), Some("urn:original"));
    assert_eq!(qualified.bindings().len(), 2);
    drop((qualified, prepared, fx));
    clean(&bank);
}

#[test]
fn reentrant_refusal_returns_original_qualified_storage_while_allocator_refuses() {
    for replacing in [false, true] {
        let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
        let fx = Fixture::with_two_workers(&bank, true);
        let owner = Rc::new(ConsumerOwner::try_new(bank.clone(), 1, &fx.calls).unwrap());
        let candidate = fx.qualified(Some("urn:pump"), &bank);
        let before = candidate.bindings().as_ptr();
        let incumbent = replacing.then(|| fx.admit(&owner, "urn:pump").unwrap());
        let control = owner.clone();
        AFTER_DEPENDENCY_CHECK.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(move || {
                control.begin_close();
                REFUSE_ALLOCATION.set(true);
            }))
        });
        let result = match &incumbent {
            Some(incumbent) => owner.replace_qualified_if_current(incumbent, candidate),
            None => owner.admit_qualified(ConsumerKeySpec::PublicId("urn:pump"), candidate),
        };
        REFUSE_ALLOCATION.set(false);
        let refusal = result.err().expect("closed owner must refuse");
        assert!(matches!(refusal.error().error(), CoreError::StaleHandle(_)));
        let returned = refusal.into_input();
        assert_eq!(returned.described_id(), Some("urn:pump"));
        assert_eq!(returned.bindings().as_ptr(), before);
        assert_eq!(returned.bindings().len(), 2);
        assert!(owner.is_closed() && owner.is_empty());
        let retry = ConsumerOwner::try_new(bank.clone(), 1, &fx.calls).unwrap();
        let committed = retry
            .admit_qualified(ConsumerKeySpec::PublicId("urn:pump"), returned)
            .unwrap_or_else(|error| panic!("{:?}", error.error()));
        assert!(committed.bind_property_read("a").is_ok());
        assert!(committed.bind_property_read("b").is_ok());
        drop((committed, retry, incumbent, owner, fx));
        clean(&bank);
    }
}

#[test]
fn key_visit_has_one_entry_turn_even_when_a_visitor_replenishes_the_registry() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Fixture::new(&bank);
    let owner = ConsumerOwner::try_new(bank.clone(), 1, &fx.calls).unwrap();
    let interface = fx.interface(None).unwrap();
    let put = || {
        owner
            .admit(ConsumerKeySpec::AllocateLocal, &interface, &fx.execution)
            .unwrap()
    };
    assert_eq!(put().key().local_id(), Some(0));
    let mut count = 0;
    owner
        .visit_keys(|key| {
            count += 1;
            assert!(matches!(
                owner.visit_keys(|_| panic!()),
                Err(CoreError::Lifecycle(_))
            ));
            owner.remove(key).unwrap();
            assert_eq!(put().key().local_id(), Some(count));
        })
        .unwrap();
    assert_eq!(count, 1);
    assert_eq!(owner.list().unwrap()[0].local_id(), Some(1));
    drop((owner, interface, fx));
    clean(&bank);
}

#[test]
fn public_id_key_must_match_described_id_on_admission_and_replacement() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Fixture::new(&bank);
    let owner = ConsumerOwner::try_new(bank.clone(), 4, &fx.calls).unwrap();

    let iface_a = fx.interface(Some("urn:a")).unwrap();
    let iface_b = fx.interface(Some("urn:b")).unwrap();
    let iface_anon = fx.interface(None).unwrap();

    // PublicId mismatch or anonymous interface under PublicId must refuse.
    assert!(matches!(
        owner.admit(ConsumerKeySpec::PublicId("urn:c"), &iface_b, &fx.execution),
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        owner.admit(
            ConsumerKeySpec::PublicId("urn:c"),
            &iface_anon,
            &fx.execution
        ),
        Err(CoreError::Validation(_))
    ));

    // Admit A and B under their own PublicIds.
    let view_a = owner
        .admit(ConsumerKeySpec::PublicId("urn:a"), &iface_a, &fx.execution)
        .unwrap();
    let view_b = owner
        .admit(ConsumerKeySpec::PublicId("urn:b"), &iface_b, &fx.execution)
        .unwrap();

    // Replacing PublicId("urn:a") with B's or anonymous interface must refuse and keep A live.
    assert!(matches!(
        owner.replace(view_a.key(), &iface_b, &fx.execution),
        Err(CoreError::Validation(_))
    ));
    assert!(matches!(
        owner.replace_if_current(&view_a, &iface_anon, &fx.execution),
        Err(CoreError::Validation(_))
    ));
    assert!(view_a.is_current());
    assert!(view_b.is_current());

    // Alias namespace allows any valid interface and replacement.
    let alias_view = owner
        .admit(ConsumerKeySpec::Alias("custom"), &iface_b, &fx.execution)
        .unwrap();
    let replaced_alias = owner
        .replace(alias_view.key(), &iface_anon, &fx.execution)
        .unwrap();
    assert!(!alias_view.is_current() && replaced_alias.is_current());

    drop((
        view_a,
        view_b,
        alias_view,
        replaced_alias,
        iface_a,
        iface_b,
        iface_anon,
        owner,
        fx,
    ));
    clean(&bank);
}

#[test]
fn visit_keys_releases_registry_borrow_so_visitor_can_remove_current_key() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Fixture::new(&bank);
    let owner = ConsumerOwner::try_new(bank.clone(), 8, &fx.calls).unwrap();

    for id in ["urn:k1", "urn:k2", "urn:k3"] {
        drop(fx.admit(&owner, id).unwrap());
    }
    let iface_anon = fx.interface(None).unwrap();
    drop(
        owner
            .admit(ConsumerKeySpec::AllocateLocal, &iface_anon, &fx.execution)
            .unwrap(),
    );
    drop(
        owner
            .admit(ConsumerKeySpec::Alias("a1"), &iface_anon, &fx.execution)
            .unwrap(),
    );
    assert_eq!(owner.len(), 5);

    let mut visited = Vec::new();
    owner
        .visit_keys(|key| {
            visited.push(key.clone());
            owner
                .remove(key)
                .expect("remove inside visit_keys must succeed");
        })
        .unwrap();
    assert_eq!(visited.len(), 5);
    assert!(owner.is_empty());

    drop((iface_anon, owner, fx));
    clean(&bank);
}

#[test]
fn call_feasibility_refuses_impossible_execution_ceilings_before_publication() {
    let limits = GatewayDefaultV1::LIMITS
        .clone()
        .with_limit(ResourceKind::PendingHandlerCallsGlobalMax, Some(0));
    let zero_bank = Arc::new(HostResourceAccounts::new(&limits));
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Fixture::new(&bank);
    let owner = ConsumerOwner::try_new(zero_bank.clone(), 1, &fx.calls).unwrap();
    let iface = fx.interface(Some("urn:zero")).unwrap();
    assert!(matches!(
        owner.admit_located(ConsumerKeySpec::PublicId("urn:zero"), &iface, &fx.execution),
        Err(ConsumerAdmitError::Feasibility {
            definition_index: 0,
            error: CoreError::LimitExceeded {
                resource: ResourceKind::PendingHandlerCallsGlobalMax,
                limit: 0,
                ..
            },
        })
    ));
    let incumbent_owner = ConsumerOwner::try_new(bank.clone(), 1, &fx.calls).unwrap();
    let incumbent = fx.admit(&incumbent_owner, "urn:zero").unwrap();
    let qualified = fx.qualified(Some("urn:zero"), &zero_bank);
    let refused = incumbent_owner
        .replace_qualified_if_current(&incumbent, qualified)
        .err()
        .expect("a separate worker bank with a zero quota is infeasible");
    assert!(matches!(
        refused.error().error(),
        CoreError::LimitExceeded {
            resource: ResourceKind::PendingHandlerCallsGlobalMax,
            limit: 0,
            ..
        }
    ));
    assert_eq!(refused.input().described_id(), Some("urn:zero"));
    assert!(incumbent.is_current());
    assert!(owner.is_empty());
    drop((iface, refused, incumbent, incumbent_owner, owner, fx));
    clean(&zero_bank);
    clean(&bank);
}

#[test]
fn atomic_replacement_preserves_incumbent_on_worker_failure() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Fixture::with_two_workers(&bank, true);
    let owner = ConsumerOwner::try_new(bank.clone(), 1, &fx.calls).unwrap();
    let id = fx.admit(&owner, "urn:pump").unwrap();
    let key = id.key().clone();
    let iface = fx.interface(Some("urn:pump")).unwrap();
    let before = bank.account(ResourceKind::EngineLiveBytesGlobalMax).used();

    fx.reject_last.store(true, Ordering::Release);
    let err = owner
        .replace_located(&key, &iface, &fx.execution)
        .unwrap_err();
    assert!(matches!(
        err,
        ConsumerAdmitError::WorkerQualification {
            definition_index: Some(1),
            ..
        }
    ));
    assert!(id.is_current());
    assert_eq!(owner.get(&key).unwrap().consumer(), id.consumer());
    assert_eq!(
        bank.account(ResourceKind::EngineLiveBytesGlobalMax).used(),
        before
    );

    fx.reject_last.store(false, Ordering::Release);
    let next = owner.replace(&key, &iface, &fx.execution).unwrap();
    assert!(!id.is_current() && next.is_current());
    assert_eq!(next.consumer().slot().slot(), id.consumer().slot().slot());
    assert_eq!(
        next.consumer().slot().generation(),
        id.consumer().slot().generation().checked_next().unwrap()
    );
    assert!(matches!(
        owner.replace_if_current(&id, &iface, &fx.execution),
        Err(CoreError::StaleHandle(_))
    ));
    drop((id, next, iface, owner, fx));
    clean(&bank);
}

#[test]
fn scoped_keys_separate_namespaces_and_recover_anonymous_local_keys() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Fixture::new(&bank);
    let a = ConsumerOwner::try_new(bank.clone(), 4, &fx.calls).unwrap();
    let b = ConsumerOwner::try_new(bank.clone(), 2, &fx.calls).unwrap();
    let anon = fx.interface(None).unwrap();

    for invalid in ["", &"x".repeat(2049)] {
        assert!(matches!(
            fx.admit(&a, invalid),
            Err(CoreError::Validation(_))
        ));
    }
    for invalid_alias in ["", &"y".repeat(257)] {
        assert!(matches!(
            a.admit(ConsumerKeySpec::Alias(invalid_alias), &anon, &fx.execution),
            Err(CoreError::Validation(_))
        ));
    }

    let pub_view = fx.admit(&a, "urn:pump").unwrap();
    let alias_view = a
        .admit(ConsumerKeySpec::Alias("urn:pump"), &anon, &fx.execution)
        .unwrap();
    let local_view = a
        .admit(ConsumerKeySpec::AllocateLocal, &anon, &fx.execution)
        .unwrap();
    let (pub_key, alias_key, local_key) = (
        pub_view.key().clone(),
        alias_view.key().clone(),
        local_view.key().clone(),
    );
    assert_eq!(pub_key.as_public_id(), Some("urn:pump"));
    assert_eq!(alias_key.as_alias(), Some("urn:pump"));
    assert_eq!(local_key.local_id(), Some(0));
    drop((pub_view, alias_view, local_view));

    let listed = a.list().unwrap();
    assert_eq!(
        listed,
        vec![pub_key.clone(), alias_key.clone(), local_key.clone()]
    );
    assert!(a.get(&pub_key).unwrap().is_current());
    assert!(a.get(&alias_key).unwrap().is_current());
    assert!(a.get(&local_key).unwrap().is_current());

    assert!(matches!(
        fx.admit(&a, "urn:pump"),
        Err(CoreError::Validation(_))
    ));
    let other = fx.admit(&b, "urn:pump").unwrap();
    assert_ne!(other.consumer(), a.get(&pub_key).unwrap().consumer());
    a.remove(&pub_key).unwrap();
    assert!(b.get(&pub_key).unwrap().is_current());
    drop((other, anon, a, b, fx));
    clean(&bank);
}

#[test]
fn internally_funded_authority_outlives_registration_while_a_passive_reference_exists() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Fixture::new(&bank);
    let owner = ConsumerOwner::try_new(bank.clone(), 1, &fx.calls).unwrap();
    let handle = fx.admit(&owner, "urn:pump").unwrap();
    let reference = handle.consumer();
    owner.remove(&id_key("urn:pump")).unwrap();
    drop((handle, owner, fx));
    assert!(!reference.is_current());
    assert_ne!(
        bank.account(ResourceKind::EngineLiveBytesGlobalMax).used(),
        0
    );
    drop(reference);
    clean(&bank);
}

#[test]
fn internal_slot_tickets_recycle_without_reviving_stale_work_or_requiring_caller_coordinates() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Fixture::new(&bank);
    let owner = ConsumerOwner::try_new(bank.clone(), 2, &fx.calls).unwrap();
    let first = fx.admit(&owner, "urn:one").unwrap();
    let other = fx.admit(&owner, "urn:two").unwrap();
    owner.remove(&id_key("urn:one")).unwrap();
    let replacement = fx.admit(&owner, "urn:new").unwrap();
    assert_eq!(
        replacement.consumer().slot().slot(),
        first.consumer().slot().slot()
    );
    assert_eq!(
        replacement.consumer().slot().generation(),
        first.consumer().slot().generation().checked_next().unwrap()
    );
    assert_ne!(replacement.consumer(), first.consumer());
    assert!(!first.is_current() && other.is_current());
    assert!(matches!(
        owner.remove_if_current(&first),
        Err(CoreError::StaleHandle(_))
    ));
    let standalone = root(u32::MAX, Generation::INITIAL);
    let passive = standalone.reference();
    assert!(passive.is_current());
    drop(standalone);
    assert!(!passive.is_current());
    assert!(replacement.is_current());
    drop((owner, first, other, replacement, passive, fx));
    clean(&bank);
}

#[test]
fn empty_owner_does_not_preallocate_its_configured_population_limit() {
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let calls = ConsumerCalls::try_new(
        Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS)),
        1,
    )
    .unwrap();
    let owner = ConsumerOwner::try_new(bank.clone(), 1_000_000, &calls).unwrap();
    assert_eq!(
        bank.account(ResourceKind::EngineLiveBytesGlobalMax).used(),
        0
    );
    let fx = Fixture::new(&bank);
    let before = bank.account(ResourceKind::EngineLiveBytesGlobalMax).used();
    let first = fx.admit(&owner, "urn:meter:1").unwrap();
    let delta = bank.account(ResourceKind::EngineLiveBytesGlobalMax).used() - before;
    assert!(delta > 0 && delta < 4096);
    drop((first, owner, fx));
    clean(&bank);
}

#[test]
fn long_common_prefix_ids_stay_indexed_through_out_of_order_insert_remove_and_reuse() {
    const COUNT: usize = 512;
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let fx = Fixture::new(&bank);
    let owner = ConsumerOwner::try_new(bank.clone(), 1_000_000, &fx.calls).unwrap();
    let key_str = |i| format!("urn:factory:common-prefix:device:{i:08}");
    for i in 0..COUNT {
        drop(fx.admit(&owner, &key_str(i * 257 % COUNT)).unwrap());
    }
    for i in [0, 1, COUNT / 2, COUNT - 2, COUNT - 1] {
        let handle = owner.get(&id_key(&key_str(i))).unwrap();
        assert_eq!(handle.key().as_public_id(), Some(key_str(i).as_str()));
    }
    let stale = owner.get(&id_key(&key_str(17))).unwrap();
    let before = bank.account(ResourceKind::EngineLiveBytesGlobalMax).used();
    assert!(matches!(
        fx.admit(&owner, &key_str(17)),
        Err(CoreError::Validation(_))
    ));
    assert_eq!(
        bank.account(ResourceKind::EngineLiveBytesGlobalMax).used(),
        before
    );
    for i in (0..COUNT).step_by(17) {
        owner.remove(&id_key(&key_str(i))).unwrap();
    }
    for i in (0..COUNT).step_by(17) {
        drop(fx.admit(&owner, &key_str(i)).unwrap());
    }
    assert!(matches!(
        owner.remove_if_current(&stale),
        Err(CoreError::StaleHandle(_))
    ));
    for i in 0..COUNT {
        assert!(owner.get(&id_key(&key_str(i))).unwrap().is_current());
    }
    drop((stale, owner, fx));
    clean(&bank);
}

#[test]
fn failed_node_admission_refunds_partial_acquisition_and_does_not_consume_a_free_ticket() {
    let kind = ResourceKind::EngineLiveBytesGlobalMax;
    let mut saw_partial = false;
    for extra in (0..=2048).step_by(16) {
        let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
        let fx = Fixture::new(&bank);
        let owner = ConsumerOwner::try_new(bank.clone(), 2, &fx.calls).unwrap();
        let old = fx.admit(&owner, "urn:old").unwrap();
        let other = fx.admit(&owner, "urn:other").unwrap();
        owner.remove(&id_key("urn:old")).unwrap();
        let candidate = fx.qualified(Some("urn:new"), &bank);
        let account = bank.account(kind);
        let hold = bank
            .reserve(kind, account.limit() - account.used() - extra)
            .unwrap();
        let before = bank.account(kind).used();
        let new = match owner.admit_qualified(ConsumerKeySpec::PublicId("urn:new"), candidate) {
            Ok(h) => {
                drop(hold);
                h
            }
            Err(e) => {
                assert!(matches!(
                    e.error().error(),
                    CoreError::Backpressure(_) | CoreError::LimitExceeded { .. }
                ));
                assert!(other.is_current());
                assert!(matches!(
                    owner.get(&id_key("urn:new")),
                    Err(CoreError::NotFound(_))
                ));
                assert_eq!(bank.account(kind).used(), before);
                saw_partial |= bank.account(kind).peak() > before;
                drop(hold);
                owner
                    .admit_qualified(ConsumerKeySpec::PublicId("urn:new"), e.into_input())
                    .unwrap_or_else(|error| panic!("{:?}", error.error()))
            }
        };
        assert_eq!(new.consumer().slot().slot(), old.consumer().slot().slot());
        assert_eq!(
            new.consumer().slot().generation(),
            old.consumer().slot().generation().checked_next().unwrap()
        );
        drop((new, old, other, owner, fx));
        clean(&bank);
    }
    assert!(saw_partial);
}

#[test]
fn mixed_public_lifecycle_stays_consistent_at_small_and_large_populations() {
    use std::collections::BTreeMap;
    for population in [32, 512] {
        let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
        let fx = Fixture::new(&bank);
        let owner = ConsumerOwner::try_new(bank.clone(), 1_000_000, &fx.calls).unwrap();
        let key_str = |i| format!("urn:mixed:{i:05}");
        let mut model: BTreeMap<String, ConsumedThing> = BTreeMap::new();
        let mut retired = Vec::new();
        for i in 0..population {
            let id = key_str(i);
            model.insert(id.clone(), fx.admit(&owner, &id).unwrap());
        }
        let mut seed = 13u64;
        for turn in 0..2000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let id = key_str((seed >> 32) as usize % (population * 2));
            let key = id_key(&id);
            match seed & 3 {
                0 => {
                    if model.contains_key(&id) {
                        assert!(matches!(
                            fx.admit(&owner, &id),
                            Err(CoreError::Validation(_))
                        ));
                    } else {
                        model.insert(id.clone(), fx.admit(&owner, &id).unwrap());
                    }
                }
                1 => {
                    if let Some(old) = model.remove(&id) {
                        owner.remove(&key).unwrap();
                        assert!(!old.is_current());
                        if turn % 3 == 0 {
                            let new = fx.admit(&owner, &id).unwrap();
                            assert_ne!(old.consumer(), new.consumer());
                            model.insert(id.clone(), new);
                        }
                        if retired.len() == 32 {
                            retired.remove(0);
                        }
                        retired.push(old);
                    } else {
                        assert!(matches!(owner.remove(&key), Err(CoreError::NotFound(_))));
                    }
                }
                2 => match (model.get(&id), owner.get(&key)) {
                    (Some(expected), Ok(actual)) => {
                        assert_eq!(expected.consumer(), actual.consumer());
                    }
                    (None, Err(CoreError::NotFound(_))) => {}
                    _ => panic!("model disagrees with lookup"),
                },
                _ => {
                    if let Some(old) = model.get(&id) {
                        let qualified = fx.qualified(Some(&id), &bank);
                        let new = owner
                            .replace_qualified_if_current(old, qualified)
                            .unwrap_or_else(|e| panic!("{:?}", e.error()));
                        assert!(!old.is_current());
                        model.insert(id, new);
                    }
                }
            }
        }
        for old in &retired {
            assert!(matches!(
                owner.remove_if_current(old),
                Err(CoreError::StaleHandle(_))
            ));
        }
        owner.begin_close();
        assert!(model.values().all(|h| !h.is_current()));
        drop((retired, model, owner, fx));
        clean(&bank);
    }
}
