#![cfg(all(feature = "std", target_has_atomic = "ptr"))]
//! Scoped naming, anonymous TD recovery, duplicate rejection, and zero-leak
//! lifecycle checks through [`HostConsumer`].
use clinkz_wot_core::{
    BindingArtifact, BindingArtifactCompatibility, BindingConfigurationDigest, BindingGeneration,
    BindingId, BindingInputRejection, BindingLifetimeFootprint, BindingOperationalError,
    BindingRegistrationIdentity, BindingResourceDeclarations, CoreError, CoreResult, ErrorContext,
    ErrorPhase, HostConsumerBindingRegistration, HostConsumerBindingRegistrationInput,
    InteractionOutput, Operation, OutboundRequest, Payload, RetryClass,
    artifact::ConsumerBindingConfiguration,
    binding::ClientBinding,
    consumer::{
        ConsumerAccessService, ConsumerDataPolicy, ConsumerDataService, ConsumerDefinition,
        ConsumerExecutionInput, ConsumerInstanceRef, ConsumerServices,
    },
    data_schema::PreparedSchema,
    host_accounts::HostResourceAccounts,
};
use clinkz_wot_foundation::*;
use clinkz_wot_planning::{
    HostBindingCompilerRegistration, HostSemanticCompiler, ResolvedBindingInput,
    open_consumer::{ConsumerPreparationTarget, FormSite, WireConvention},
};
use clinkz_wot_servient::consumer::{
    ConsumeOptions, ConsumerAdmissionError, ConsumerDeployment, ConsumerThingKey, HostConsumer,
    HostConsumerLimits,
};
use clinkz_wot_td::{thing::Thing, validate::Validate};
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

const COMPAT: BindingArtifactCompatibility = BindingArtifactCompatibility::new(*b"serv-managed-v01");

fn config() -> ConsumerBindingConfiguration {
    ConsumerBindingConfiguration::for_semantic_host(
        128,
        BindingConfigurationDigest::new([9; 32]),
        COMPAT,
        256,
        32,
    )
    .unwrap()
}

struct StubData;
impl ConsumerDataService for StubData {
    fn qualification_revision(&self) -> u64 {
        0
    }
    fn content_type(&self) -> &str {
        "application/json"
    }
    fn supports_schema(&self, _: &PreparedSchema) -> bool {
        true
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

struct StubCompiler;
impl HostSemanticCompiler for StubCompiler {
    type Artifact = ();
    const WORK: u64 = 1;
    fn compatibility(&self) -> BindingArtifactCompatibility {
        COMPAT
    }
    fn configuration(&self) -> ConsumerBindingConfiguration {
        config()
    }
    fn compile(&self, input: ResolvedBindingInput<'_>) -> CoreResult<()> {
        if input.target.starts_with("http://") && input.operation == Operation::ReadProperty {
            Ok(())
        } else {
            Err(CoreError::UnsupportedOperation(ErrorContext::new(
                ErrorPhase::Selection,
                RetryClass::Never,
            )))
        }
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
        _: &BindingArtifact<clinkz_wot_core::HostBindingArtifact>,
    ) -> Result<
        clinkz_wot_core::HostBindingCallBox<CoreResult<InteractionOutput>>,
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

fn deployment(reject_qualify: Arc<AtomicBool>) -> ConsumerDeployment {
    let binding_id = BindingId::new(1);
    let cfg = config();
    let compiler = HostBindingCompilerRegistration::try_new_semantic(StubCompiler)
        .unwrap_or_else(|e| panic!("{:?}", e.error()));
    let preparation = ConsumerPreparationTarget::new(binding_id, compiler, |_, _| true)
        .with_convention(WireConvention::new("stub-http"));
    let identity = BindingRegistrationIdentity::new(
        binding_id,
        BindingGeneration::INITIAL,
        cfg.configuration(),
        COMPAT,
        0,
    );
    let resources = BindingResourceDeclarations::new(
        BindingLifetimeFootprint::new(1, 64),
        BindingLifetimeFootprint::new(1, 64),
    );
    let execution = HostConsumerBindingRegistration::new(
        HostConsumerBindingRegistrationInput::new(
            identity,
            Box::new(StubClient { reject_qualify }),
            resources,
        ),
    )
    .unwrap_or_else(|e| panic!("{:?}", e.error()));
    ConsumerDeployment::new().with_binding(
        preparation,
        ConsumerExecutionInput {
            execution,
            services: ConsumerServices {
                data: Arc::new(StubData),
                access: Arc::new(StubAccess),
            },
        },
    )
}

#[test]
fn anonymous_and_identified_tds_admit_atomically_recover_by_scoped_name_and_preserve_source_td() {
    let mut thing: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "pump",
        "security": ["n"],
        "securityDefinitions": { "n": { "scheme": "nosec" } },
        "properties": {
            "pressure": {
                "type": "integer",
                "readOnly": true,
                "forms": [{ "href": "http://127.0.0.1/pressure" }]
            }
        }
    }))
    .unwrap();
    thing.validate().unwrap();

    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let reject_qualify = Arc::new(AtomicBool::new(false));
    let consumer = HostConsumer::try_new_with_accounts(
        deployment(reject_qualify.clone()),
        HostConsumerLimits {
            max_things: 4,
            max_calls: 2,
            ..HostConsumerLimits::default()
        },
        bank.clone(),
    )
    .unwrap();

    // Anonymous TD admits with an owner-allocated recoverable key without mutating the TD.
    let anon = consumer.consume(&thing).unwrap();
    assert!(thing.id.is_none());
    let local_key = anon.key().clone();
    assert!(local_key.local_id().is_some());
    drop(anon);
    assert!(consumer.thing(&local_key).unwrap().is_current());

    // Anonymous TD can also be admitted under a caller-supplied alias.
    let aliased = consumer
        .consume_with(&thing, ConsumeOptions::new().with_alias("pump-alias"))
        .unwrap();
    assert!(thing.id.is_none());
    let alias_key = aliased.key().clone();
    assert_eq!(alias_key.as_alias(), Some("pump-alias"));
    drop(aliased);
    assert!(consumer.thing(&alias_key).unwrap().is_current());

    // Identified TD admits under PublicId; duplicate PublicId is rejected.
    thing.id = Some(clinkz_wot_td::data_type::AbsoluteUri::parse("urn:pump").unwrap());
    let identified = consumer.consume(&thing).unwrap();
    let public_key = identified.key().clone();
    assert_eq!(public_key, ConsumerThingKey::public_id("urn:pump").unwrap());
    drop(identified);
    assert!(matches!(
        consumer.consume(&thing),
        Err(ConsumerAdmissionError::Registration(CoreError::Validation(_)))
    ));

    // Listing exposes all three distinct scoped names.
    assert_eq!(
        consumer.list().unwrap(),
        vec![public_key.clone(), alias_key.clone(), local_key.clone()]
    );

    // Late worker failure on a new TD leaves listing untouched and locates the worker error.
    let mut second = thing.clone();
    second.id = Some(clinkz_wot_td::data_type::AbsoluteUri::parse("urn:pump-2").unwrap());
    reject_qualify.store(true, Ordering::Release);
    let err = consumer.consume(&second).unwrap_err();
    assert!(matches!(
        err,
        ConsumerAdmissionError::WorkerQualification {
            definition_index: Some(0),
            site: Some(FormSite::Property(ref p)),
            operation: Some(Operation::ReadProperty),
            ..
        } if p == "pressure"
    ));
    assert!(matches!(
        consumer.thing(&ConsumerThingKey::public_id("urn:pump-2").unwrap()),
        Err(CoreError::NotFound(_))
    ));
    assert_eq!(consumer.list().unwrap().len(), 3);

    // Explicit removals and drop release all Engine backing cleanly.
    consumer.remove(&public_key).unwrap();
    consumer.remove(&alias_key).unwrap();
    consumer.remove(&local_key).unwrap();
    assert!(consumer.list().unwrap().is_empty());
    drop(consumer);
    for kind in ResourceKind::ALL {
        assert_eq!(bank.account(kind).used(), 0, "{kind:?}");
    }
}
