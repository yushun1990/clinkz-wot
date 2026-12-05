#![cfg(all(feature = "std", target_has_atomic = "ptr"))]
//! Scoped naming, anonymous TD recovery, PublicId binding, call-ceiling
//! feasibility, single-owner pool enforcement, reentrant key visiting, and
//! zero-leak lifecycle checks through [`HostConsumer`].
use clinkz_wot_core::{
    BindingArtifact, BindingArtifactCompatibility, BindingConfigurationDigest, BindingGeneration,
    BindingId, BindingInputRejection, BindingLifetimeFootprint, BindingOperationalError,
    BindingRegistrationIdentity, BindingResourceDeclarations, CoreError, CoreResult, ErrorContext,
    ErrorPhase, HostConsumerBindingRegistration, HostConsumerBindingRegistrationInput,
    InteractionOutput, Operation, OutboundRequest, Payload, RetryClass,
    artifact::ConsumerBindingConfiguration,
    binding::ClientBinding,
    consumer::{
        ConsumerAccessService, ConsumerDataBody, ConsumerDataPolicy, ConsumerDataService,
        ConsumerDefinition, ConsumerExecutionInput, ConsumerInstanceRef, ConsumerServices,
    },
    data_schema::PreparedSchema,
};
use clinkz_wot_foundation::*;
use clinkz_wot_planning::{
    HostBindingCompilerRegistration, HostSemanticCompiler, ResolvedBindingInput,
    open_consumer::{ConsumerPreparationTarget, FormSite, WireConvention},
};
use clinkz_wot_servient::consumer::{
    ConsumeOptions, ConsumerAdmissionError, ConsumerDeployment, ConsumerKeySpec,
    ConsumerPoolLimits, ConsumerResourcePool, ConsumerThingKey, HostConsumer, HostConsumerLimits,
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
        256,
        32,
    )
    .unwrap()
}

struct StubData;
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

fn td_with(id: Option<&str>, property: &str) -> Thing {
    let mut value = json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "pump",
        "security": ["n"],
        "securityDefinitions": { "n": { "scheme": "nosec" } },
        "properties": {
            property: {
                "type": "integer",
                "readOnly": true,
                "forms": [{ "href": format!("http://127.0.0.1/{property}") }]
            }
        }
    });
    if let Some(id) = id {
        value["id"] = json!(id);
    }
    let thing: Thing = serde_json::from_value(value).unwrap();
    thing.validate().unwrap();
    thing
}

#[test]
fn anonymous_and_identified_tds_admit_atomically_recover_by_scoped_name_and_preserve_source_td() {
    let mut thing = td_with(None, "pressure");
    let pool = ConsumerResourcePool::default();
    let usage = pool.usage();
    let reject_qualify = Arc::new(AtomicBool::new(false));
    let consumer = HostConsumer::try_new_in_pool(
        deployment(reject_qualify.clone()),
        HostConsumerLimits {
            max_things: 4,
            max_calls: 2,
        },
        &pool,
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

    // Removing keys from inside `visit_keys` succeeds without borrowing panic.
    let mut visited = Vec::new();
    consumer
        .visit_keys(|key| {
            visited.push(key.clone());
            consumer.remove(key).unwrap();
        })
        .unwrap();
    assert_eq!(visited.len(), 3);
    assert!(consumer.list().unwrap().is_empty());

    drop(consumer);
    assert!(usage.all_zero());
}

#[test]
fn public_id_stays_tied_to_described_td_id_on_admission_and_replacement() {
    let consumer = HostConsumer::try_new(
        deployment(Arc::new(AtomicBool::new(false))),
        HostConsumerLimits {
            max_things: 4,
            max_calls: 2,
        },
    )
    .unwrap();
    let usage = consumer.resource_usage();

    let td_a = td_with(Some("urn:thing:a"), "alpha");
    let td_a_v2 = td_with(Some("urn:thing:a"), "alpha_v2");
    let td_b = td_with(Some("urn:thing:b"), "beta");
    let td_anon = td_with(None, "anon_prop");

    let view_a = consumer.consume(&td_a).unwrap();
    let view_b = consumer.consume(&td_b).unwrap();
    let key_a = view_a.key().clone();
    let key_b = view_b.key().clone();

    // Mismatched PublicId on consume_with is refused for both identified and anonymous TDs.
    assert!(matches!(
        consumer.consume_with(&td_b, ConsumeOptions::new().with_key(ConsumerKeySpec::PublicId("urn:thing:c"))),
        Err(ConsumerAdmissionError::Registration(CoreError::Validation(_)))
    ));
    assert!(matches!(
        consumer.consume_with(&td_anon, ConsumeOptions::new().with_key(ConsumerKeySpec::PublicId("urn:thing:c"))),
        Err(ConsumerAdmissionError::Registration(CoreError::Validation(_)))
    ));

    // Replacing PublicId(A) with B's TD or an anonymous TD is refused and keeps A and B intact.
    assert!(matches!(
        consumer.replace(&key_a, &td_b),
        Err(ConsumerAdmissionError::Registration(CoreError::Validation(_)))
    ));
    assert!(matches!(
        consumer.replace_if_current(&view_a, &td_b, ConsumeOptions::default()),
        Err(ConsumerAdmissionError::Registration(CoreError::Validation(_)))
    ));
    assert!(matches!(
        consumer.replace(&key_a, &td_anon),
        Err(ConsumerAdmissionError::Registration(CoreError::Validation(_)))
    ));
    assert!(view_a.is_current());
    assert!(view_a.bind_property_read("alpha").is_ok());
    assert!(view_a.bind_property_read("beta").is_err());
    assert!(view_b.is_current());

    // Replacing PublicId(A) with an updated TD sharing `urn:thing:a` succeeds atomically.
    let updated_a = consumer.replace(&key_a, &td_a_v2).unwrap();
    assert!(!view_a.is_current());
    assert!(updated_a.is_current());
    assert!(updated_a.bind_property_read("alpha_v2").is_ok());

    // Separate preparation + admit_prepared enforces the same PublicId binding and Alias namespace.
    let prepared_b = consumer.prepare(&td_b).unwrap();
    assert_eq!(prepared_b.described_id(), Some("urn:thing:b"));
    assert!(matches!(
        consumer.admit_prepared(ConsumerKeySpec::PublicId("urn:thing:other"), &prepared_b),
        Err(ConsumerAdmissionError::Registration(CoreError::Validation(_)))
    ));
    let aliased_b = consumer
        .admit_prepared(ConsumerKeySpec::Alias("b-alias"), &prepared_b)
        .unwrap();
    let alias_key = aliased_b.key().clone();
    // Alias namespace allows replacing with a different TD freely.
    let replaced_alias = consumer.replace(&alias_key, &td_a).unwrap();
    assert!(replaced_alias.bind_property_read("alpha").is_ok());

    drop((view_a, view_b, updated_a, aliased_b, replaced_alias, prepared_b));
    consumer.remove(&key_a).unwrap();
    consumer.remove(&key_b).unwrap();
    consumer.remove(&alias_key).unwrap();
    drop(consumer);
    assert!(usage.all_zero());
}

#[test]
fn impossible_call_ceiling_refuses_admission_and_preserves_zero_usage() {
    let pool = ConsumerResourcePool::new(ConsumerPoolLimits {
        shared_calls: 0,
        ..ConsumerPoolLimits::default()
    });
    let usage = pool.usage();
    let consumer = HostConsumer::try_new_in_pool(
        deployment(Arc::new(AtomicBool::new(false))),
        HostConsumerLimits::default(),
        &pool,
    )
    .unwrap();

    let td = td_with(Some("urn:thing:zero-calls"), "pressure");
    let err = consumer.consume(&td).unwrap_err();
    assert!(matches!(
        err,
        ConsumerAdmissionError::WorkerQualification {
            core: CoreError::LimitExceeded {
                resource: ResourceKind::PendingHandlerCallsGlobalMax,
                limit: 0,
                requested: Some(1),
                ..
            },
            ..
        }
    ));
    assert!(consumer.is_empty());

    // Separate prepare still succeeds (no execution yet), while admit_prepared refuses.
    let prepared = consumer.prepare(&td).unwrap();
    assert!(matches!(
        consumer.admit_prepared(ConsumerKeySpec::PublicId("urn:thing:zero-calls"), &prepared),
        Err(ConsumerAdmissionError::WorkerQualification {
            core: CoreError::LimitExceeded {
                resource: ResourceKind::PendingHandlerCallsGlobalMax,
                limit: 0,
                ..
            },
            ..
        })
    ));
    assert!(consumer.is_empty());

    drop((prepared, consumer));
    assert!(usage.all_zero());
}
