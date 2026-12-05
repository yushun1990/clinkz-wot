//! Optional Host HTTP/1.1 Consumer Property Read/Write and Producer Property/Action binding.
//!
//! Finite Property responses use qualified TD alternatives with shared schema
//! validation and Binding-owned native status/media identification. Primary
//! defaults are JSON 200 reads and empty 204 writes. The Producer also offers
//! continuing Action POST/GET/DELETE through distinct preparation and manually
//! progressed Servient ownership. See README.md for exact mapping/profile limits.
use clinkz_wot_core::*;
#[cfg(any(feature = "prepare", test))]
use clinkz_wot_foundation::*;
use std::{
    future::Future,
    net::{IpAddr, SocketAddr},
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    task::{Context, Poll},
};
#[cfg(feature = "prepare")]
mod compiler;
mod finite_listener;
#[cfg(feature = "prepare")]
mod finite_preparation;
mod finite_producer;
pub use finite_listener::HttpFiniteListener;
#[cfg(feature = "prepare")]
pub use finite_preparation::{HttpFiniteProducer, HttpProducerEndpoint};
#[cfg(test)]
mod identity_tests;
mod producer;
use clinkz_wot_codec_json as producer_validation;
pub use finite_producer::{HttpFiniteBinding, HttpFiniteConfig, HttpFiniteReply};
mod address;
mod definition;
#[cfg(feature = "prepare")]
pub use definition::preparation::{HttpDefinitionCompiler, HttpDefinitionCursor};
pub use definition::{HttpBoundRequest, HttpRequestDefinition};
mod program;
mod responses;
mod security;
pub use producer::{
    HttpProducerConfig, HttpProducerDefinition, HttpProducerExecutor, HttpProducerInstallation,
    HttpProducerProgram, producer_execution,
};
pub use security::{
    HttpApiKey, HttpApiKeyVerifier, HttpBasicCredentials, HttpBasicVerifier, HttpClientAccess,
    HttpClientTls, HttpServerSecurity, HttpVerifierRegistration,
};
#[cfg(feature = "prepare")]
mod producer_compiler;
#[cfg(feature = "prepare")]
pub use producer_compiler::try_producer_registration;
mod action_consumer;
mod transport;
pub use action_consumer::{HttpActionConsumer, HttpActionProgram};
#[cfg(feature = "prepare")]
pub use action_preparation::HttpActionPreparation;
#[cfg(feature = "prepare")]
use compiler::HttpCompiler;
use program::{COMPATIBILITY, HttpArtifact};

const BODY: u64 = 4096;
const MEDIA: u64 = 32;
// All immutable behavior (including dependency configuration) is versioned here.
// Bump this encoding when any supported behavior or private ceiling changes.
const PRIVATE_POLICY: &[u8] = concat!(
    "clinkz-http-ip-v20\0",
    "explicit-request-definition-v2;single-typed-native-input;derived-equality;exact-input-backing;header8/1024;responses33;exact-config;fresh-IP-template-target;shared-original-account;inline-call-materialization;",
    "TD-responses33;unique-terminal-native-status;explicit-success;branch-schema;JSON-or-JSON-UTF8-response;media32;",
    "hyper1.12.0(client,http1);httparse1.10.1(std);hyper-util0.1.20(tokio);",
    "tokio1.52.3(net,rt);http-body-util0.1.3;bytes1.11.1;socket2-0.6.4;",
    "GET-read-PUT-write-default;operation-scoped;explicit-read-GET,POST,PUT,PATCH,DELETE;write-PUT;header8/1024;NoSec;read200-json;write204-empty-noCL-noTE-through-peer-EOF;write-head-private-until-EOF;write-head-delivery-shares-callback-credit;json4096-input;noCE;noUpgrade;no1xx;http1.1;IP;target256;",
    "Thing-root-readmultiple-explicit-POST200;TD-default-name-array4096;original-selection-bitmap;empty-selection;exact-selected-map;no-query-convention;",
    "Thing-root-writeall-PUT204-empty-through-EOF;exact-writable-input-map;no-readOnly;group-completion-not-atomic;noReplay;",
    "Thing-root-writemultiple-PUT204;validated-selected-writable-map;empty-selection-native;no-member-report-or-atomicity;",
    "Thing-root-queryall-explicit-GET200;draft-status-arrays;unique-absolute-href256;records128;per-Action-output;no-local-control-authority;",
    "Thing-root-readall-GET200;exact-readable-Property-map;type-only-members;no-missing-extra-duplicate-writeOnly;members32-names256-total4096;validation-work=body40+media2;",
    "noUserinfo;noFragment;RFC6570-simple-query-continuation;vars8-names32-values128;fixed-scheme-IP-host;dynamic-port-path-query;root-query-origin-form-slash;target256;actual-target-permission-and-exact-credential-audience;cleartext-permission;",
    "fresh;concurrency1-until-exchange-retirement;retained-result-independent;header32/8192inclusive;body4096;",
    "trailer32/8192exclusive-duplicates-count;hyper-cumulative-extensions<16384;",
    "wire32768;read4096;paid-callback4096;hyperbuf8192-adaptive;writevFalse;",
    "trailer-discard-unannounced;declaration-empty-elements-ignore-SP-HTAB;",
    "forbidden-trailer=content-type,content-length,transfer-encoding,content-encoding,trailer,upgrade,connection,host,te;",
    "noTEadvertisement;single-chunked;noTEandCL;singleCL;",
    "call-owned-driver;noSpawn;local-drop-before-settlement;noNetworkWait;",
    "SDK-disposal-may-allocate;noPool;noRetry;optional-TLS13-security-composition-PropertyReadWrite;noDNS;",
    "connect-io=DeploymentFailure;",
    "action-consumer-POST202-accepted-id;GET200-running-completed-failed;DELETE200-cancelling-terminal;",
    "action-id=hex16-u32;control-selected-template-id;Location-never-followed;",
    "action-head16/8192;singleCL;json-envelope8192;output4096;wire16384-through-EOF;",
    "action-noTE-noCE-noUpgrade-noTrailers-no1xx;duplicate-envelope-fields-refuse;",
    "action-borrowed-RawValue;io4096-per-poll;one-exchange-per-registration;noReplay"
).as_bytes();
const PRIVATE: [u8; 32] = sha2_const_stable::Sha256::new()
    .update(PRIVATE_POLICY)
    .finalize();

/// Immutable native HTTP Consumer configuration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HttpConsumerConfig {
    configuration: ConsumerBindingConfiguration,
    secure: bool,
}
impl HttpConsumerConfig {
    /// Explicitly permits cleartext HTTP to application-selected IP literals.
    /// Construction does not inspect a runtime or perform I/O.
    pub fn for_cleartext_ip() -> CoreResult<Self> {
        Ok(Self {
            configuration: ConsumerBindingConfiguration::for_semantic_host(
                64,
                BindingConfigurationDigest::new(PRIVATE),
                COMPATIBILITY,
                BODY,
                BODY,
                MEDIA,
            )?,
            secure: false,
        })
    }
    /// HTTPS/IP, independently qualified security, finite Property Read/Write. Trust roots are a
    /// separate live Binding dependency and are never native program content.
    pub fn for_https_ip() -> CoreResult<Self> {
        Ok(Self {
            configuration: ConsumerBindingConfiguration::for_semantic_host(
                64,
                BindingConfigurationDigest::new(
                    sha2_const_stable::Sha256::new()
                        .update(PRIVATE_POLICY)
                        .update(b"TLS13-composed-IP-v2")
                        .finalize(),
                ),
                COMPATIBILITY,
                BODY,
                BODY,
                MEDIA,
            )?,
            secure: true,
        })
    }
}

fn error(code: u16, cause: &'static str) -> CoreError {
    resource_error(code, cause, ResourceFailureDomain::BindingPolicy)
}
fn resource_error(code: u16, cause: &'static str, domain: ResourceFailureDomain) -> CoreError {
    CoreError::Binding(
        ErrorContext::new(ErrorPhase::Binding, RetryClass::Never)
            .with_resource_failure(BindingConfigurationDigest::new(PRIVATE), domain, None, None)
            .with_redacted_cause(code, cause),
    )
}
fn reject(
    request: OutboundRequest,
    config: HttpConsumerConfig,
    domain: ResourceFailureDomain,
    unsupported: bool,
) -> BindingInputRejection<OutboundRequest> {
    let context = ErrorContext::new(ErrorPhase::Binding, RetryClass::Never)
        .with_plan(request.plan_id())
        .with_binding(request.binding_id(), request.binding_generation())
        .with_resource_failure(config.configuration.private_policy(), domain, None, None)
        .with_redacted_cause(600, "HTTP request cannot be accepted");
    BindingInputRejection::new(
        request,
        BindingOperationalError::new(if unsupported {
            CoreError::UnsupportedOperation(context)
        } else {
            CoreError::Backpressure(context)
        }),
    )
}

struct Target {
    address: SocketAddr,
    uri: hyper::Uri,
}
impl Target {
    fn parse(text: &str) -> CoreResult<Self> {
        Self::parse_for(text, false)
    }
    fn parse_for(text: &str, secure: bool) -> CoreResult<Self> {
        Self::parse_port(text, secure, false)
    }
    fn parse_port(text: &str, secure: bool, draft_port: bool) -> CoreResult<Self> {
        if text.len() > 256
            || text
                .bytes()
                .any(|c| c <= 32 || c >= 127 || b"#{}\\".contains(&c))
        {
            return Err(error(601, "unsupported HTTP target"));
        }
        let uri: hyper::Uri = text
            .parse()
            .map_err(|_| error(601, "unsupported HTTP target"))?;
        let authority = uri
            .authority()
            .ok_or_else(|| error(601, "missing HTTP authority"))?;
        if uri.scheme_str() != Some(if secure { "https" } else { "http" })
            || (authority.as_str().contains('@') || authority.as_str().ends_with(':'))
        {
            return Err(error(601, "cleartext IP target required"));
        }
        let host = uri.host().ok_or_else(|| error(601, "missing HTTP host"))?;
        let ip: IpAddr = host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse()
            .map_err(|_| error(601, "IP literal required"))?;
        // Authority::port() returns None for an out-of-range explicit port.
        // Distinguish that from absent syntax before applying the default.
        let suffix = &authority.as_str()[host.len()..];
        let port = if suffix.is_empty() {
            if uri.scheme_str() == Some("https") {
                443
            } else {
                80
            }
        } else {
            suffix
                .strip_prefix(':')
                .and_then(|p| p.parse::<u16>().ok())
                .ok_or_else(|| error(601, "invalid HTTP port"))?
        };
        if port == 0 && !draft_port {
            return Err(error(601, "invalid HTTP port"));
        }
        Ok(Self {
            address: SocketAddr::new(ip, port),
            uri,
        })
    }
}

struct Client {
    tls: Option<HttpClientTls>,
    config: HttpConsumerConfig,
    busy: Arc<AtomicBool>,
}
type Exchange = Pin<Box<dyn Future<Output = CoreResult<crate::responses::HttpResponse>> + Send>>;
struct Call {
    request: Option<OutboundRequest>,
    tls: Option<HttpClientTls>,
    target: Option<(Target, HttpArtifact)>,
    handle: tokio::runtime::Handle,
    future: Option<Exchange>,
    allowance: Arc<AtomicUsize>,
    // Take the original occupancy once at settlement or local disposal. A
    // later drop cannot unlock a successor using the same endpoint.
    busy: Option<Arc<AtomicBool>>,
}
impl Drop for Call {
    fn drop(&mut self) {
        self.retire();
    }
}

impl binding::ClientBinding for Client {
    fn qualification_revision(&self) -> u64 {
        0
    }

    fn supports_operation(&self, operation: clinkz_wot_core::Operation) -> bool {
        matches!(
            operation,
            Operation::ReadProperty
                | Operation::WriteProperty
                | Operation::QueryAllActions
                | Operation::ReadAllProperties
                | Operation::ReadMultipleProperties
                | Operation::WriteAllProperties
                | Operation::WriteMultipleProperties
        )
    }
    fn consumer_configuration(&self) -> Option<ConsumerBindingConfiguration> {
        Some(self.config.configuration)
    }
    fn artifact_compatibility(&self) -> BindingArtifactCompatibility {
        COMPATIBILITY
    }
    fn qualify_finite(
        &self,
        definition: &consumer::ConsumerDefinition,
        _: &dyn consumer::ConsumerDataService,
        access: &dyn consumer::ConsumerAccessService,
    ) -> CoreResult<()> {
        let program = definition::instructions(definition.artifact())
            .ok_or_else(|| error(601, "incompatible HTTP artifact"))?;
        let security =
            security::HttpSecurity::selected_requirement(definition.content().security())?;
        if !definition::matches_configuration(definition.artifact(), self.config.configuration)
            || program.operation != definition.operation()
            || (definition.content().schemas().input().is_some()
                && definition.request_media() != "application/json")
            || program.target() != definition.target()
            || program.secure != self.config.secure
            || (self.config.secure && self.tls.is_none())
            || (!self.config.secure && security != 0)
            || program.authentication.selected() != Some(security)
            || (security != 0
                && !access.supports_native_grant(
                    definition.content().security(),
                    std::any::TypeId::of::<security::HttpGrant>(),
                ))
            || !program
                .responses
                .matches(definition.content(), definition.request_media())
        {
            return Err(error(601, "incompatible HTTP mapping"));
        }
        Ok(())
    }

    fn supports_uri_variables(&self) -> bool {
        true
    }
    fn resolve_target(
        &self,
        target: &str,
        variables: &[(&str, &str)],
        artifact: &BindingArtifact<HostBindingArtifact>,
    ) -> CoreResult<Box<str>> {
        let program = definition::instructions(artifact)
            .ok_or_else(|| error(601, "incompatible HTTP artifact"))?;
        if program.target() != target || program.secure != self.config.secure {
            return Err(error(601, "incompatible HTTP mapping"));
        }
        address::resolve(
            target,
            variables,
            self.config.secure,
            self.config.configuration.target_capacity(),
        )
    }
    fn invoke(
        &self,
        request: OutboundRequest,
        artifact: &BindingArtifact<HostBindingArtifact>,
    ) -> Result<
        HostBindingCallBox<CoreResult<InteractionOutput>>,
        BindingInputRejection<OutboundRequest>,
    > {
        if request.uri_variables().len() > uri_variables::MAX_VARIABLES {
            return Err(reject(
                request,
                self.config,
                ResourceFailureDomain::BindingPolicy,
                true,
            ));
        }
        let mut variables = [("", ""); uri_variables::MAX_VARIABLES];
        for (out, (name, value)) in variables.iter_mut().zip(request.uri_variables()) {
            *out = (name.as_str(), value.as_str());
        }
        let target = definition::instructions(artifact).and_then(|a| {
            let expanded = address::resolve(
                a.target(),
                &variables[..request.uri_variables().len()],
                self.config.secure,
                self.config.configuration.target_capacity(),
            )
            .ok()?;
            if request
                .destination()
                .is_some_and(|d| d != expanded.as_ref())
                || (!request.uri_variables().is_empty() && request.destination().is_none())
            {
                return None;
            }
            let mut program = a;
            program.target[..expanded.len()].copy_from_slice(expanded.as_bytes());
            program.target_len = expanded.len() as u16;
            Some((
                Target::parse_for(&expanded, self.config.secure).ok()?,
                program,
            ))
        });
        let Some(target) = target else {
            return Err(reject(
                request,
                self.config,
                ResourceFailureDomain::BindingPolicy,
                true,
            ));
        };
        if self.config.secure != (target.0.uri.scheme_str() == Some("https"))
            || self.config.secure != target.1.secure
            || (self.config.secure && self.tls.is_none())
            || match target.1.authentication.selected() {
                Some(0) => request.security().is_some(),
                Some(branch) => request
                    .security()
                    .and_then(|s| s.downcast_ref::<security::HttpGrant>())
                    .is_none_or(|g| {
                        !g.for_binding(&request)
                            || g.branch != branch
                            || g.check(target.1.target()).is_err()
                    }),
                None => true,
            }
            || (!self.config.secure && request.security().is_some())
        {
            return Err(reject(
                request,
                self.config,
                ResourceFailureDomain::BindingPolicy,
                true,
            ));
        }
        if target.1.operation != request.operation()
            || match (request.operation(), request.input()) {
                (
                    Operation::ReadProperty
                    | Operation::QueryAllActions
                    | Operation::ReadAllProperties,
                    None,
                ) => false,
                (
                    Operation::WriteProperty
                    | Operation::WriteAllProperties
                    | Operation::WriteMultipleProperties,
                    Some(payload),
                ) => producer_validation::validate_payload(
                    &clinkz_wot_core::data_schema::PreparedSchema::Any,
                    payload,
                )
                .is_err(),
                (Operation::ReadMultipleProperties, Some(payload)) => {
                    producer_validation::validate_payload(
                        &clinkz_wot_core::data_schema::PreparedSchema::Type(
                            clinkz_wot_core::data_schema::ValueType::Array,
                        ),
                        payload,
                    )
                    .is_err()
                }
                _ => true,
            }
        {
            return Err(reject(
                request,
                self.config,
                ResourceFailureDomain::BindingPolicy,
                true,
            ));
        }
        let handle = match transport::runtime() {
            Ok(h) => h,
            Err(_) => {
                return Err(reject(
                    request,
                    self.config,
                    ResourceFailureDomain::DeploymentFailure,
                    false,
                ));
            }
        };
        if self
            .busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(reject(
                request,
                self.config,
                ResourceFailureDomain::BindingPolicy,
                false,
            ));
        }
        let call = Call {
            request: Some(request),
            tls: self.tls.clone(),
            target: Some(target),
            handle,
            future: None,
            allowance: Arc::new(AtomicUsize::new(0)),
            busy: Some(self.busy.clone()),
        };
        match HostBindingCallBox::try_new(call) {
            Ok(call) => Ok(call),
            Err(mut call) => Err(reject(
                call.request.take().unwrap(),
                self.config,
                ResourceFailureDomain::DeploymentFailure,
                false,
            )),
        }
    }
}
impl Call {
    fn retire(&mut self) {
        drop(self.future.take());
        drop(self.target.take());
        // The connection and complete SDK driver are gone before another call
        // can acquire the registration. Taking this lease makes later Drop inert.
        if let Some(busy) = self.busy.take() {
            busy.store(false, Ordering::Release);
        }
    }
    fn cancelled(&mut self) -> BindingCallSettlement<CoreResult<InteractionOutput>> {
        self.retire();
        BindingCallSettlement::Cancelled {
            retry_class: RetryClass::Never,
            disposition: BindingCancellationDisposition::Complete {
                successor: NoCleanupSuccessor,
            },
        }
    }
}
impl HostBindingCall<CoreResult<InteractionOutput>> for Call {
    fn lifetime_footprint(&self) -> BindingLifetimeFootprint {
        // Protocol future/buffers/reactor allocations are private, not engine
        // carrier bytes. Full engine-held call representation is charged here.
        BindingLifetimeFootprint::new(
            1,
            (std::mem::size_of::<Self>()
                + if self
                    .request
                    .as_ref()
                    .is_some_and(|r| r.security().is_some())
                {
                    std::mem::size_of::<security::HttpGrant>() + 2 * std::mem::size_of::<usize>()
                } else {
                    0
                }) as u64,
        )
    }
    fn next_deadline(&self) -> Option<Deadline> {
        self.request.as_ref().unwrap().deadline()
    }
    fn poll_result(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<CoreResult<InteractionOutput>> {
        if let Some(grant) = self
            .request
            .as_ref()
            .unwrap()
            .security()
            .and_then(|s| s.downcast_ref::<security::HttpGrant>())
        {
            let target = self
                .target
                .as_ref()
                .map(|(_, instructions)| instructions.target());
            // The grant owns the exact destination after target moves to the
            // connection future; its check never refreshes a rotated credential.
            if let Err(error) = grant.check(target.unwrap_or(grant.target())) {
                self.retire();
                return Poll::Ready(Err(error));
            }
        }
        self.allowance.store(4096, Ordering::Relaxed);
        if self.future.is_none() {
            let Some((target, instructions)) = self.target.take() else {
                return Poll::Ready(Err(error(602, "HTTP call already retired")));
            };
            self.future = Some(Box::pin(transport::exchange_secured(
                target,
                instructions,
                self.request.as_ref().unwrap().input().cloned(),
                self.allowance.clone(),
                self.tls.clone(),
                self.request.as_ref().unwrap().security().cloned(),
            )));
        }
        let handle = self.handle.clone();
        let _entered = handle.enter();
        match self.future.as_mut().unwrap().as_mut().poll(cx) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(result) => {
                self.retire();
                let request = self.request.as_ref().unwrap();
                let result = result.map_err(|cause| {
                    if cause.security_reason().is_some() {
                        return cause;
                    }
                    CoreError::Binding(
                        (*cause.context())
                            .with_plan(request.plan_id())
                            .with_binding(request.binding_id(), request.binding_generation()),
                    )
                });
                Poll::Ready(result.and_then(
                    |crate::responses::HttpResponse {
                         code: status,
                         selection,
                         status: semantic_status,
                         empty,
                         media,
                         body,
                     }| {
                        let output = if empty {
                            InteractionOutput::empty()
                        } else {
                            InteractionOutput::with_data(Payload::new(body, media))
                        };
                        output
                            .with_status(semantic_status)
                            .try_with_metadata(
                                InteractionOutputMetadata::default()
                                    .with_untrusted_binding_response(
                                        BindingResponseMetadata::new(
                                            request.binding_id(),
                                            request.binding_generation(),
                                            request.plan_id(),
                                            selection,
                                        )
                                        .with_native_status(status),
                                    ),
                            )
                            .ok_or_else(|| error(609, "HTTP metadata rejected"))
                    },
                ))
            }
        }
    }
    fn start_cancel(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
        _: CleanupPhaseContext,
    ) -> CoreResult<StartStatus<BindingCallSettlement<CoreResult<InteractionOutput>>>> {
        Ok(StartStatus::Ready(self.cancelled()))
    }
    fn poll_cancel(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<CoreResult<BindingCallSettlement<CoreResult<InteractionOutput>>>> {
        Poll::Ready(Ok(self.cancelled()))
    }
}

/// Creates the runtime registration without a TD parser or compiler.
pub fn try_consumer_execution(
    config: HttpConsumerConfig,
    binding_id: BindingId,
    binding_generation: BindingGeneration,
    diagnostic_ordinal: u32,
) -> CoreResult<HostConsumerBindingRegistration> {
    consumer_execution(
        config,
        binding_id,
        binding_generation,
        diagnostic_ordinal,
        None,
    )
}
/// Creates an HTTPS runtime registration for the selected native configuration
/// and the supplied trust roots.
pub fn try_https_consumer_execution(
    config: HttpConsumerConfig,
    tls: HttpClientTls,
    binding_id: BindingId,
    binding_generation: BindingGeneration,
    diagnostic_ordinal: u32,
) -> CoreResult<HostConsumerBindingRegistration> {
    consumer_execution(
        config,
        binding_id,
        binding_generation,
        diagnostic_ordinal,
        Some(tls),
    )
}

fn consumer_execution(
    config: HttpConsumerConfig,
    binding_id: BindingId,
    binding_generation: BindingGeneration,
    diagnostic_ordinal: u32,
    tls: Option<HttpClientTls>,
) -> CoreResult<HostConsumerBindingRegistration> {
    if config.secure != tls.is_some() {
        return Err(security::denied(SecurityFailureReason::ProviderFailure));
    }
    let identity = BindingRegistrationIdentity::new(
        binding_id,
        binding_generation,
        config.configuration.configuration(),
        COMPATIBILITY,
        diagnostic_ordinal,
    );
    let resources = BindingResourceDeclarations::new(
        BindingLifetimeFootprint::new(3, std::mem::size_of::<Client>() as u64 + 32),
        BindingLifetimeFootprint::new(16, 8192),
    )
    .with_transient(BindingTransientFootprint::new(16384));
    HostConsumerBindingRegistration::new(HostConsumerBindingRegistrationInput::new(
        identity,
        Box::new(Client {
            tls,
            config,
            busy: Arc::new(AtomicBool::new(false)),
        }),
        resources,
    ))
    .map_err(|e| e.error().error().clone())
}
#[cfg(test)]
mod qualification {
    use super::*;
    #[test]
    fn concrete_layouts_and_ip_target_eligibility() {
        let target = Target::parse("http://127.0.0.1/a").unwrap();
        let future = transport::exchange(
            target,
            HttpArtifact::default(),
            None,
            Arc::new(AtomicUsize::new(0)),
        );
        println!(
            "Call={}/{} Client={}/{} Target={}/{} exchange={}/{}",
            size_of::<Call>(),
            align_of::<Call>(),
            size_of::<Client>(),
            align_of::<Client>(),
            size_of::<Target>(),
            align_of::<Target>(),
            size_of_val(&future),
            align_of_val(&future)
        );
        assert!(Target::parse("http://[::1]:8080/a?x=1").is_ok());
        for text in [
            "http://127.0.0.1:/a",
            "http://127.0.0.1/a#f",
            "http://127.0.0.1/{x}",
            "http://127.0.0.1:65536/a",
            "http://127.0.0.1:0/a",
            "http://localhost/a",
            "https://127.0.0.1/a",
            "http://user@127.0.0.1/a",
            "http://127.0.0.1/a\\b",
        ] {
            assert!(Target::parse(text).is_err(), "{text}");
        }
    }
}

mod producer_transport;

mod action_producer;
pub use action_producer::{
    HttpActionDefinition, HttpActionDelivery, HttpActionExchangeIdentity, HttpActionRuntime,
};
#[cfg(feature = "prepare")]
mod action_preparation;
#[cfg(feature = "prepare")]
pub use action_preparation::HttpActionProducer;

/// Static support for HTTP credential schemes and their native placements.
#[cfg(feature = "prepare")]
#[derive(Clone, Copy, Debug)]
pub enum HttpConsumerSecurity {
    NoSec,
    Basic,
    ApiKey,
    BasicAndApiKey,
}
#[cfg(feature = "prepare")]
impl HttpConsumerSecurity {
    fn mask(self) -> u8 {
        match self {
            Self::NoSec => 0,
            Self::Basic => 1,
            Self::ApiKey => 2,
            Self::BasicAndApiKey => 3,
        }
    }
}

#[cfg(feature = "prepare")]
fn preparation_target(
    id: BindingId,
    compiler: clinkz_wot_planning::HostBindingCompilerRegistration,
    security: HttpConsumerSecurity,
) -> clinkz_wot_planning::open_consumer::ConsumerPreparationTarget {
    clinkz_wot_planning::open_consumer::ConsumerPreparationTarget::new(
        id,
        compiler,
        move |content, media| {
            content.supports_data(&HttpConsumerData, media)
                && security::HttpSecurity::selected_requirement(content.security())
                    .is_ok_and(|bits| bits & !security.mask() == 0)
        },
    )
    .with_convention(clinkz_wot_planning::open_consumer::WireConvention::new(
        "w3c-http-v1",
    ))
}

/// Supply HTTP lowering and static JSON/security capabilities. This requires
/// only the intended target configuration and planned scheme support.
#[cfg(feature = "prepare")]
pub fn try_consumer_preparation(
    config: HttpConsumerConfig,
    id: BindingId,
    security: HttpConsumerSecurity,
) -> CoreResult<clinkz_wot_planning::open_consumer::ConsumerPreparationTarget> {
    let compiler = clinkz_wot_planning::HostBindingCompilerRegistration::try_new_semantic(
        HttpCompiler::for_finite(config),
    )
    .map_err(|e| e.error().error().clone())?;
    Ok(preparation_target(id, compiler, security))
}

/// Assemble both inputs for an application that provisions cleartext HTTP
/// locally. Preparation and installation consume the returned inputs separately.
#[cfg(feature = "prepare")]
pub fn try_consumer_registration(
    config: HttpConsumerConfig,
    binding_id: BindingId,
    generation: BindingGeneration,
    ordinal: u32,
) -> CoreResult<(
    clinkz_wot_planning::open_consumer::ConsumerPreparationTarget,
    consumer::ConsumerExecutionInput,
)> {
    Ok((
        try_consumer_preparation(config, binding_id, HttpConsumerSecurity::NoSec)?,
        consumer::ConsumerExecutionInput {
            execution: try_consumer_execution(config, binding_id, generation, ordinal)?,
            services: config.consumer_services(),
        },
    ))
}

/// Assemble the optional local preparation and execution inputs. Capture the
/// configured scheme support independently of current credential contents.
#[cfg(feature = "prepare")]
pub fn try_https_consumer_registration(
    tls: HttpClientTls,
    access: Arc<HttpClientAccess>,
    binding_id: BindingId,
    generation: BindingGeneration,
    ordinal: u32,
) -> CoreResult<(
    clinkz_wot_planning::open_consumer::ConsumerPreparationTarget,
    consumer::ConsumerExecutionInput,
)> {
    let config = HttpConsumerConfig::for_https_ip()?;
    Ok((
        try_consumer_preparation(config, binding_id, access.preparation_security())?,
        consumer::ConsumerExecutionInput {
            execution: try_https_consumer_execution(config, tls, binding_id, generation, ordinal)?,
            services: consumer::ConsumerServices {
                data: Arc::new(HttpConsumerData),
                access,
            },
        },
    ))
}
impl HttpConsumerConfig {
    /// Sets the maximum native destination size, up to 256 bytes.
    pub fn with_target_capacity(mut self, capacity: usize) -> CoreResult<Self> {
        if !(1..=256).contains(&capacity) {
            return Err(error(601, "unsupported HTTP target capacity"));
        }
        self.configuration = ConsumerBindingConfiguration::for_semantic_host(
            capacity,
            self.configuration.private_policy(),
            COMPATIBILITY,
            BODY,
            BODY,
            MEDIA,
        )?;
        Ok(self)
    }
    pub fn consumer_services(self) -> clinkz_wot_core::consumer::ConsumerServices {
        clinkz_wot_core::consumer::ConsumerServices {
            data: Arc::new(HttpConsumerData),
            access: Arc::new(HttpConsumerAccess(self)),
        }
    }
}
struct HttpConsumerData;
impl clinkz_wot_core::execution::ValueValidator for HttpConsumerData {
    fn content_type(&self) -> &str {
        "application/json"
    }
    fn supports(&self, _: &clinkz_wot_core::data_schema::PreparedSchema) -> bool {
        true
    }
    fn body_bytes(&self) -> usize {
        BODY as usize
    }
    fn validate(
        &self,
        schema: &clinkz_wot_core::data_schema::PreparedSchema,
        payload: PayloadView<'_>,
    ) -> CoreResult<()> {
        crate::producer_validation::validate_json(schema, payload.body)
    }
}
impl clinkz_wot_core::consumer::ConsumerDataService for HttpConsumerData {
    fn qualification_revision(&self) -> u64 {
        0
    }

    fn supports_schema(&self, _: &clinkz_wot_core::data_schema::PreparedSchema) -> bool {
        true
    }
    fn action_validator(&self) -> Option<&dyn clinkz_wot_core::execution::ValueValidator> {
        Some(self)
    }
    fn content_type(&self) -> &str {
        "application/json"
    }
    fn supports_media(&self, media: &str) -> bool {
        crate::responses::json_media(media)
    }
    fn minimum_body_bytes(&self, body: consumer::ConsumerDataBody<'_>, media: &str) -> Option<u64> {
        use consumer::ConsumerDataBody::*;
        if !self.supports_media(media) {
            return None;
        }
        match body {
            Value(schema) => producer_validation::minimum_value_body_bytes(schema),
            PropertyMap(schema) => producer_validation::minimum_property_map_body_bytes(schema),
            ReadSelection(_) => Some(2), // []
            SelectedPropertyMap(_) | WriteSelection(_) | ActionStatuses(_) => Some(2), // {}
        }
    }
    fn validate(
        &self,
        schema: &clinkz_wot_core::data_schema::PreparedSchema,
        payload: &Payload,
    ) -> CoreResult<()> {
        // The JSON service evaluates a payload independently of its finite
        // input/output role. The operation owner checks result metadata/shape.
        crate::responses::validate_payload(schema, payload)
    }
    fn policy(&self) -> clinkz_wot_core::consumer::ConsumerDataPolicy {
        clinkz_wot_core::consumer::ConsumerDataPolicy {
            retained_bytes: 32,
            // Conservative bounded Host decoder scratch/stack allowance;
            // no allocator-intercepted or process-wide RAM claim.
            temporary_bytes: 65_536,
            body_bytes: BODY,
            encoded_selection_bytes: BODY + core::mem::size_of::<Payload>() as u64 + 64,
            validation_work: BODY * 80 + MEDIA * 2,
        }
    }
    fn supports_action_statuses(&self, _: &action::ActionCollectionSchema) -> bool {
        true
    }
    fn validate_action_statuses(
        &self,
        schema: &action::ActionCollectionSchema,
        payload: &Payload,
    ) -> CoreResult<()> {
        crate::action_status::validate(schema, payload)
    }
    fn supports_property_map(
        &self,
        _: &clinkz_wot_core::collection::PropertyCollectionSchema,
    ) -> bool {
        true
    }
    fn validate_property_map(
        &self,
        schema: &clinkz_wot_core::collection::PropertyCollectionSchema,
        payload: &Payload,
    ) -> CoreResult<()> {
        producer_validation::validate_property_map(schema, payload)
    }
    fn supports_property_selection(&self, _: &collection::PropertyCollectionSchema) -> bool {
        true
    }
    fn supports_property_write_selection(&self, _: &collection::PropertyCollectionSchema) -> bool {
        true
    }
    fn validate_property_write_map(
        &self,
        schema: &collection::PropertyCollectionSchema,
        payload: &Payload,
    ) -> CoreResult<collection::PropertySelection> {
        producer_validation::validate_property_write_map(schema, payload)
    }
    fn encode_property_selection(
        &self,
        schema: &collection::PropertyCollectionSchema,
        selected: collection::PropertySelection,
    ) -> CoreResult<Payload> {
        producer_validation::encode_property_selection(schema, selected)
    }
    fn validate_selected_property_map(
        &self,
        schema: &collection::PropertyCollectionSchema,
        selected: collection::PropertySelection,
        payload: &Payload,
    ) -> CoreResult<()> {
        producer_validation::validate_selected_property_map(schema, selected, payload)
    }
}
struct HttpConsumerAccess(HttpConsumerConfig);
impl clinkz_wot_core::consumer::ConsumerAccessService for HttpConsumerAccess {
    fn qualification_revision(&self) -> u64 {
        0
    }

    fn supports_action_security(
        &self,
        binding: BindingRegistrationIdentity,
        operation: Operation,
        requirement: &clinkz_wot_core::security::SecurityRequirement,
    ) -> bool {
        !self.0.secure
            && binding.configuration() == self.0.configuration.configuration()
            && matches!(
                operation,
                Operation::InvokeAction | Operation::QueryAction | Operation::CancelAction
            )
            && self.supports_security(requirement)
    }

    fn authorize_instance(
        &self,
        _consumer: &clinkz_wot_core::consumer::ConsumerInstanceRef,
        binding: BindingRegistrationIdentity,
        target: &str,
        operation: Operation,
    ) -> CoreResult<()> {
        clinkz_wot_core::consumer::ConsumerAccessService::authorize(
            self, binding, target, operation,
        )
    }
    fn authorize(
        &self,
        binding: BindingRegistrationIdentity,
        target: &str,
        operation: Operation,
    ) -> CoreResult<()> {
        if binding.configuration() != self.0.configuration.configuration()
            || !matches!(
                operation,
                Operation::ReadProperty
                    | Operation::QueryAllActions
                    | Operation::ReadAllProperties
                    | Operation::ReadMultipleProperties
                    | Operation::WriteAllProperties
                    | Operation::WriteMultipleProperties
                    | Operation::WriteProperty
                    | Operation::InvokeAction
                    | Operation::QueryAction
                    | Operation::CancelAction
            )
        {
            return Err(error(641, "HTTP Consumer policy/configuration mismatch"));
        }
        if matches!(operation, Operation::QueryAction | Operation::CancelAction) {
            action_consumer::check_control_destination(target)
        } else {
            Target::parse(target).map(|_| ())
        }
    }
    fn retained_bytes(&self) -> u64 {
        std::mem::size_of::<Self>() as u64 + 32
    }
    fn work(&self) -> u64 {
        256
    }
}

mod action_status;
