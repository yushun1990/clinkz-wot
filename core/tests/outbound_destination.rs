use clinkz_wot_core::*;
use clinkz_wot_foundation::{Generation, SlotIndex};

#[test]
fn caller_funded_destination_keeps_the_same_bytes_in_the_last_native_request() {
    let text: Box<str> = "opaque-destination".into();
    let original_pointer = text.as_ptr();
    assert_eq!(
        OutboundDestination::backing_bytes(text.len()),
        Some((text.len() + 4 * size_of::<usize>()) as u64)
    );
    let destination = OutboundDestination::from(text);
    let identity = BindingArtifactIdentity::new(
        PlanSetGeneration::INITIAL,
        PlanId::new(SlotIndex::new(0), Generation::INITIAL),
        BindingId::new(1),
        BindingGeneration::INITIAL,
        BindingConfigurationDigest::new([1; 32]),
        BindingArtifactCompatibility::new([1; 16]),
        BindingArtifactRole::ConsumerCall,
    );
    let request = OutboundRequest::finite(
        BindingArtifactRef::new(identity, SlotIndex::new(0)),
        Operation::ReadProperty,
        None,
        Default::default(),
        None,
    )
    .unwrap()
    .with_destination(destination.clone());
    let settlement_operand = destination.clone();
    assert_eq!(request.destination().unwrap().as_ptr(), original_pointer);
    assert_eq!(settlement_operand.as_ptr(), original_pointer);
    drop(destination);
    drop(settlement_operand);
    assert_eq!(request.destination().unwrap().as_ptr(), original_pointer);
    assert_eq!(request.destination(), Some("opaque-destination"));
}
