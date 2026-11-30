//! Runtime installation rejects foreign native programs without preparation.
use clinkz_wot_binding_http::{HttpConsumerConfig, try_consumer_execution};
use clinkz_wot_core::{consumer::*, data_schema::*, host_accounts::HostResourceAccounts, *};
use clinkz_wot_foundation::{GatewayDefaultV1, Generation, SlotIndex, StaticResourceProfile};
use std::sync::Arc;

#[test]
fn artifact_handoff_returns_vacant_storage_and_accepts_an_optional_native_value() {
    let slot: Box<dyn HostArtifactStorage> = Box::new(None::<u32>);
    let original = std::ptr::from_ref(slot.as_ref());
    let returned = HostBindingArtifact::try_from_storage(slot).expect_err("vacant program slot");
    assert!(std::ptr::eq(original, returned.as_ref()));
    assert!(returned.payload().is_none());

    let slot = Box::new(Some(None::<u32>));
    let artifact = HostBindingArtifact::try_from_storage(slot)
        .unwrap_or_else(|_| panic!("the optional native program occupies its slot"));
    let artifact = artifact.into_payload::<u32>().unwrap_err();
    assert_eq!(artifact.into_payload::<Option<u32>>().unwrap(), None);
}

#[test]
fn runtime_installation_rejects_foreign_native_data_without_an_io_runtime() {
    let config = HttpConsumerConfig::for_cleartext_ip().unwrap();
    let id = BindingId::new(601);
    let runtime = try_consumer_execution(config, id, BindingGeneration::INITIAL, 0).unwrap();
    let configuration = runtime.consumer_configuration().unwrap();
    let backing = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let registry = ConsumerExecutionRegistry::try_new(
        vec![ConsumerExecutionInput {
            execution: runtime,
            services: config.consumer_services(),
        }],
        &backing,
    )
    .unwrap_or_else(|e| panic!("{:?}", e.error()));
    let content = ConsumerExecutionContent::try_new(
        AffordanceTarget::Property("level".into()),
        Operation::ReadProperty,
        ConsumerFiniteSchemas::Value(ValueSchemas {
            input: None,
            output: Some(PreparedSchema::Type(ValueType::Integer)),
        }),
    )
    .unwrap();
    let bounds = BindingArtifactFootprint::new(1, 0);
    let definition = Arc::new(
        ConsumerDefinition::try_new(ConsumerDefinitionInput {
            content: PreparedConsumerContent::try_new(content, &backing)
                .unwrap_or_else(|e| panic!("{:?}", e.error())),
            binding: id,
            form: 0,
            plan: PlanId::new(SlotIndex::new(0), Generation::INITIAL),
            target: "http://127.0.0.1:1/level".into(),
            configuration,
            content_type: "application/json".into(),
            artifact: BindingArtifact::new(
                configuration.native_compatibility(),
                bounds,
                HostBindingArtifact::try_from_storage(Box::new(Some(())))
                    .unwrap_or_else(|_| panic!("occupied foreign program slot")),
            ),
            funding: Vec::new(),
        })
        .unwrap_or_else(|e| panic!("{:?}", e.error())),
    );
    assert!(
        registry
            .install_definition(&definition, id, backing.clone())
            .is_err()
    );
    assert_eq!(Arc::strong_count(&definition), 1);
}
