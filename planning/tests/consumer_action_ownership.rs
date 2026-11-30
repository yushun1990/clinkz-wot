#![cfg(all(feature = "std", feature = "validated-thing"))]
//! Public preparation accounting; this test Binding performs no native I/O.
use clinkz_wot_core::{consumer_action::*, host_accounts::*, *};
use clinkz_wot_foundation::*;
use clinkz_wot_planning::open_consumer::*;
use clinkz_wot_td::thing::Thing;
use std::{
    any::Any,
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
        drop(attempt(available).unwrap());
        assert_eq!(count.load(Ordering::Relaxed), 1);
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
