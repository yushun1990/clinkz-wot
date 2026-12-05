#![cfg(feature = "prepare")]
//! The public TD-prepared Consumer against the qualified HTTP Producer.
use clinkz_wot_binding_http::*;
use clinkz_wot_core::execution::ValueValidator;
use clinkz_wot_core::{
    consumer::*, consumer_action::*, data_schema::PreparedSchema, host_accounts::*, *,
};
use clinkz_wot_foundation::*;
use clinkz_wot_planning::open_consumer::*;
use clinkz_wot_servient::producer_composition::*;
use clinkz_wot_servient_finite::{consumer_action::*, *};
use clinkz_wot_td::thing::Thing;
use serde_json::{Value, json};
use std::{
    any::Any,
    cell::RefCell,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};
#[path = "support/consumer_read.rs"]
mod finite_fixture;
#[path = "support/action.rs"]
mod fixture;
use fixture::{Counters, addr, budget, key, now, td};
const STRUCTURED_INPUT: &[u8] = br#"{"request":{"level":12.0e0,"label":"\u706f\u5149"}}"#;
const STRUCTURED_OUTPUT: &[u8] = br#"{"result":{"level":2.4e1,"label":"\u5b8c\u6210"}}"#;
fn structured_td(address: std::net::SocketAddr) -> Arc<str> {
    let mut text: Value = serde_json::from_str(&td(address, None)).unwrap();
    let role = |name: &str, minimum, maximum| {
        json!({
            "type":"object", "required":[name], "properties":{
                name:{"type":"object", "required":["level","label"], "properties":{
                    "level":{"type":"integer", "minimum":minimum, "maximum":maximum},
                    "label":{"type":"string", "minLength":2, "maxLength":3}
                }}
            }
        })
    };
    text["actions"]["run"]["input"] = role("request", 1, 12);
    text["actions"]["run"]["output"] = role("result", 20, 30);
    Arc::from(text.to_string())
}
fn cx() -> Context<'static> {
    Context::from_waker(Waker::noop())
}
fn limits() -> ResourceLimits {
    let mut limits = GatewayDefaultV1::LIMITS.clone();
    assert!(limits.set(ResourceKind::PlanCompileWorkUnitsPerStepMax, Some(4096)));
    limits
}
fn bank() -> Arc<HostResourceAccounts> {
    Arc::new(HostResourceAccounts::new(&limits()))
}
fn clean(b: &HostResourceAccounts) {
    for k in ResourceKind::ALL {
        assert_eq!(b.account(k).used(), 0, "{k:?}");
    }
}
fn instance() -> ConsumerInstance {
    ConsumerInstance::new(ThingSlotId::new(SlotIndex::new(1), Generation::INITIAL))
}
fn io() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .unwrap()
}
fn payload(bytes: &[u8]) -> Option<Payload> {
    Some(Payload::new(bytes, "application/json"))
}
#[derive(Default)]
struct Policy {
    denied: AtomicBool,
    reject_output: AtomicBool,
    unavailable: ConsumerAvailabilityState,
    lose_data_on_query_access: AtomicBool,
    validations: AtomicUsize,
    log: Mutex<Vec<(BindingId, Operation, String)>>,
}
struct Data(Arc<Policy>, Arc<dyn ConsumerDataService>);
impl ValueValidator for Data {
    fn content_type(&self) -> &str {
        ConsumerDataService::content_type(self)
    }
    fn supports(&self, schema: &PreparedSchema) -> bool {
        ConsumerDataService::supports_schema(self, schema)
    }
    fn body_bytes(&self) -> usize {
        self.policy().body_bytes as usize
    }
    fn available(&self) -> bool {
        ConsumerDataService::availability(self).is_available()
    }
    fn validate(&self, schema: &PreparedSchema, p: PayloadView<'_>) -> CoreResult<()> {
        self.0.validations.fetch_add(1, Ordering::Relaxed);
        callback(CallbackEdge::Validate);
        if self.0.reject_output.load(Ordering::Relaxed) && p.body == b"24" {
            return Err(invalid());
        }
        self.1.action_validator().unwrap().validate(schema, p)
    }
}
impl ConsumerDataService for Data {
    fn action_validator(&self) -> Option<&dyn ValueValidator> {
        Some(self)
    }

    fn qualification_revision(&self) -> u64 {
        self.1.qualification_revision()
    }

    fn content_type(&self) -> &str {
        "application/json"
    }
    fn policy(&self) -> ConsumerDataPolicy {
        self.1.policy()
    }
    fn availability(&self) -> ConsumerAvailability {
        self.0.unavailable.snapshot()
    }
    fn supports_schema(&self, schema: &PreparedSchema) -> bool {
        self.1.supports_schema(schema)
    }
    fn validate(&self, schema: &PreparedSchema, p: &Payload) -> CoreResult<()> {
        ValueValidator::validate(self, schema, p.view())
    }
}
struct Access(Arc<Policy>, Arc<dyn ConsumerAccessService>);
impl ConsumerAccessService for Access {
    fn qualification_revision(&self) -> u64 {
        0
    }

    fn authorize(&self, b: BindingRegistrationIdentity, t: &str, o: Operation) -> CoreResult<()> {
        self.1.authorize(b, t, o)
    }
    fn supports_action_security(
        &self,
        binding: BindingRegistrationIdentity,
        operation: Operation,
        requirement: &clinkz_wot_core::security::SecurityRequirement,
    ) -> bool {
        self.1
            .supports_action_security(binding, operation, requirement)
    }
    fn authorize_instance(
        &self,
        consumer: &ConsumerInstanceRef,
        b: BindingRegistrationIdentity,
        target: &str,
        op: Operation,
    ) -> CoreResult<()> {
        self.1.authorize_instance(consumer, b, target, op)?;
        callback(CallbackEdge::Access);
        if op == Operation::QueryAction
            && self
                .0
                .lose_data_on_query_access
                .swap(false, Ordering::Relaxed)
        {
            self.0.unavailable.set_available(false);
        }
        self.0
            .log
            .lock()
            .unwrap()
            .push((b.binding_id(), op, target.to_owned()));
        if self.0.denied.load(Ordering::Relaxed) {
            return Err(CoreError::Security {
                reason: SecurityFailureReason::AuthorizationDenied,
                context: ErrorContext::new(ErrorPhase::Binding, RetryClass::Never),
            });
        }
        Ok(())
    }
    fn retained_bytes(&self) -> u64 {
        64 + self.1.retained_bytes()
    }
    fn work(&self) -> u64 {
        1 + self.1.work()
    }
}
fn invalid() -> CoreError {
    CoreError::Validation(ErrorContext::new(ErrorPhase::Validate, RetryClass::Never))
}
fn action_config() -> HttpConsumerConfig {
    HttpConsumerConfig::for_cleartext_ip()
        .unwrap()
        .with_target_capacity(256)
        .unwrap()
}

fn definition(
    text: &str,
    b: Arc<HostResourceAccounts>,
    p: Arc<Policy>,
    separate: bool,
) -> CoreResult<(ConsumerActionDefinition, ConsumerActionExecutions)> {
    let selector = |n| ConsumerSelector {
        binding: Some(BindingId::new(n)),
        ..Default::default()
    };
    let selectors = if separate {
        ConsumerActionSelectors {
            invoke: selector(90),
            query: selector(91),
            cancel: selector(92),
        }
    } else {
        ConsumerActionSelectors::default()
    };
    selected_definition(text, b, p, if separate { 3 } else { 1 }, selectors)
}

fn selected_definition(
    text: &str,
    b: Arc<HostResourceAccounts>,
    p: Arc<Policy>,
    count: u32,
    selectors: ConsumerActionSelectors,
) -> CoreResult<(ConsumerActionDefinition, ConsumerActionExecutions)> {
    let config = action_config();
    let registry = ConsumerActionRegistry::try_new_fixed(
        (0..count)
            .map(|i| HttpActionPreparation::target(config, BindingId::new(90 + i)))
            .collect(),
    )?;
    let thing: Thing = serde_json::from_str(text).unwrap();
    let definition = registry.prepare_action(
        &thing,
        "run",
        selectors,
        &limits(),
        b.clone(),
        &mut budget(),
    )?;
    let actual = config.consumer_services();
    let services = RetainedConsumerServices {
        data: ConsumerServiceOwner::retain_data(Arc::new(Data(p.clone(), actual.data)), &b)
            .map_err(|e| e.error().error().clone())?,
        access: ConsumerServiceOwner::retain_access(Arc::new(Access(p, actual.access)), &b)
            .map_err(|e| e.error().error().clone())?,
    };
    let executors: Vec<_> = (0..count)
        .map(|i| {
            Rc::new(HttpActionConsumer::new(
                config,
                BindingId::new(90 + i),
                BindingGeneration::INITIAL,
                i,
            ))
        })
        .collect();
    let actual = ConsumerActionExecutions::for_definition(&definition, |op| {
        ConsumerActionExecution::new(
            executors[(op.binding.get() - 90) as usize].clone(),
            &services,
        )
    });
    Ok((definition, actual))
}
struct Client {
    association: ConsumerActionAssociation,
    calls: ConsumerActions,
}
fn bind(
    prepared: (ConsumerActionDefinition, ConsumerActionExecutions),
    owner: &ConsumerInstance,
    bank: Arc<HostResourceAccounts>,
    slots: usize,
) -> Client {
    let installed = ConsumerActionInstallation::try_new(Rc::new(prepared.0), prepared.1, &bank)
        .unwrap_or_else(|e| panic!("{:?}", e.error()));
    let association =
        ConsumerActionAssociation::try_new(owner.reference(), installed, bank.clone())
            .unwrap_or_else(|e| panic!("{:?}", e.error()));
    let calls = ConsumerActions::try_new(slots, bank).unwrap();
    Client { association, calls }
}
fn client(
    text: &str,
    b: Arc<HostResourceAccounts>,
    p: Arc<Policy>,
    owner: &ConsumerInstance,
    separate: bool,
    slots: usize,
) -> Client {
    let d = definition(text, b.clone(), p, separate).unwrap_or_else(|e| match e {
        CoreError::LimitExceeded {
            resource,
            limit,
            requested,
            observed,
            ..
        } => panic!("{resource:?} limit={limit} requested={requested:?} used={observed:?}"),
        e => panic!("{e:?}"),
    });
    bind(d, owner, b, slots)
}
struct Producer {
    owner: RawProducerServient,
    exposure: ComposedProducerExposure,
    address: std::net::SocketAddr,
    counts: Rc<Counters>,
    bank: Arc<HostResourceAccounts>,
}
impl Producer {
    fn replace(&mut self) -> ComposedProducerExposure {
        let old = self.exposure.key();
        self.exposure
            .participant_mut::<HttpActionRuntime>(0)
            .unwrap()
            .begin_close();
        let counts = Rc::new(Counters::default());
        let mut next = fixture::create(
            &self.owner,
            key(Generation::INITIAL.checked_next().unwrap()),
            self.address,
            None,
            counts.clone(),
            Some(old),
            self.bank.clone(),
        );
        next.participant_mut::<HttpActionRuntime>(0)
            .unwrap()
            .install_closed()
            .unwrap();
        next.publish(&mut self.owner, &mut budget()).unwrap();
        self.counts = counts;
        std::mem::replace(&mut self.exposure, next)
    }
    fn new() -> Self {
        let address = addr();
        Self::from_text(address, td(address, None), Rc::new(Counters::default()))
    }
    fn structured() -> Self {
        let address = addr();
        let counts = Rc::new(Counters::default());
        *counts.input.borrow_mut() = Some(STRUCTURED_INPUT.to_vec());
        *counts.output.borrow_mut() = Some(STRUCTURED_OUTPUT.to_vec());
        Self::from_text(address, structured_td(address), counts)
    }
    fn from_text(address: std::net::SocketAddr, text: Arc<str>, counts: Rc<Counters>) -> Self {
        let bank = bank();
        let owner = fixture::owner();
        let mut exposure = fixture::create_from_text(
            &owner,
            key(Generation::INITIAL),
            text,
            address,
            None,
            counts.clone(),
            None,
            bank.clone(),
        );
        exposure
            .participant_mut::<HttpActionRuntime>(0)
            .unwrap()
            .install_closed()
            .unwrap();
        let mut result = Self {
            owner,
            exposure,
            address,
            counts,
            bank,
        };
        result
            .exposure
            .publish(&mut result.owner, &mut budget())
            .unwrap();
        result
    }
    fn step(&mut self) {
        let native = self
            .exposure
            .participant_mut::<HttpActionRuntime>(0)
            .unwrap();
        let _ = self.owner.step_actions(native, &mut budget()).unwrap();
        native.take_delivery();
        let _ = self.owner.progress_actions(native, &mut budget()).unwrap();
    }
    fn raw_invoke(&mut self, body: &str) -> String {
        let mut peer = TcpStream::connect(self.address).unwrap();
        peer.set_nonblocking(true).unwrap();
        peer.write_all(format!("POST /run HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", self.address, body.len()).as_bytes()).unwrap();
        let end = Instant::now() + Duration::from_secs(5);
        let mut bytes = Vec::new();
        loop {
            self.step();
            let mut buffer = [0; 512];
            match peer.read(&mut buffer) {
                Ok(0) => return String::from_utf8(bytes).unwrap(),
                Ok(n) => bytes.extend_from_slice(&buffer[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => panic!("{e}"),
            }
            assert!(Instant::now() < end);
        }
    }
    async fn drive(&mut self, h: &ConsumerActionHandle, expected: ConsumerActionState) {
        for _ in 0..1000 {
            self.step();
            h.progress(&mut cx(), now()).unwrap();
            let s = h.state().unwrap();
            if s == expected {
                return;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        panic!("expected {expected:?}, got {:?}", h.state());
    }
    fn finish(mut self) {
        self.counts.complete.set(true);
        for _ in 0..16 {
            self.step();
        }
        let native = self
            .exposure
            .participant_mut::<HttpActionRuntime>(0)
            .unwrap();
        while let Some(s) = self.owner.reap_actions(native, Duration::ZERO).unwrap() {
            drop(s);
        }
        native.begin_close();
        self.exposure
            .retire(&mut self.owner, &mut budget())
            .unwrap();
        drop(self.exposure);
        drop(self.owner);
        clean(&self.bank);
        drop(TcpListener::bind(self.address).unwrap());
    }
}
#[test]
fn accepted_pending_query_completed_uses_selected_forms_and_independent_identity() {
    io().block_on(async {
        let mut producer = Producer::new();
        let b = bank();
        let owner = instance();
        let policy = Arc::new(Policy::default());
        // Unspecified synchronicity is a continuing possibility, not a finite guarantee.
        let mut text: Value = serde_json::from_str(&td(producer.address, None)).unwrap();
        text["actions"]["run"]
            .as_object_mut()
            .unwrap()
            .remove("synchronous");
        let runtime = client(
            &text.to_string(),
            b.clone(),
            policy.clone(),
            &owner,
            true,
            1,
        );
        drop(text);
        let h = runtime
            .calls
            .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
            .ok()
            .unwrap();
        let identity = h.identity().unwrap();
        producer.drive(&h, ConsumerActionState::Pending).await;
        assert_eq!(producer.counts.invoked.get(), 1);
        assert!(h.take_settlement(now()).is_err());
        h.query(now()).unwrap();
        producer.drive(&h, ConsumerActionState::Pending).await;
        assert_eq!(h.identity().unwrap(), identity);
        producer.counts.complete.set(true);
        h.query(now()).unwrap();
        producer.drive(&h, ConsumerActionState::Completed).await;
        // Unread completion retains its slot. No implicit reinvocation on pressure.
        assert!(
            runtime
                .calls
                .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now(),)
                .is_err()
        );
        let settlement = h.take_settlement(now()).unwrap();
        assert_eq!(settlement.identity(), &identity);
        assert_eq!(settlement.result().unwrap().data().unwrap().body, b"24");
        assert_eq!(settlement.effect(), ConsumerEffect::Unknown);
        assert_eq!(
            settlement.selected_form(Operation::QueryAction).unwrap(),
            (definition_identity(91), 1)
        );
        assert!(h.query(now()).is_err());
        let log = policy.log.lock().unwrap();
        assert!(log.iter().any(|(b, o, t)| *b == BindingId::new(91)
            && *o == Operation::QueryAction
            && t.contains("/status?id=")));
        drop(log);
        drop(h);
        drop(runtime);
        drop(owner);
        assert!(b.account(ResourceKind::EngineLiveBytesGlobalMax).used() > 0);
        drop(settlement);
        drop(identity);
        clean(&b);
        producer.finish();
    });
}
fn definition_identity(id: u32) -> BindingRegistrationIdentity {
    HttpActionConsumer::new(
        action_config(),
        BindingId::new(id),
        BindingGeneration::INITIAL,
        id - 90,
    )
    .identity()
}

#[test]
fn structured_actions_validate_both_roles_before_effects_and_keep_original_content_funded() {
    io().block_on(async {
        let mut producer = Producer::structured();
        let b = bank();
        let owner = instance();
        let runtime = client(
            &structured_td(producer.address),
            b.clone(),
            Arc::new(Policy::default()),
            &owner,
            true,
            2,
        );
        for invalid in [
            r#"{}"#,
            r#"{"request":{"level":12}}"#,
            r#"{"request":{"level":13,"label":"ok"}}"#,
            r#"{"request":{"level":12,"label":"a"}}"#,
            r#"{"request":{"level":12,"label":"ok","\u006cevel":11}}"#,
        ] {
            assert!(
                runtime
                    .calls
                    .invoke_action(
                        &runtime.association,
                        payload(invalid.as_bytes()),
                        Deadline::NONE,
                        now(),
                    )
                    .is_err()
            );
            // An independent peer bypasses the Consumer: the qualified Producer
            // must reject this same nested value before handler authorization.
            assert!(producer.raw_invoke(invalid).starts_with("HTTP/1.1 400"));
        }
        assert_eq!(producer.counts.invoked.get(), 0);
        assert_eq!(producer.counts.authorized.get(), 0);
        let first = runtime
            .calls
            .invoke_action(
                &runtime.association,
                payload(STRUCTURED_INPUT),
                Deadline::NONE,
                now(),
            )
            .ok()
            .unwrap();
        producer.drive(&first, ConsumerActionState::Pending).await;
        let second = runtime
            .calls
            .invoke_action(
                &runtime.association,
                payload(STRUCTURED_INPUT),
                Deadline::NONE,
                now(),
            )
            .unwrap_or_else(|e| panic!("{:?}", e.error()));
        producer.drive(&second, ConsumerActionState::Pending).await;
        assert_ne!(first.identity().unwrap(), second.identity().unwrap());
        assert_eq!(producer.counts.invoked.get(), 2);
        // Remote cancellation is a request; a validated result can still follow.
        first.request_cancel(now()).unwrap();
        producer.drive(&first, ConsumerActionState::Pending).await;
        assert_eq!(producer.counts.cancelled.get(), 1);
        producer.counts.complete.set(true);
        for h in [&first, &second] {
            h.query(now()).unwrap();
            producer.drive(h, ConsumerActionState::Completed).await;
        }
        let a = first.take_settlement(now()).unwrap();
        let c = second.take_settlement(now()).unwrap();
        for s in [&a, &c] {
            assert_eq!(s.result().unwrap().data().unwrap().body, STRUCTURED_OUTPUT);
            assert_eq!(s.effect(), ConsumerEffect::Unknown);
        }
        drop((first, second, runtime, owner));
        assert!(b.account(ResourceKind::EngineLiveBytesGlobalMax).used() > 0);
        drop(a);
        assert!(b.account(ResourceKind::EngineLiveBytesGlobalMax).used() > 0);
        drop(c);
        clean(&b);
        producer.finish();
    });
}

#[test]
fn structured_producer_completion_is_checked_against_its_distinct_output_role() {
    io().block_on(async {
        let mut producer = Producer::structured();
        let b = bank();
        let owner = instance();
        let runtime = client(
            &structured_td(producer.address),
            b.clone(),
            Arc::new(Policy::default()),
            &owner,
            false,
            1,
        );
        let h = runtime
            .calls
            .invoke_action(
                &runtime.association,
                payload(STRUCTURED_INPUT),
                Deadline::NONE,
                now(),
            )
            .ok()
            .unwrap();
        producer.drive(&h, ConsumerActionState::Pending).await;
        // Valid input shape and bounds do not qualify an output: the result
        // must have the output role's required names and integer boundaries.
        *producer.counts.output.borrow_mut() = Some(STRUCTURED_INPUT.to_vec());
        producer.counts.complete.set(true);
        h.query(now()).unwrap();
        producer.drive(&h, ConsumerActionState::Failed).await;
        let s = h.take_settlement(now()).unwrap();
        assert!(s.native_result().unwrap().is_err());
        let native = producer
            .exposure
            .participant_mut::<HttpActionRuntime>(0)
            .unwrap();
        let id = native.action_ids().next().unwrap();
        let produced = producer
            .owner
            .acknowledge_action(native, id)
            .unwrap()
            .unwrap();
        assert!(matches!(produced.result(), Err(CoreError::Validation(_))));
        drop(produced);
        assert_eq!(s.effect(), ConsumerEffect::Unknown);
        assert_eq!(producer.counts.invoked.get(), 1);
        drop((s, h, runtime, owner));
        clean(&b);
        producer.finish();
    });
}

struct TracedPreparation(HttpActionPreparation, Arc<Mutex<Vec<usize>>>);
impl ConsumerActionPreparation for TracedPreparation {
    fn binding(&self) -> BindingId {
        self.0.binding()
    }
    fn bounds(&self) -> ConsumerPreparationBounds {
        self.0.bounds()
    }
    fn compile_action(
        &self,
        input: ConsumerActionPreparationInput<'_>,
    ) -> CoreResult<Option<Box<dyn ConsumerActionProgram>>> {
        let Some(PreparedSchema::Object(object)) = &input.schemas.input else {
            panic!()
        };
        self.1
            .lock()
            .unwrap()
            .push(object.properties().as_ptr() as usize);
        self.0.compile_action(input)
    }
}
#[test]
fn action_meaning_is_built_once_and_actual_support_work_and_schema_bounds_still_qualify() {
    let address = addr();
    let text = structured_td(address);
    let config = action_config();
    for case in 0..6 {
        let b = bank();
        let traces = Arc::new(Mutex::new(Vec::new()));
        let registry =
            ConsumerActionRegistry::try_new_fixed(vec![ConsumerActionRegistration::new(
                TracedPreparation(
                    HttpActionPreparation::new(config, BindingId::new(90)),
                    traces.clone(),
                ),
                move |requirements| {
                    HttpActionPreparation::supports(requirements)
                        && (case != 1
                            || [requirements.input, requirements.output]
                                .into_iter()
                                .flatten()
                                .all(|(schema, _)| schema.is_type_only()))
                },
            )])
            .unwrap();
        let mut source: Value = serde_json::from_str(&text).unwrap();
        let mut limits = limits();
        match case {
            2 => {
                assert!(limits.set(ResourceKind::CleanupWorkItemsPerStepMax, Some(1)));
            }
            3 => {
                source["actions"]["run"]["output"]["properties"]["result"]["properties"]["label"]
                    ["pattern"] = json!(".*")
            }
            4 => {
                let mut schema = json!({"type":"integer"});
                for _ in 0..9 {
                    schema = json!({"type":"object","properties":{"x":schema}});
                }
                source["actions"]["run"]["input"] = schema;
            }
            _ => {}
        }
        let thing: Thing = serde_json::from_value(source).unwrap();
        let mut work = budget();
        if case == 5 {
            work = work.with_remaining(WorkClass::ProviderProbes, 0);
        }
        let result = registry.prepare_action(
            &thing,
            "run",
            ConsumerActionSelectors::default(),
            &limits,
            b.clone(),
            &mut work,
        );
        if case == 0 {
            let definition = result.unwrap();
            let trace = traces.lock().unwrap();
            assert_eq!(trace.len(), 3);
            assert!(
                trace.iter().all(|p| *p == trace[0]),
                "each native operation sees the same immutable backing"
            );
            assert!(definition.input().schemas.retained_bytes() > 0);
            assert!(
                b.account(ResourceKind::EngineLiveBytesGlobalMax).used()
                    >= definition.input().schemas.retained_bytes() as u64
            );
            drop(definition);
        } else {
            assert!(result.is_err(), "case {case}");
            assert_eq!(
                traces.lock().unwrap().len(),
                0,
                "without a viable Invoke there is no control family to compile"
            );
        }
        drop((registry, thing));
        clean(&b);
    }
    TcpListener::bind(address).unwrap();
}
#[test]
fn described_cancel_acknowledges_request_and_query_can_still_complete() {
    io().block_on(async {
        let mut producer = Producer::new();
        let b = bank();
        let owner = instance();
        let p = Arc::new(Policy::default());
        let runtime = client(
            &td(producer.address, None),
            b.clone(),
            p.clone(),
            &owner,
            true,
            2,
        );
        let h = runtime
            .calls
            .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
            .ok()
            .unwrap();
        producer.drive(&h, ConsumerActionState::Pending).await;
        h.request_cancel(now()).unwrap();
        assert_eq!(
            h.remote_cancellation().unwrap(),
            ConsumerActionCancellation::Uncertain
        );
        producer.drive(&h, ConsumerActionState::Pending).await;
        assert_eq!(
            h.remote_cancellation().unwrap(),
            ConsumerActionCancellation::Requested
        );
        assert_eq!(producer.counts.cancelled.get(), 1);
        assert!(
            p.log
                .lock()
                .unwrap()
                .iter()
                .any(|(b, op, t)| *b == BindingId::new(92)
                    && *op == Operation::CancelAction
                    && t.contains("/stop?id="))
        );
        h.query(now()).unwrap();
        producer.drive(&h, ConsumerActionState::Pending).await;
        producer.counts.complete.set(true);
        producer.step();
        h.request_cancel(now()).unwrap();
        producer.drive(&h, ConsumerActionState::Pending).await;
        assert_eq!(
            h.remote_cancellation().unwrap(),
            ConsumerActionCancellation::AlreadyTerminal
        );
        assert!(h.take_settlement(now()).is_err());
        h.query(now()).unwrap();
        producer.drive(&h, ConsumerActionState::Completed).await;
        let s = h.take_settlement(now()).unwrap();
        assert!(s.result().is_ok());
        assert_eq!(
            s.remote_cancellation(),
            ConsumerActionCancellation::AlreadyTerminal
        );
        drop(s);
        drop(h);
        drop(runtime);
        drop(owner);
        clean(&b);
        producer.finish();
    });
}
#[test]
fn input_and_completion_validation_and_remote_failure_keep_original_evidence() {
    io().block_on(async {
        for remote_invalid in [false, true] {
            let mut producer = Producer::new();
            let b = bank();
            let owner = instance();
            let p = Arc::new(Policy::default());
            let runtime = client(
                &td(producer.address, None),
                b.clone(),
                p.clone(),
                &owner,
                false,
                2,
            );
            let rejection = runtime
                .calls
                .invoke_action(
                    &runtime.association,
                    payload(b"\"bad\""),
                    Deadline::NONE,
                    now(),
                )
                .err()
                .unwrap();
            assert_eq!(rejection.into_parts().0.unwrap().body.as_ref(), b"\"bad\"");
            assert_eq!(producer.counts.invoked.get(), 0);
            let h = runtime
                .calls
                .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
                .ok()
                .unwrap();
            producer.drive(&h, ConsumerActionState::Pending).await;
            p.reject_output.store(!remote_invalid, Ordering::Relaxed);
            producer.counts.invalid.set(remote_invalid);
            producer.counts.complete.set(true);
            h.query(now()).unwrap();
            producer
                .drive(
                    &h,
                    if remote_invalid {
                        ConsumerActionState::Failed
                    } else {
                        ConsumerActionState::Closed
                    },
                )
                .await;
            let s = h.take_settlement(now()).unwrap();
            assert!(s.result().is_err());
            assert_eq!(s.effect(), ConsumerEffect::Unknown);
            assert_eq!(s.native_result().unwrap().is_err(), remote_invalid);
            if !remote_invalid {
                assert!(matches!(s.first_cause(), Some(CoreError::Validation(_))));
            }
            assert_eq!(producer.counts.invoked.get(), 1);
            drop(s);
            drop(h);
            drop(runtime);
            drop(owner);
            clean(&b);
            producer.finish();
        }
    });
}
#[test]
fn unsupported_invoke_template_can_fall_back_to_a_literal_form() {
    let address = addr();
    let td: Thing = serde_json::from_value(json!({
        "@context":"https://www.w3.org/2022/wot/td/v1.1",
        "title":"Invoke Form fallback",
        "security":["n"], "securityDefinitions":{"n":{"scheme":"nosec"}},
        "actions":{"run":{"uriVariables":{"id":{"type":"string"}},"forms":[
            {"href":format!("http://{address}/first{{?id}}"),"op":"invokeaction","htv:methodName":"POST"},
            {"href":format!("http://{address}/second"),"op":"invokeaction","htv:methodName":"POST"}
        ]}}
    })).unwrap();
    let b = bank();
    let registry = ConsumerActionRegistry::try_new_fixed(vec![HttpActionPreparation::target(
        action_config(),
        BindingId::new(90),
    )])
    .unwrap();
    let prepare = |form| {
        registry.prepare_action(
            &td,
            "run",
            ConsumerActionSelectors {
                invoke: ConsumerSelector {
                    form,
                    ..Default::default()
                },
                ..Default::default()
            },
            &limits(),
            b.clone(),
            &mut budget(),
        )
    };
    assert!(matches!(
        prepare(Some(0)),
        Err(CoreError::UnsupportedOperation(_))
    ));
    clean(&b);
    let literal = prepare(Some(1)).unwrap();
    let automatic = prepare(None).unwrap();
    assert_eq!(automatic.input().invoke.form, literal.input().invoke.form);
    assert_eq!(
        automatic.input().invoke.endpoint,
        literal.input().invoke.endpoint
    );
    drop((literal, automatic));
    clean(&b);
    TcpListener::bind(address).unwrap();
}

#[test]
fn unsupported_described_mappings_and_semantics_refuse_before_io() {
    let address = addr();
    let original: Value = serde_json::from_str(&td(address, None)).unwrap();
    let variants = [
        ("/actions/run/synchronous", json!(true)),
        (
            "/actions/run/forms/1/href",
            json!(format!("mqtt://{address}/status")),
        ),
        ("/actions/run/forms/1/htv:methodName", json!("POST")),
        (
            "/actions/run/forms/2/href",
            json!(format!("http://{address}/invented")),
        ),
        ("/actions/run/uriVariables/id/type", json!("integer")),
    ];
    for (path, replacement) in variants {
        let mut value = original.clone();
        *value.pointer_mut(path).unwrap() = replacement;
        let b = bank();
        assert!(
            definition(
                &value.to_string(),
                b.clone(),
                Arc::new(Policy::default()),
                false
            )
            .is_err()
        );
        clean(&b);
    }
    let mut constrained = original.clone();
    constrained["actions"]["run"]["input"]["multipleOf"] = json!(2);
    let b = bank();
    assert!(
        definition(
            &constrained.to_string(),
            b.clone(),
            Arc::new(Policy::default()),
            false
        )
        .is_err()
    );
    clean(&b);
    let mut security = original;
    security["securityDefinitions"]["n"]["scheme"] = json!("basic");
    let b = bank();
    assert!(
        definition(
            &security.to_string(),
            b.clone(),
            Arc::new(Policy::default()),
            false
        )
        .is_err()
    );
    clean(&b);
    drop(TcpListener::bind(address).unwrap());
}
#[test]
fn local_cancellation_and_cancel_response_loss_do_not_claim_remote_rollback() {
    io().block_on(async {
        for remote_cancel in [false, true] {
            let mut producer = Producer::new();
            let b = bank();
            let owner = instance();
            let runtime = client(
                &td(producer.address, None),
                b.clone(),
                Arc::new(Policy::default()),
                &owner,
                false,
                1,
            );
            let h = runtime
                .calls
                .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
                .ok()
                .unwrap();
            producer.drive(&h, ConsumerActionState::Pending).await;
            if remote_cancel {
                h.request_cancel(now()).unwrap();
                for _ in 0..1000 {
                    h.progress(&mut cx(), now()).unwrap();
                    producer.step();
                    if producer.counts.cancelled.get() == 1 {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
                assert_eq!(producer.counts.cancelled.get(), 1);
            }
            // The Producer accepted cancellation but has not delivered its reply.
            h.cancel_local();
            producer.drive(&h, ConsumerActionState::Closed).await;
            let s = h.take_settlement(now()).unwrap();
            assert!(matches!(s.first_cause(), Some(CoreError::Cancelled(_))));
            assert_eq!(
                s.remote_cancellation(),
                if remote_cancel {
                    ConsumerActionCancellation::Uncertain
                } else {
                    ConsumerActionCancellation::NotRequested
                }
            );
            assert_eq!(s.effect(), ConsumerEffect::Unknown);
            assert_eq!(producer.counts.invoked.get(), 1);
            drop(s);
            drop(h);
            drop(runtime);
            drop(owner);
            clean(&b);
            producer.finish();
        }
    });
}
#[test]
fn capacity_replacement_policy_deadline_and_abandonment_retire_original_work() {
    io().block_on(async {
        for reason in 0..5 {
            let mut producer = Producer::new();
            let b = bank();
            let owner = instance();
            let p = Arc::new(Policy::default());
            let runtime = client(
                &td(producer.address, None),
                b.clone(),
                p.clone(),
                &owner,
                false,
                2,
            );
            let account = b.account(ResourceKind::CleanupItemsMax);
            let remaining = account.limit() - account.used();
            let pressure = b.reserve(ResourceKind::CleanupItemsMax, remaining).unwrap();
            assert!(
                runtime
                    .calls
                    .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now(),)
                    .is_err()
            );
            assert_eq!(producer.counts.invoked.get(), 0);
            drop(pressure);
            let deadline = if reason == 3 {
                Deadline::at(MonotonicInstant::new(ClockId::new(1), 1))
            } else {
                Deadline::NONE
            };
            let h = runtime
                .calls
                .invoke_action(&runtime.association, payload(b"12"), deadline, now())
                .ok()
                .unwrap();
            // Native exchange concurrency is separate from retained invocation capacity.
            assert!(
                runtime
                    .calls
                    .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now(),)
                    .is_err()
            );
            producer.drive(&h, ConsumerActionState::Pending).await;
            match reason {
                0 => owner.revoke(),
                1 => p.denied.store(true, Ordering::Relaxed),
                2 => {
                    // The shared codec becomes a live dependency when a Query
                    // exchange owns a potential application result.
                    h.query(now()).unwrap();
                    p.unavailable.set_available(false);
                }
                3 => {
                    h.progress(&mut cx(), MonotonicInstant::new(ClockId::new(1), 1))
                        .unwrap();
                }
                _ => runtime.calls.begin_close(),
            }
            if reason != 3 {
                producer.drive(&h, ConsumerActionState::Closed).await;
            }
            let s = h.take_settlement(now()).unwrap();
            assert!(s.result().is_err());
            assert_eq!(s.effect(), ConsumerEffect::Unknown);
            assert_eq!(producer.counts.invoked.get(), 1);
            // A new incarnation at the same slot cannot inherit the old handle.
            let replacement = instance();
            assert_ne!(replacement.reference(), owner.reference());
            assert!(h.query(now()).is_err());
            drop(s);
            drop(h);
            drop(runtime);
            drop(owner);
            drop(replacement);
            clean(&b);
            producer.finish();
        }
        let mut producer = Producer::new();
        let b = bank();
        let owner = instance();
        let runtime = client(
            &td(producer.address, None),
            b.clone(),
            Arc::new(Policy::default()),
            &owner,
            false,
            1,
        );
        let h = runtime
            .calls
            .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
            .ok()
            .unwrap();
        producer.drive(&h, ConsumerActionState::Pending).await;
        drop(h);
        runtime.calls.step(&mut cx(), now()).unwrap();
        assert!(runtime.calls.is_idle());
        drop(runtime);
        drop(owner);
        clean(&b);
        producer.finish();
    });
}
#[test]
fn producer_replacement_rejects_original_token_and_cannot_transfer_or_replay_invocation() {
    io().block_on(async {
        let mut producer = Producer::new();
        let b = bank();
        let owner = instance();
        let runtime = client(
            &td(producer.address, None),
            b.clone(),
            Arc::new(Policy::default()),
            &owner,
            false,
            1,
        );
        let old = runtime
            .calls
            .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
            .ok()
            .unwrap();
        producer.drive(&old, ConsumerActionState::Pending).await;
        let old_counts = producer.counts.clone();
        let old_identity = old.identity().unwrap();
        let mut old_exposure = producer.replace();
        old.query(now()).unwrap();
        producer.drive(&old, ConsumerActionState::Closed).await;
        let s = old.take_settlement(now()).unwrap();
        assert!(s.result().is_err());
        assert_eq!(s.effect(), ConsumerEffect::Unknown);
        assert_eq!(producer.counts.invoked.get(), 0);
        assert_eq!(old_counts.invoked.get(), 1);
        // The vacated local slot can be reused only by an explicit new invocation.
        let new = runtime
            .calls
            .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
            .ok()
            .unwrap();
        assert_ne!(new.identity().unwrap(), old_identity);
        assert!(old.request_cancel(now()).is_err());
        producer.drive(&new, ConsumerActionState::Pending).await;
        producer.counts.complete.set(true);
        new.query(now()).unwrap();
        producer.drive(&new, ConsumerActionState::Completed).await;
        new.request_cancel(now()).unwrap_err();
        assert!(new.take_settlement(now()).unwrap().result().is_ok());
        old_counts.complete.set(true);
        let native = old_exposure
            .participant_mut::<HttpActionRuntime>(0)
            .unwrap();
        let _ = producer
            .owner
            .progress_actions(native, &mut budget())
            .unwrap();
        drop(
            producer
                .owner
                .reap_actions(native, Duration::ZERO)
                .unwrap()
                .unwrap(),
        );
        old_exposure
            .retire(&mut producer.owner, &mut budget())
            .unwrap();
        drop(old_exposure);
        drop(old_identity);
        drop(s);
        drop(old);
        drop(new);
        drop(runtime);
        drop(owner);
        clean(&b);
        producer.finish();
    });
}
#[test]
fn absent_controls_are_unsupported_and_never_synthesized() {
    io().block_on(async {
        let mut producer = Producer::new();
        let b = bank();
        let owner = instance();
        let mut text: Value = serde_json::from_str(&td(producer.address, None)).unwrap();
        text["actions"]["run"]["forms"]
            .as_array_mut()
            .unwrap()
            .truncate(1);
        let runtime = client(
            &text.to_string(),
            b.clone(),
            Arc::new(Policy::default()),
            &owner,
            false,
            1,
        );
        let h = runtime
            .calls
            .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
            .ok()
            .unwrap();
        producer.drive(&h, ConsumerActionState::Pending).await;
        assert!(matches!(
            h.query(now()),
            Err(CoreError::UnsupportedOperation(_))
        ));
        assert!(matches!(
            h.request_cancel(now()),
            Err(CoreError::UnsupportedOperation(_))
        ));
        h.cancel_local();
        producer.drive(&h, ConsumerActionState::Closed).await;
        assert_eq!(producer.counts.cancelled.get(), 0);
        drop(h.take_settlement(now()).unwrap());
        drop(h);
        drop(runtime);
        drop(owner);
        clean(&b);
        producer.finish();
    });
}
#[test]
fn malformed_native_acceptance_and_framing_never_grant_completion_or_replay() {
    use std::io::{Read, Write};
    let bodies = [
        "{\"id\":\"0123456789abcdef-1\",\"status\":\"accepted\",\"output\":24}",
        "{\"id\":\"http://example.test/other\",\"status\":\"accepted\"}",
        "{\"id\":\"0123456789abcdef-1\",\"status\":\"accepted\",\"status\":\"accepted\"}",
        "{\"status\":\"completed\",\"output\":24}",
        "{\"id\":\"0123456789abcdef-1\",\"status\":\"accepted\"}",
    ];
    for (i, body) in bodies.iter().enumerate() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let mut response = format!("HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            if i == 3 { "200 OK" } else { "202 Accepted" }, body.len()).into_bytes();
        if i == 4 {
            response.extend_from_slice(b"unexpected-trailing-bytes");
        }
        let peer = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut bytes = [0; 8192];
            let _ = socket.read(&mut bytes).unwrap();
            for fragment in response.chunks(17) {
                socket.write_all(fragment).unwrap();
            }
            drop(socket);
            listener.set_nonblocking(true).unwrap();
            assert!(listener.accept().is_err());
        });
        io().block_on(async {
            let b = bank();
            let owner = instance();
            let runtime = client(
                &td(address, None),
                b.clone(),
                Arc::new(Policy::default()),
                &owner,
                false,
                1,
            );
            let h = runtime
                .calls
                .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
                .ok()
                .unwrap();
            for _ in 0..1000 {
                h.progress(&mut cx(), now()).unwrap();
                if h.state().unwrap() == ConsumerActionState::Closed {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            let s = h.take_settlement(now()).unwrap();
            assert!(s.result().is_err());
            assert_eq!(s.effect(), ConsumerEffect::Unknown);
            assert!(h.query(now()).is_err());
            drop(s);
            drop(h);
            drop(runtime);
            drop(owner);
            clean(&b);
        });
        peer.join().unwrap();
    }
}

#[test]
fn wire_location_cannot_replace_the_selected_query_form() {
    use std::io::{Read, Write};
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let peer = std::thread::spawn(move || {
        for (expected, code, body) in [
            (
                "POST /run HTTP/1.1",
                202,
                "{\"id\":\"0123456789abcdef-7\",\"status\":\"accepted\"}",
            ),
            (
                "GET /status?id=0123456789abcdef-7 HTTP/1.1",
                200,
                "{\"status\":\"completed\",\"output\":24}",
            ),
        ] {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut request = Vec::new();
            loop {
                let mut buf = [0; 1024];
                let n = socket.read(&mut buf).unwrap();
                assert_ne!(n, 0);
                request.extend_from_slice(&buf[..n]);
                let mut headers = [httparse::EMPTY_HEADER; 16];
                let mut parsed = httparse::Request::new(&mut headers);
                if let httparse::Status::Complete(end) = parsed.parse(&request).unwrap() {
                    let length = parsed
                        .headers
                        .iter()
                        .find(|h| h.name.eq_ignore_ascii_case("content-length"))
                        .map_or(0, |h| {
                            std::str::from_utf8(h.value)
                                .unwrap()
                                .parse::<usize>()
                                .unwrap()
                        });
                    if request.len() >= end + length {
                        break;
                    }
                }
            }
            assert!(request.starts_with(expected.as_bytes()));
            let location = if code == 202 {
                "Location: http://127.0.0.1:9/unselected\r\n"
            } else {
                ""
            };
            write!(socket, "HTTP/1.1 {code} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{location}Connection: close\r\n\r\n{body}", body.len()).unwrap();
        }
    });
    io().block_on(async {
        let b = bank();
        let owner = instance();
        let runtime = client(
            &td(address, None),
            b.clone(),
            Arc::new(Policy::default()),
            &owner,
            false,
            1,
        );
        let h = runtime
            .calls
            .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
            .ok()
            .unwrap();
        for expected in [ConsumerActionState::Pending, ConsumerActionState::Completed] {
            for _ in 0..1000 {
                h.progress(&mut cx(), now()).unwrap();
                if h.state().unwrap() == expected {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            assert_eq!(h.state().unwrap(), expected);
            if expected == ConsumerActionState::Pending {
                h.query(now()).unwrap();
            }
        }
        assert!(h.take_settlement(now()).unwrap().result().is_ok());
        drop(h);
        drop(runtime);
        drop(owner);
        clean(&b);
    });
    peer.join().unwrap();
}

#[test]
fn unread_completion_remains_revocable_until_settlement_handoff() {
    io().block_on(async {
        for progress_before_handoff in [false, true] {
            for cause in 0..9 {
                let mut producer = Producer::new();
                let b = bank();
                let owner = instance();
                let p = Arc::new(Policy::default());
                let mut runtime = Some(client(
                    &td(producer.address, None),
                    b.clone(),
                    p.clone(),
                    &owner,
                    true,
                    1,
                ));
                let h = runtime
                    .as_ref()
                    .unwrap()
                    .calls
                    .invoke_action(
                        &runtime.as_ref().unwrap().association,
                        payload(b"12"),
                        Deadline::at(MonotonicInstant::new(ClockId::new(1), 1)),
                        now(),
                    )
                    .ok()
                    .unwrap();
                producer.drive(&h, ConsumerActionState::Pending).await;
                producer.counts.complete.set(true);
                h.query(now()).unwrap();
                producer.drive(&h, ConsumerActionState::Completed).await;
                match cause {
                    0 => owner.revoke(),
                    1 => p.denied.store(true, Ordering::Relaxed),
                    2 => p.unavailable.set_available(false),
                    3 => runtime.as_ref().unwrap().calls.begin_close(),
                    4 => h.cancel_local(),
                    6 => drop(runtime.take()),
                    8 => p.lose_data_on_query_access.store(true, Ordering::Relaxed),
                    _ => {}
                }
                let time = match cause {
                    5 => MonotonicInstant::new(ClockId::new(1), 1),
                    7 => MonotonicInstant::new(ClockId::new(2), 0),
                    _ => now(),
                };
                if progress_before_handoff {
                    h.progress(&mut cx(), time).unwrap();
                }
                let s = h.take_settlement(time).unwrap();
                assert!(
                    s.result().is_err(),
                    "unread completion escaped cause {cause}"
                );
                match (cause, s.first_cause()) {
                    (0 | 3 | 6, Some(CoreError::StaleHandle(_)))
                    | (1, Some(CoreError::Security { .. }))
                    | (2 | 7 | 8, Some(CoreError::Validation(_)))
                    | (4, Some(CoreError::Cancelled(_)))
                    | (5, Some(CoreError::TimedOut(_))) => {}
                    _ => panic!("wrong first cause {cause}: {:?}", s.first_cause()),
                }
                assert_eq!(s.state(), ConsumerActionState::Closed);
                assert_eq!(
                    s.native_result()
                        .unwrap()
                        .as_ref()
                        .unwrap()
                        .data()
                        .unwrap()
                        .body,
                    b"24"
                );
                assert_eq!(s.effect(), ConsumerEffect::Unknown);
                assert_eq!(producer.counts.invoked.get(), 1);
                drop(s);
                drop(h);
                drop(runtime);
                drop(owner);
                clean(&b);
                producer.finish();
            }
        }
    });
}

#[test]
fn unread_success_handoffs_under_shared_quota_pressure_with_fresh_permission() {
    io().block_on(async {
        for deny_handoff in [false, true] {
            let mut producer = Producer::new();
            let b = bank();
            let owner = instance();
            let p = Arc::new(Policy::default());
            let d = definition(&td(producer.address, None), b.clone(), p.clone(), true).unwrap();
            let runtime = bind(d, &owner, b.clone(), 1);
            let h = runtime
                .calls
                .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
                .ok()
                .unwrap();
            producer.drive(&h, ConsumerActionState::Pending).await;
            producer.counts.complete.set(true);
            h.query(now()).unwrap();
            producer.drive(&h, ConsumerActionState::Completed).await;
            let access_calls = p.log.lock().unwrap().len();
            assert_eq!(p.validations.load(Ordering::Relaxed), 2);
            let pressure = [
                ResourceKind::BindingResponseBufferBytesGlobalMax,
                ResourceKind::BindingPollTemporaryBytesGlobalMax,
                ResourceKind::CleanupItemsMax,
                ResourceKind::EngineLiveBytesGlobalMax,
            ]
            .map(|kind| {
                let account = b.account(kind);
                b.reserve(kind, account.limit() - account.used()).unwrap()
            });
            p.denied.store(deny_handoff, Ordering::Relaxed);
            let s = h.take_settlement(now()).unwrap();
            drop(pressure);
            assert_eq!(p.log.lock().unwrap().len(), access_calls + 1);
            assert_eq!(p.validations.load(Ordering::Relaxed), 2);
            assert_eq!(s.result().is_err(), deny_handoff);
            if deny_handoff {
                assert!(matches!(s.first_cause(), Some(CoreError::Security { .. })));
            }
            assert!(s.native_result().unwrap().is_ok());
            assert!(h.take_settlement(now()).is_err());
            owner.revoke();
            drop(h);
            drop(runtime);
            drop(owner);
            assert_eq!(
                s.result().is_err(),
                deny_handoff,
                "the successful handoff is the acceptance boundary"
            );
            assert!(b.account(ResourceKind::EngineLiveBytesGlobalMax).used() > 0);
            drop(s);
            clean(&b);
            producer.finish();
        }
    });
}

async fn finite_read_peer(requests: usize) -> (std::net::SocketAddr, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let peer = tokio::spawn(async move {
        for _ in 0..requests {
            let (socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                socket.readable().await.unwrap();
                let mut chunk = [0; 512];
                match socket.try_read(&mut chunk) {
                    Ok(0) => panic!("incomplete request"),
                    Ok(n) => request.extend_from_slice(&chunk[..n]),
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                    Err(e) => panic!("{e}"),
                }
            }
            assert!(request.starts_with(b"GET /level HTTP/1.1"));
            let mut response = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                Content-Length: 1\r\nConnection: close\r\n\r\n7"
                .as_slice();
            while !response.is_empty() {
                socket.writable().await.unwrap();
                match socket.try_write(response) {
                    Ok(0) => panic!("incomplete response"),
                    Ok(n) => response = &response[n..],
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                    Err(e) => panic!("{e}"),
                }
            }
        }
    });
    (address, peer)
}

fn read_thing(address: std::net::SocketAddr) -> Thing {
    serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "Finite HTTP Read",
        "security": "n",
        "securityDefinitions": {"n": {"scheme": "nosec"}},
        "properties": {
            "level": {
                "type": "integer", "readOnly": true,
                "forms": [{"href": format!("http://{address}/level")}]
            }
        }
    }))
    .unwrap()
}

#[test]
fn finite_and_continuing_results_share_outstanding_quota_until_disposal() {
    use clinkz_wot_servient_finite::consumer::ConsumerCalls;
    use std::future::poll_fn;

    io().block_on(async {
        let (address, peer) = finite_read_peer(2).await;
        let mut producer = Producer::new();
        let kind = ResourceKind::PendingHandlerCallsGlobalMax;
        let mut quotas = limits();
        assert!(quotas.set(kind, Some(1)));
        let bank = Arc::new(HostResourceAccounts::new(&quotas));
        let (owner, finite) = finite_fixture::prepare_consumer(
            &read_thing(address),
            &bank,
            finite_fixture::http_registration(),
            ConsumerSelector::default(),
        )
        .unwrap();
        let calls = ConsumerCalls::try_new(bank.clone(), 1).unwrap();
        let action = client(
            &td(producer.address, None),
            bank.clone(),
            Arc::default(),
            &owner,
            false,
            1,
        );
        let read = || finite.read_property(&calls, "level", Deadline::NONE, now());
        let mut first = read().unwrap();
        let result =
            tokio::time::timeout(Duration::from_secs(2), poll_fn(|cx| first.poll(cx, now())))
                .await
                .unwrap()
                .unwrap();
        assert_eq!(result.result().unwrap().data().unwrap().body, b"7");
        drop(first);

        let input = payload(b"12").unwrap();
        let refused = action
            .calls
            .invoke_action(
                &action.association,
                Some(input.clone()),
                Deadline::NONE,
                now(),
            )
            .err()
            .unwrap();
        assert!(Arc::ptr_eq(
            &refused.into_input().unwrap().body,
            &input.body
        ));
        assert_eq!(bank.account(kind).used(), 1);
        drop(result);

        let invocation = action
            .calls
            .invoke_action(&action.association, Some(input), Deadline::NONE, now())
            .ok()
            .unwrap();
        producer
            .drive(&invocation, ConsumerActionState::Pending)
            .await;
        producer.counts.complete.set(true);
        invocation.query(now()).unwrap();
        producer
            .drive(&invocation, ConsumerActionState::Completed)
            .await;
        let result = invocation.take_settlement(now()).unwrap();
        assert_eq!(result.result().unwrap().data().unwrap().body, b"24");
        drop(invocation);
        assert!(
            matches!(read(), Err(CoreError::LimitExceeded { resource, .. }) if resource == kind)
        );
        assert_eq!(bank.account(kind).used(), 1);
        drop(result);

        let mut next = read().unwrap();
        let result =
            tokio::time::timeout(Duration::from_secs(2), poll_fn(|cx| next.poll(cx, now())))
                .await
                .unwrap()
                .unwrap();
        assert_eq!(result.result().unwrap().data().unwrap().body, b"7");
        peer.await.unwrap();
        drop((result, next, action, calls, finite, owner));
        clean(&bank);
        producer.finish();
    });
}

#[test]
fn read_and_action_authorization_callbacks_refuse_each_others_drive() {
    use clinkz_wot_servient_finite::consumer::ConsumerCalls;
    use std::future::poll_fn;

    io().block_on(async {
        let (address, peer) = finite_read_peer(1).await;
        let mut producer = Producer::new();
        let bank = bank();
        let read_policy = Arc::new(Policy::default());
        let action_policy = Arc::new(Policy::default());
        let mut registration = finite_fixture::http_registration();
        registration.1.services.access =
            Arc::new(Access(read_policy.clone(), registration.1.services.access));
        let (owner, finite) = finite_fixture::prepare_consumer(
            &read_thing(address),
            &bank,
            registration,
            ConsumerSelector::default(),
        )
        .unwrap();
        let calls = ConsumerCalls::try_new(bank.clone(), 1).unwrap();
        let action = client(
            &td(producer.address, None),
            bank.clone(),
            action_policy.clone(),
            &owner,
            false,
            1,
        );
        let read = Rc::new(
            finite
                .read_property(&calls, "level", Deadline::NONE, now())
                .unwrap(),
        );
        let invocation = Rc::new(
            action
                .calls
                .invoke_action(&action.association, payload(b"12"), Deadline::NONE, now())
                .ok()
                .unwrap(),
        );

        let read_probes = read_policy.log.lock().unwrap().len();
        let nested_read = read.clone();
        on_callback(CallbackEdge::Access, move || {
            assert!(matches!(
                nested_read.progress(&mut cx(), now()),
                Poll::Ready(Err(CoreError::Lifecycle(_)))
            ));
        });
        invocation.progress(&mut cx(), now()).unwrap();
        CALLBACK.with(|hook| assert!(hook.borrow().is_none()));
        assert_eq!(read_policy.log.lock().unwrap().len(), read_probes);

        let action_probes = action_policy.log.lock().unwrap().len();
        let nested_action = invocation.clone();
        on_callback(CallbackEdge::Access, move || {
            assert!(matches!(
                nested_action.progress(&mut cx(), now()),
                Err(CoreError::Lifecycle(_))
            ));
        });
        let _ = read.progress(&mut cx(), now());
        CALLBACK.with(|hook| assert!(hook.borrow().is_none()));
        assert_eq!(action_policy.log.lock().unwrap().len(), action_probes);

        let mut read = Rc::try_unwrap(read).ok().unwrap();
        let read_result =
            tokio::time::timeout(Duration::from_secs(2), poll_fn(|cx| read.poll(cx, now())))
                .await
                .unwrap()
                .unwrap();
        assert_eq!(read_result.result().unwrap().data().unwrap().body, b"7");
        peer.await.unwrap();
        producer
            .drive(&invocation, ConsumerActionState::Pending)
            .await;
        producer.counts.complete.set(true);
        invocation.query(now()).unwrap();
        producer
            .drive(&invocation, ConsumerActionState::Completed)
            .await;
        let action_result = invocation.take_settlement(now()).unwrap();
        assert_eq!(action_result.result().unwrap().data().unwrap().body, b"24");
        assert_eq!(producer.counts.invoked.get(), 1);
        drop((
            read_result,
            action_result,
            read,
            invocation,
            action,
            calls,
            finite,
            owner,
        ));
        clean(&bank);
        producer.finish();
    });
}

#[test]
fn held_query_result_uses_the_last_response_quota_while_cancel_remains_available() {
    io().block_on(async {
        let mut producer = Producer::new();
        let config = action_config();
        let query = HttpActionProgram::try_new(
            config,
            &format!("http://{}/status{{?id}}", producer.address),
            Operation::QueryAction,
        )
        .unwrap();
        let response_bytes = query.bounds().response_bytes;
        let mut limits = limits();
        let response_quota = ResourceKind::BindingResponseBufferBytesGlobalMax;
        assert!(limits.set(response_quota, Some(response_bytes)));
        let bank = Arc::new(HostResourceAccounts::new(&limits));
        let owner = instance();
        let policy = Arc::new(Policy::default());
        let runtime = client(
            &td(producer.address, None),
            bank.clone(),
            policy.clone(),
            &owner,
            false,
            1,
        );
        let invoke = || {
            runtime
                .calls
                .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
                .ok()
                .unwrap()
        };
        let first = invoke();
        producer.drive(&first, ConsumerActionState::Pending).await;
        producer.counts.complete.set(true);
        producer.step();
        first.query(now()).unwrap();
        producer.drive(&first, ConsumerActionState::Completed).await;
        let held = first.take_settlement(now()).unwrap();
        drop(first);
        assert_eq!(bank.account(response_quota).used(), response_bytes);
        assert_eq!(
            bank.account(ResourceKind::BindingPollTemporaryBytesGlobalMax)
                .used(),
            0
        );

        producer.counts.complete.set(false);
        let next = invoke();
        producer.drive(&next, ConsumerActionState::Pending).await;
        let checks = policy.log.lock().unwrap().len();
        assert!(matches!(
            next.query(now()),
            Err(CoreError::LimitExceeded { resource, observed: Some(used), .. })
                if resource == response_quota && used == response_bytes
        ));
        assert_eq!(policy.log.lock().unwrap().len(), checks);
        assert_eq!(next.state().unwrap(), ConsumerActionState::Pending);
        next.request_cancel(now()).unwrap();
        producer.drive(&next, ConsumerActionState::Pending).await;
        assert_eq!(
            next.remote_cancellation().unwrap(),
            ConsumerActionCancellation::Requested
        );
        assert_eq!(held.result().unwrap().data().unwrap().body, b"24");
        drop(held);
        assert_eq!(bank.account(response_quota).used(), 0);

        producer.counts.complete.set(true);
        for _ in 0..2 {
            producer.step();
        }
        next.query(now()).unwrap();
        producer.drive(&next, ConsumerActionState::Completed).await;
        assert_eq!(
            next.take_settlement(now())
                .unwrap()
                .result()
                .unwrap()
                .data()
                .unwrap()
                .body,
            b"24"
        );
        drop((next, runtime, owner));
        clean(&bank);
        producer.finish();
    });
}

#[test]
fn returning_http_cancel_rechecks_permission_after_retirement() {
    io().block_on(async {
        let mut producer = Producer::new();
        let bank = bank();
        let owner = instance();
        let mut prepared = definition(
            &td(producer.address, None),
            bank.clone(),
            Arc::new(Policy::default()),
            false,
        )
        .unwrap();
        let cancel_policy = Arc::new(Policy::default());
        let http = action_config().consumer_services();
        prepared.1.cancel.as_mut().unwrap().access = ConsumerServiceOwner::retain_access(
            Arc::new(Access(cancel_policy.clone(), http.access)),
            &bank,
        )
        .ok()
        .unwrap();
        let runtime = bind(prepared, &owner, bank.clone(), 1);
        let invocation = runtime
            .calls
            .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
            .ok()
            .unwrap();
        producer
            .drive(&invocation, ConsumerActionState::Pending)
            .await;
        invocation.request_cancel(now()).unwrap();
        let end = Instant::now() + Duration::from_secs(2);
        loop {
            producer.step();
            if invocation.progress(&mut cx(), now()).unwrap() == ActionTurn::Advanced {
                break;
            }
            assert!(Instant::now() < end);
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        assert_eq!(producer.counts.cancelled.get(), 1);
        assert_eq!(invocation.state().unwrap(), ConsumerActionState::Cancelling);
        let checks = cancel_policy.log.lock().unwrap().len();
        cancel_policy.denied.store(true, Ordering::Relaxed);

        assert_eq!(
            invocation.progress(&mut cx(), now()).unwrap(),
            ActionTurn::Advanced
        );
        assert_eq!(cancel_policy.log.lock().unwrap().len(), checks);
        assert_eq!(
            invocation.progress(&mut cx(), now()).unwrap(),
            ActionTurn::Settled
        );
        assert_eq!(invocation.state().unwrap(), ConsumerActionState::Closed);
        {
            let log = cancel_policy.log.lock().unwrap();
            assert_eq!(log.len(), checks + 1);
            let (_, operation, target) = log.last().unwrap();
            assert_eq!(*operation, Operation::CancelAction);
            assert!(target.contains("/stop?id="));
        }
        cancel_policy.denied.store(false, Ordering::Relaxed);
        assert!(matches!(
            invocation.query(now()),
            Err(CoreError::Security {
                reason: SecurityFailureReason::AuthorizationDenied,
                ..
            })
        ));
        let settlement = invocation.take_settlement(now()).unwrap();
        assert_eq!(
            settlement.remote_cancellation(),
            ConsumerActionCancellation::Requested
        );
        assert_eq!(settlement.effect(), ConsumerEffect::Unknown);
        drop((settlement, invocation, runtime, owner));
        clean(&bank);
        producer.finish();
    });
}

#[test]
fn held_empty_http_query_settlement_releases_the_last_response_buffer() {
    io().block_on(async {
        let address = addr();
        let mut text: Value = serde_json::from_str(&td(address, None)).unwrap();
        text["actions"]["run"]
            .as_object_mut()
            .unwrap()
            .remove("output");
        let text: Arc<str> = Arc::from(text.to_string());
        let counts = Rc::new(Counters::default());
        counts.empty_output.set(true);
        counts.complete.set(true);
        let mut producer = Producer::from_text(address, text.clone(), counts);
        let definition_bank = bank();
        let prepared = definition(
            &text,
            definition_bank.clone(),
            Arc::new(Policy::default()),
            false,
        )
        .unwrap();
        let response_bytes = prepared
            .0
            .input()
            .query
            .as_ref()
            .unwrap()
            .program
            .native_definition()
            .downcast_ref::<HttpActionProgram>()
            .unwrap()
            .bounds()
            .response_bytes;
        let response_quota = ResourceKind::BindingResponseBufferBytesGlobalMax;
        let mut limits = limits();
        assert!(limits.set(response_quota, Some(response_bytes)));
        let execution_bank = Arc::new(HostResourceAccounts::new(&limits));
        let owner = instance();
        let runtime = bind(prepared, &owner, execution_bank.clone(), 1);

        let mut held = Vec::new();
        for _ in 0..2 {
            let invocation = runtime
                .calls
                .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
                .ok()
                .unwrap();
            producer
                .drive(&invocation, ConsumerActionState::Pending)
                .await;
            invocation.query(now()).unwrap();
            assert_eq!(
                execution_bank.account(response_quota).used(),
                response_bytes
            );
            producer
                .drive(&invocation, ConsumerActionState::Completed)
                .await;
            assert_eq!(execution_bank.account(response_quota).used(), 0);
            held.push(invocation.take_settlement(now()).unwrap());
        }
        assert!(
            held.iter()
                .all(|settlement| settlement.result().unwrap().data().is_none())
        );
        assert_eq!(producer.counts.invoked.get(), 2);
        assert_eq!(
            execution_bank
                .account(ResourceKind::PendingHandlerCallsGlobalMax)
                .used(),
            2
        );
        drop((held, runtime, owner));
        clean(&execution_bank);
        clean(&definition_bank);
        producer.finish();
    });
}

#[derive(Default)]
struct RetirementProbe {
    blocked: AtomicBool,
    late_replies: AtomicUsize,
}
struct RetirementExecutor {
    original: Rc<dyn ConsumerActionExecutor>,
    probe: Arc<RetirementProbe>,
}
impl ConsumerActionExecutor for RetirementExecutor {
    fn identity(&self) -> BindingRegistrationIdentity {
        self.original.identity()
    }
    fn qualification_revision(&self) -> u64 {
        self.original.qualification_revision()
    }
    fn qualify_action(
        &self,
        operation: &ConsumerActionOperation,
        requirements: ConsumerActionRequirements<'_>,
        services: ConsumerActionServiceView<'_>,
    ) -> CoreResult<ConsumerActionBounds> {
        let mut bounds = self
            .original
            .qualify_action(operation, requirements, services)?;
        bounds.exchange_bytes += std::mem::size_of::<RetirementExchange>() as u64;
        Ok(bounds)
    }
    fn qualify_continuation(
        &self,
        control: &ConsumerActionOperation,
        origin: &dyn Any,
    ) -> CoreResult<()> {
        self.original.qualify_continuation(control, origin)
    }
    fn destination(
        &self,
        program: &dyn ConsumerActionProgram,
        continuation: Option<&dyn Any>,
    ) -> CoreResult<Box<str>> {
        self.original.destination(program, continuation)
    }
    fn start(
        &self,
        program: &dyn ConsumerActionProgram,
        request: ConsumerActionRequest<'_>,
    ) -> CoreResult<Box<dyn ConsumerActionExchange>> {
        Ok(Box::new(RetirementExchange {
            original: self.original.start(program, request)?,
            reply: None,
            polled: false,
            probe: self.probe.clone(),
        }))
    }
}
struct RetirementExchange {
    original: Box<dyn ConsumerActionExchange>,
    reply: Option<ConsumerActionReply>,
    polled: bool,
    probe: Arc<RetirementProbe>,
}
impl ConsumerActionExchange for RetirementExchange {
    fn poll(&mut self, cx: &mut Context<'_>) -> Poll<CoreResult<ConsumerActionReply>> {
        assert!(
            !self.polled,
            "normal poll must not replay a failed exchange"
        );
        self.polled = true;
        if let Poll::Ready(result) = self.original.poll(cx) {
            self.reply = Some(result.unwrap());
        }
        Poll::Ready(Err(query_poll_error()))
    }
    fn poll_close(
        &mut self,
        cx: &mut Context<'_>,
    ) -> Poll<CoreResult<Option<ConsumerActionReply>>> {
        if self.probe.blocked.load(Ordering::Relaxed) {
            return Poll::Pending;
        }
        if self.reply.is_none() {
            match self.original.poll(cx) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(result) => self.reply = Some(result?),
            }
        }
        match self.original.poll_close(cx) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(result) => {
                assert!(result?.is_none());
                self.probe.late_replies.fetch_add(1, Ordering::Relaxed);
                Poll::Ready(Ok(self.reply.take()))
            }
        }
    }
    fn abort_local(self: Box<Self>) {
        self.original.abort_local();
    }
}
fn query_poll_error() -> CoreError {
    CoreError::Binding(
        ErrorContext::new(ErrorPhase::Binding, RetryClass::Never)
            .with_redacted_cause(660, "query poll failed before retirement response"),
    )
}
#[test]
fn poll_error_preserves_raw_http_output_arriving_during_retirement() {
    io().block_on(async {
        for (structured, invalid_output) in
            [(false, false), (false, true), (true, false), (true, true)]
        {
            let mut producer = if structured {
                Producer::structured()
            } else {
                Producer::new()
            };
            let b = bank();
            let owner = instance();
            let p = Arc::new(Policy::default());
            let probe = Arc::new(RetirementProbe::default());
            let text = if structured {
                let mut value: Value =
                    serde_json::from_str(&structured_td(producer.address)).unwrap();
                if invalid_output {
                    // The Producer legitimately completes with 24. The original
                    // Consumer's stricter nested bound must reject even a late
                    // result, using the actual shared evaluator and codec.
                    value["actions"]["run"]["output"]["properties"]["result"]["properties"]["level"]
                        ["maximum"] = json!(23);
                }
                Arc::from(value.to_string())
            } else {
                td(producer.address, None)
            };
            let mut prepared = definition(&text, b.clone(), p.clone(), false).unwrap();
            let selected = prepared.1.query.as_mut().unwrap();
            selected.executor = Rc::new(RetirementExecutor {
                original: selected.executor.clone(),
                probe: probe.clone(),
            });
            let runtime = bind(prepared, &owner, b.clone(), 1);
            let h = runtime
                .calls
                .invoke_action(
                    &runtime.association,
                    payload(if structured { STRUCTURED_INPUT } else { b"12" }),
                    Deadline::NONE,
                    now(),
                )
                .ok()
                .unwrap();
            producer.drive(&h, ConsumerActionState::Pending).await;
            producer.counts.complete.set(true);
            p.reject_output
                .store(invalid_output && !structured, Ordering::Relaxed);
            probe.blocked.store(true, Ordering::Relaxed);
            h.query(now()).unwrap();
            h.progress(&mut cx(), now()).unwrap();
            assert!(h.take_settlement(now()).is_err());
            assert!(b.account(ResourceKind::CleanupBytesMax).used() > 0);
            assert_eq!(h.first_cause().unwrap(), Some(query_poll_error()));
            if structured {
                owner.revoke();
            }
            h.cancel_local();
            h.progress(&mut cx(), now()).unwrap();
            assert_eq!(probe.late_replies.load(Ordering::Relaxed), 0);
            probe.blocked.store(false, Ordering::Relaxed);
            producer.drive(&h, ConsumerActionState::Closed).await;
            let s = h.take_settlement(now()).unwrap();
            assert_eq!(s.first_cause(), Some(&query_poll_error()));
            assert_eq!(s.native_error(), Some(&query_poll_error()));
            assert_eq!(p.validations.load(Ordering::Relaxed), 1);
            assert_eq!(
                s.native_result()
                    .unwrap()
                    .as_ref()
                    .unwrap()
                    .data()
                    .unwrap()
                    .body,
                if structured { STRUCTURED_OUTPUT } else { b"24" }
            );
            assert!(s.native_result().unwrap().is_ok(), "late output was lost");
            assert!(s.validation_error().is_none());
            assert!(s.result().is_err());
            assert_eq!(probe.late_replies.load(Ordering::Relaxed), 1);
            assert_eq!(producer.counts.invoked.get(), 1);
            drop(s);
            drop(h);
            drop(runtime);
            drop(owner);
            clean(&b);
            producer.finish();
        }
    });
}

// Hooks are local to this test thread; services remain the actual captured HTTP
// services, and all exchanges below perform real Consumer-to-Producer TCP I/O.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CallbackEdge {
    Access,
    Validate,
    Poll,
    Close,
}
type Callback = (CallbackEdge, Box<dyn FnOnce()>);
thread_local! { static CALLBACK: RefCell<Option<Callback>> = const { RefCell::new(None) }; }
fn on_callback(edge: CallbackEdge, f: impl FnOnce() + 'static) {
    CALLBACK.with(|h| assert!(h.borrow_mut().replace((edge, Box::new(f))).is_none()));
}
fn callback(edge: CallbackEdge) {
    let f = CALLBACK.with(|h| {
        let mut h = h.borrow_mut();
        if h.as_ref().is_some_and(|(e, _)| *e == edge) {
            h.take()
        } else {
            None
        }
    });
    if let Some((_, f)) = f {
        f();
    }
}
struct CallbackExecutor(Rc<dyn ConsumerActionExecutor>);
impl ConsumerActionExecutor for CallbackExecutor {
    fn identity(&self) -> BindingRegistrationIdentity {
        self.0.identity()
    }
    fn qualification_revision(&self) -> u64 {
        self.0.qualification_revision()
    }
    fn qualify_action(
        &self,
        operation: &ConsumerActionOperation,
        requirements: ConsumerActionRequirements<'_>,
        services: ConsumerActionServiceView<'_>,
    ) -> CoreResult<ConsumerActionBounds> {
        let mut bounds = self.0.qualify_action(operation, requirements, services)?;
        bounds.exchange_bytes += std::mem::size_of::<CallbackExchange>() as u64;
        Ok(bounds)
    }
    fn qualify_continuation(
        &self,
        control: &ConsumerActionOperation,
        origin: &dyn Any,
    ) -> CoreResult<()> {
        self.0.qualify_continuation(control, origin)
    }
    fn destination(
        &self,
        program: &dyn ConsumerActionProgram,
        continuation: Option<&dyn Any>,
    ) -> CoreResult<Box<str>> {
        self.0.destination(program, continuation)
    }
    fn start(
        &self,
        program: &dyn ConsumerActionProgram,
        request: ConsumerActionRequest<'_>,
    ) -> CoreResult<Box<dyn ConsumerActionExchange>> {
        Ok(Box::new(CallbackExchange(self.0.start(program, request)?)))
    }
}
struct CallbackExchange(Box<dyn ConsumerActionExchange>);
impl ConsumerActionExchange for CallbackExchange {
    fn poll(&mut self, cx: &mut Context<'_>) -> Poll<CoreResult<ConsumerActionReply>> {
        let result = self.0.poll(cx);
        if result.is_ready() {
            callback(CallbackEdge::Poll);
        }
        result
    }
    fn poll_close(
        &mut self,
        cx: &mut Context<'_>,
    ) -> Poll<CoreResult<Option<ConsumerActionReply>>> {
        let result = self.0.poll_close(cx);
        if result.is_ready() {
            callback(CallbackEdge::Close);
        }
        result
    }
    fn abort_local(self: Box<Self>) {
        self.0.abort_local();
    }
}

#[test]
fn actual_http_action_callbacks_reenter_original_owner_and_retain_fenced_completion() {
    io().block_on(async {
        for edge in [
            CallbackEdge::Validate,
            CallbackEdge::Poll,
            CallbackEdge::Close,
            CallbackEdge::Access,
        ] {
            let mut producer = Producer::new();
            let b = bank();
            let owner = instance();
            let p = Arc::new(Policy::default());
            let mut prepared =
                definition(&td(producer.address, None), b.clone(), p.clone(), false).unwrap();
            let selected = prepared.1.query.as_mut().unwrap();
            selected.executor = Rc::new(CallbackExecutor(selected.executor.clone()));
            let runtime = Rc::new(bind(prepared, &owner, b.clone(), 1));
            let h = Rc::new(
                runtime
                    .calls
                    .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
                    .ok()
                    .unwrap(),
            );
            producer.drive(&h, ConsumerActionState::Pending).await;
            producer.counts.complete.set(true);
            h.query(now()).unwrap();
            if edge == CallbackEdge::Access {
                producer.drive(&h, ConsumerActionState::Completed).await;
            }
            let nested = h.clone();
            let rt = runtime.clone();
            on_callback(edge, move || {
                assert!(!rt.calls.is_idle());
                assert!(nested.identity().is_ok());
                assert!(matches!(nested.query(now()), Err(CoreError::Lifecycle(_))));
                assert!(matches!(
                    nested.take_settlement(now()),
                    Err(CoreError::Lifecycle(_))
                ));
                if edge == CallbackEdge::Access || edge == CallbackEdge::Close {
                    rt.calls.begin_close();
                } else {
                    nested.cancel_local();
                }
                assert!(matches!(
                    rt.calls.step(&mut cx(), now()),
                    Err(CoreError::Lifecycle(_))
                ));
            });
            if edge != CallbackEdge::Access {
                producer.drive(&h, ConsumerActionState::Closed).await;
            }
            let s = h.take_settlement(now()).unwrap();
            CALLBACK.with(|h| assert!(h.borrow().is_none()));
            if edge == CallbackEdge::Access || edge == CallbackEdge::Close {
                assert!(matches!(s.result(), Err(CoreError::StaleHandle(_))));
            } else {
                assert!(matches!(s.result(), Err(CoreError::Cancelled(_))));
            }
            assert!(s.accepted());
            assert_eq!(s.effect(), ConsumerEffect::Unknown);
            assert_eq!(
                s.remote_cancellation(),
                ConsumerActionCancellation::NotRequested
            );
            assert_eq!(
                s.native_result()
                    .unwrap()
                    .as_ref()
                    .unwrap()
                    .data()
                    .unwrap()
                    .body,
                b"24"
            );
            assert_eq!(
                p.validations.load(Ordering::Relaxed),
                if matches!(edge, CallbackEdge::Close | CallbackEdge::Poll) {
                    1
                } else {
                    2
                }
            );
            assert_eq!(producer.counts.invoked.get(), 1);
            drop(h);
            drop(runtime);
            drop(owner);
            assert!(b.account(ResourceKind::CleanupBytesMax).used() > 0);
            drop(s);
            clean(&b);
            producer.finish();
        }
    });
}

#[path = "support/action_composition.rs"]
mod composition;

#[test]
fn automatic_action_selects_the_compatible_query_in_both_form_orders() {
    io().block_on(async {
        let wrong = TcpListener::bind("127.0.0.1:0").unwrap();
        wrong.set_nonblocking(true).unwrap();
        let mut producer = Producer::new();
        let bank = bank();
        for wrong_first in [true, false] {
            let mut text: Value = serde_json::from_str(&td(producer.address, None)).unwrap();
            let forms = text["actions"]["run"]["forms"].as_array_mut().unwrap();
            let mut other = forms[1].clone();
            other["href"] = json!(format!(
                "http://{}/status{{?id}}",
                wrong.local_addr().unwrap()
            ));
            let (wrong_index, good_index) = if wrong_first { (1, 2) } else { (2, 1) };
            forms.insert(wrong_index, other);
            let select = |form| {
                selected_definition(
                    &text.to_string(),
                    bank.clone(),
                    Arc::new(Policy::default()),
                    1,
                    ConsumerActionSelectors {
                        query: ConsumerSelector {
                            form,
                            binding: None,
                        },
                        ..Default::default()
                    },
                )
            };
            let before = producer.counts.invoked.get();
            assert!(matches!(
                select(Some(wrong_index as u32)),
                Err(CoreError::UnsupportedOperation(_))
            ));
            let mut results = Vec::new();
            for form in [Some(good_index), None] {
                let owner = instance();
                let runtime = bind(select(form).unwrap(), &owner, bank.clone(), 1);
                producer.counts.complete.set(false);
                let h = runtime
                    .calls
                    .invoke_action(&runtime.association, payload(b"12"), Deadline::NONE, now())
                    .ok()
                    .unwrap();
                producer.drive(&h, ConsumerActionState::Pending).await;
                producer.counts.complete.set(true);
                // All four invocations can remain in the Producer's retained store.
                // Give its round-robin progression an opportunity before asking for completion.
                for _ in 0..4 {
                    producer.step();
                }
                h.query(now()).unwrap();
                producer.drive(&h, ConsumerActionState::Completed).await;
                let outcome = h.take_settlement(now()).unwrap();
                assert_eq!(
                    outcome.selected_form(Operation::QueryAction),
                    Some((definition_identity(90), good_index))
                );
                results.push(outcome.result().unwrap().data().unwrap().body.to_vec());
            }
            assert_eq!(results, [b"24", b"24"]);
            assert_eq!(producer.counts.invoked.get(), before + 2);
            assert_eq!(
                wrong.accept().unwrap_err().kind(),
                std::io::ErrorKind::WouldBlock
            );
            clean(&bank);
        }
        producer.finish();
    });
}
