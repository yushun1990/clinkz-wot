use clinkz_wot_core::{
    BindingGeneration, BindingId, CoreResult, ThingSlotId,
    consumer::{ConsumerExecutionInput, ConsumerExecutionRegistry, ConsumerInstance},
    host_accounts::HostResourceAccounts,
};
use clinkz_wot_foundation::{
    GatewayDefaultV1, Generation, SlotIndex, StaticResourceProfile, WorkBudget, WorkClass,
};
use clinkz_wot_planning::open_consumer::{
    ConsumerPreparationTarget, ConsumerRegistry, ConsumerSelector,
};
use clinkz_wot_servient_finite::consumer::StandaloneConsumerAssociation;
use clinkz_wot_td::thing::Thing;
use std::sync::Arc;

pub fn work() -> WorkBudget {
    WorkClass::ALL
        .into_iter()
        .fold(WorkBudget::new(), |b, w| b.with_remaining(w, 1_000_000))
}

pub type ConsumerSetup = (ConsumerPreparationTarget, ConsumerExecutionInput);

pub fn http_registration() -> ConsumerSetup {
    use clinkz_wot_binding_http::{HttpConsumerConfig, try_consumer_registration};
    try_consumer_registration(
        HttpConsumerConfig::for_cleartext_ip().unwrap(),
        BindingId::new(600),
        BindingGeneration::INITIAL,
        600,
    )
    .unwrap()
}

#[allow(dead_code)]
pub fn prepare_consumer_required(
    thing: &Thing,
    bank: &Arc<HostResourceAccounts>,
    registration: ConsumerSetup,
    required: &[clinkz_wot_planning::open_consumer::ConsumerOperation<'_>],
) -> CoreResult<(ConsumerInstance, StandaloneConsumerAssociation)> {
    let (target, execution) = registration;
    let registry =
        ConsumerRegistry::try_new(vec![target]).map_err(|r| r.error().error().clone())?;
    let prepared = registry.prepare_required(
        thing,
        GatewayDefaultV1::LIMITS,
        bank.clone(),
        required,
        &mut work(),
        |job| {
            while !job.is_finished() {
                job.step(&mut work(), false);
            }
        },
    )?;
    let execution = ConsumerExecutionRegistry::try_new(vec![execution], bank)
        .map_err(|r| r.error().error().clone())?;
    let (definitions, funding) = execution.install(prepared.definitions(), bank.clone())?;
    let instance = ConsumerInstance::new(ThingSlotId::new(SlotIndex::new(0), Generation::INITIAL));
    let association = StandaloneConsumerAssociation::try_new(
        instance.reference(),
        definitions,
        funding,
        bank.clone(),
    )
    .map_err(|r| r.error().error().clone())?;
    Ok((instance, association))
}

pub fn prepare_consumer(
    thing: &Thing,
    bank: &Arc<HostResourceAccounts>,
    registration: ConsumerSetup,
    selector: ConsumerSelector,
) -> CoreResult<(ConsumerInstance, StandaloneConsumerAssociation)> {
    let (target, execution) = registration;
    let registry =
        ConsumerRegistry::try_new(vec![target]).map_err(|r| r.error().error().clone())?;
    let prepared = registry.prepare(
        thing,
        GatewayDefaultV1::LIMITS,
        bank.clone(),
        selector,
        &mut work(),
        |job| {
            while !job.is_finished() {
                job.step(&mut work(), false);
            }
        },
    )?;
    let execution = ConsumerExecutionRegistry::try_new(vec![execution], bank)
        .map_err(|r| r.error().error().clone())?;
    let (definitions, funding) = execution.install(prepared.definitions(), bank.clone())?;
    let instance = ConsumerInstance::new(ThingSlotId::new(SlotIndex::new(0), Generation::INITIAL));
    let association = StandaloneConsumerAssociation::try_new(
        instance.reference(),
        definitions,
        funding,
        bank.clone(),
    )
    .map_err(|r| r.error().error().clone())?;
    Ok((instance, association))
}
