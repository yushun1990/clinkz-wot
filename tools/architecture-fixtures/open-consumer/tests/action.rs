#![cfg(feature = "prepare")]
//! Downstream Action facet: independently typed invoke/control Bindings, native
//! datagrams, opaque continuation and delayed/failed physical retirement.
use clinkz_wot_core::execution::ValueValidator;
use clinkz_wot_core::{
    consumer::*,
    consumer_action::*,
    host_accounts::*,
    security::{OutboundSecurity, SecurityRequirement},
    *,
};
use clinkz_wot_foundation::*;
use clinkz_wot_planning::open_consumer::*;
use clinkz_wot_servient_finite::consumer_action::*;
use independent_open_consumer::{Probe, configuration, services};
use std::{
    any::{Any, TypeId},
    net::{SocketAddr, UdpSocket},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering},
    },
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};
#[derive(Default)]
struct NativeProbe {
    fail_compilation: Option<(u32, Operation)>,
    mapping_bytes: usize,
    mapping_live: AtomicUsize,
    mapping_peak: AtomicUsize,
    mapping_drop_charge: AtomicUsize,
    rollback_bytes: usize,
    rollback: AtomicBool,
    funded_rollback_drops: AtomicUsize,
    fail_compatibility: Option<(Operation, BindingId)>,
    close_blocked: AtomicBool,
    fail_close: AtomicBool,
    fail_with_late: AtomicBool,
    polls: AtomicUsize,
    replies: AtomicUsize,
    live: AtomicUsize,
    drops_funded: AtomicUsize,
    bank: std::sync::Mutex<Option<Arc<HostResourceAccounts>>>,
    ports: std::sync::Mutex<Vec<SocketAddr>>,
}
struct Native {
    backing: Box<[u8]>,
    binding: BindingId,
    peer: SocketAddr,
    endpoint: Box<str>,
    operation: Operation,
    media: &'static str,
    probe: Arc<NativeProbe>,
    ascii_continuation: bool,
    security: SecurityRequirement,
}
impl Drop for Native {
    fn drop(&mut self) {
        if let Some(bank) = self.probe.bank.lock().unwrap().as_ref() {
            self.probe.mapping_drop_charge.store(
                bank.account(ResourceKind::AdmissionPeakLiveBytesGlobalMax)
                    .used() as usize,
                Ordering::Relaxed,
            );
            if self.probe.rollback.load(Ordering::Relaxed) {
                let funded = bank
                    .account(ResourceKind::AdmissionTemporaryBytesGlobalMax)
                    .used()
                    >= self.probe.rollback_bytes as u64;
                let scratch = vec![0xa5_u8; self.probe.rollback_bytes];
                std::hint::black_box(&scratch);
                if funded {
                    self.probe
                        .funded_rollback_drops
                        .fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        self.probe
            .mapping_live
            .fetch_sub(self.backing.len(), Ordering::Relaxed);
    }
}
struct Invoke(Native);
struct Control(Native);
struct Token(u8);
struct DatagramExecutor {
    id: BindingRegistrationIdentity,
    probe: Arc<NativeProbe>,
    accepts_ascii: Option<bool>,
}
impl DatagramExecutor {
    fn new(binding: BindingId, probe: Arc<NativeProbe>) -> Self {
        Self {
            id: BindingRegistrationIdentity::new(
                binding,
                BindingGeneration::INITIAL,
                configuration().configuration(),
                configuration().native_compatibility(),
                binding.get(),
            ),
            probe,
            accepts_ascii: None,
        }
    }

    fn program(program: &dyn ConsumerActionProgram) -> CoreResult<&Native> {
        let definition = program.native_definition();
        definition
            .downcast_ref::<Invoke>()
            .map(|invoke| &invoke.0)
            .or_else(|| {
                definition
                    .downcast_ref::<Control>()
                    .map(|control| &control.0)
            })
            .ok_or_else(invalid)
    }

    fn start_datagram(
        &self,
        native: &Native,
        request: ConsumerActionRequest<'_>,
    ) -> CoreResult<Box<dyn ConsumerActionExchange>> {
        let ConsumerActionRequest {
            input,
            continuation,
            security,
            ..
        } = request;
        let mut bytes = match native.operation {
            Operation::InvokeAction if continuation.is_none() => {
                assert_eq!(input.unwrap().body.as_ref(), b"12");
                b"INVOKE 12".to_vec()
            }
            Operation::QueryAction | Operation::CancelAction if input.is_none() => {
                let token = continuation.ok_or_else(invalid)?;
                if self.accepts_ascii.unwrap_or(native.ascii_continuation) {
                    assert_eq!(token.downcast_ref::<[u8; 1]>().ok_or_else(invalid)?, b"7");
                } else {
                    assert_eq!(token.downcast_ref::<Token>().ok_or_else(invalid)?.0, 7);
                }
                if native.operation == Operation::QueryAction {
                    b"QUERY 7".to_vec()
                } else {
                    b"CANCEL 7".to_vec()
                }
            }
            _ => return Err(invalid()),
        };
        if is_datagram_key(&native.security) {
            let grant = security
                .as_ref()
                .and_then(|value| value.downcast_ref::<DatagramGrant>())
                .ok_or_else(invalid)?;
            if grant.audience != native.endpoint || grant.operation != native.operation {
                return Err(invalid());
            }
            bytes.extend_from_slice(&[b' ', grant.key]);
        } else if security.is_some() {
            return Err(invalid());
        }
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        self.probe
            .ports
            .lock()
            .unwrap()
            .push(socket.local_addr().unwrap());
        socket.connect(native.peer).unwrap();
        socket.set_nonblocking(true).unwrap();
        self.probe.live.fetch_add(1, Ordering::Relaxed);
        Ok(Box::new(Exchange {
            socket: Some(socket),
            bytes,
            sent: false,
            answered: false,
            media: native.media,
            late: None,
            output: Vec::with_capacity(128),
            accepted: (native.operation == Operation::InvokeAction).then(|| {
                if native.ascii_continuation {
                    Box::new(*b"7") as Box<dyn Any>
                } else {
                    Box::new(Token(7))
                }
            }),
            probe: self.probe.clone(),
        }))
    }
}
impl ConsumerActionExecutor for DatagramExecutor {
    fn identity(&self) -> BindingRegistrationIdentity {
        self.id
    }
    fn qualification_revision(&self) -> u64 {
        0
    }
    fn qualify_action(
        &self,
        operation: &ConsumerActionOperation,
        requirements: ConsumerActionRequirements<'_>,
        services: ConsumerActionServiceView<'_>,
    ) -> CoreResult<ConsumerActionBounds> {
        let program = Self::program(operation.program.as_ref())?;
        if program.operation != operation.operation
            || program.endpoint != operation.endpoint
            || requirements.security != &program.security
            || requirements
                .input
                .is_some_and(|(_, media)| media != program.media)
            || requirements
                .output
                .is_some_and(|(_, media)| media != program.media)
        {
            return Err(invalid());
        }
        if is_datagram_key(requirements.security)
            && !services
                .access
                .supports_native_grant(requirements.security, TypeId::of::<DatagramGrant>())
        {
            return Err(unsupported_action());
        }
        Ok(ConsumerActionBounds {
            exchange_bytes: 2048,
            temporary_bytes: 256,
            continuation_bytes: if operation.operation == Operation::InvokeAction {
                64
            } else {
                0
            },
            response_bytes: 2048,
        })
    }
    fn continuation_contract<'a>(
        &'a self,
        invoke: &'a ConsumerActionOperation,
    ) -> CoreResult<&'a dyn Any> {
        invoke
            .program
            .native_definition()
            .downcast_ref::<Invoke>()
            .map(|invoke| invoke as &dyn Any)
            .ok_or_else(invalid)
    }
    fn qualify_continuation(
        &self,
        control: &ConsumerActionOperation,
        origin: &dyn Any,
    ) -> CoreResult<()> {
        let control = Self::program(control.program.as_ref())?;
        let invoke = origin
            .downcast_ref::<Invoke>()
            .ok_or_else(unsupported_action)?;
        if invoke.0.peer != control.peer
            || invoke.0.ascii_continuation
                != self.accepts_ascii.unwrap_or(control.ascii_continuation)
        {
            return Err(unsupported_action());
        }
        Ok(())
    }
    fn destination(
        &self,
        program: &dyn ConsumerActionProgram,
        _: Option<&dyn Any>,
    ) -> CoreResult<Box<str>> {
        Ok(Self::program(program)?.endpoint.clone())
    }
    fn start(
        &self,
        program: &dyn ConsumerActionProgram,
        request: ConsumerActionRequest<'_>,
    ) -> CoreResult<Box<dyn ConsumerActionExchange>> {
        let native = Self::program(program)?;
        assert_eq!(request.destination, &*native.endpoint);
        self.start_datagram(native, request)
    }
}

macro_rules! mapping {
    ($ty:ty) => {
        impl ConsumerActionProgram for $ty {
            fn operation(&self) -> Operation {
                self.0.operation
            }
            fn native_definition(&self) -> &dyn Any {
                self
            }
            fn supports_continuation(&self, invoke: &dyn ConsumerActionProgram) -> CoreResult<()> {
                let origin = invoke
                    .native_definition()
                    .downcast_ref::<Invoke>()
                    .ok_or_else(|| CoreError::UnsupportedOperation(context()))?;
                if self.0.operation == Operation::InvokeAction
                    || origin.0.peer != self.0.peer
                    || origin.0.ascii_continuation != self.0.ascii_continuation
                {
                    return Err(CoreError::UnsupportedOperation(context()));
                }
                if self.0.probe.fail_compatibility == Some((self.0.operation, origin.0.binding)) {
                    return Err(CoreError::Binding(context()));
                }
                Ok(())
            }
        }
    };
}
mapping!(Invoke);
mapping!(Control);
struct Exchange {
    socket: Option<UdpSocket>,
    bytes: Vec<u8>,
    sent: bool,
    answered: bool,
    media: &'static str,
    late: Option<ConsumerActionReply>,
    probe: Arc<NativeProbe>,
    output: Vec<u8>,
    accepted: Option<Box<dyn Any>>,
}
impl ConsumerActionExchange for Exchange {
    fn poll(&mut self, _: &mut Context<'_>) -> Poll<CoreResult<ConsumerActionReply>> {
        self.probe.polls.fetch_add(1, Ordering::Relaxed);
        let s = self.socket.as_ref().unwrap();
        if !self.sent {
            s.send(&self.bytes).unwrap();
            self.sent = true;
        }
        let mut data = [0u8; 128];
        match s.recv(&mut data) {
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Poll::Pending,
            Err(_) => Poll::Ready(Err(invalid())),
            Ok(n) => {
                self.answered = true;
                self.probe.replies.fetch_add(1, Ordering::Relaxed);
                let reply = match &data[..n] {
                    b"ACCEPT 7" => Ok(ConsumerActionReply::Accepted(self.accepted.take().unwrap())),
                    b"WAIT" => Ok(ConsumerActionReply::Pending),
                    b"STOP REQUESTED" => Ok(ConsumerActionReply::CancelRequested),
                    bytes if bytes.starts_with(b"OUTPUT ") => {
                        self.output.extend_from_slice(&bytes[7..]);
                        Ok(ConsumerActionReply::Complete(
                            ConsumerActionOutput::buffered(
                                std::mem::take(&mut self.output),
                                self.media,
                            ),
                        ))
                    }
                    _ => Err(invalid()),
                };
                if self.probe.fail_with_late.swap(false, Ordering::Relaxed) {
                    self.late = Some(reply.unwrap());
                    Poll::Ready(Err(invalid()))
                } else {
                    Poll::Ready(reply)
                }
            }
        }
    }
    fn poll_close(&mut self, _: &mut Context<'_>) -> Poll<CoreResult<Option<ConsumerActionReply>>> {
        if self.probe.fail_close.swap(false, Ordering::Relaxed) {
            return Poll::Ready(Err(invalid()));
        }
        if self.probe.close_blocked.load(Ordering::Relaxed) {
            return Poll::Pending;
        }
        self.socket = None;
        Poll::Ready(Ok(self.late.take()))
    }
    fn abort_local(self: Box<Self>) {
        drop(self);
    }
}
impl Drop for Exchange {
    fn drop(&mut self) {
        self.socket = None;
        if self
            .probe
            .bank
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .account(ResourceKind::CleanupItemsMax)
            .used()
            > 0
        {
            self.probe.drops_funded.fetch_add(1, Ordering::Relaxed);
        }
        self.probe.live.fetch_sub(1, Ordering::Relaxed);
    }
}
#[derive(Clone)]
struct Compiler {
    id: BindingRegistrationIdentity,
    invoke: bool,
    media: &'static str,
    peer: SocketAddr,
    probe: Arc<NativeProbe>,
    ascii_continuation: bool,
}
impl ConsumerActionPreparation for Compiler {
    fn binding(&self) -> BindingId {
        self.id.binding_id()
    }
    fn bounds(&self) -> ConsumerPreparationBounds {
        ConsumerPreparationBounds {
            work: 32,
            temporary_bytes: self.probe.rollback_bytes.max(256) as u64,
            retained_bytes: 1024 + self.probe.mapping_bytes as u64,
        }
    }
    fn compile_action(
        &self,
        input: ConsumerActionPreparationInput<'_>,
    ) -> CoreResult<Option<Box<dyn ConsumerActionProgram>>> {
        let Some((address, path)) = input
            .endpoint
            .strip_prefix("linkedudp://")
            .and_then(|target| target.split_once('/'))
        else {
            return Ok(None);
        };
        if address.parse::<SocketAddr>().ok() != Some(self.peer)
            || self.invoke != (input.operation == Operation::InvokeAction)
            || (!self.invoke
                && matches!(
                    (path, self.ascii_continuation),
                    ("numeric", true) | ("ascii", false)
                ))
        {
            return Ok(None);
        }
        let facts = input
            .document
            .form(
                clinkz_wot_td::semantic::FormOwner::Action(input.name),
                input.form,
            )
            .unwrap();
        if (!nosec(input.requirements)
            && (!path.starts_with("secure/") || !is_datagram_key(input.requirements.security)))
            || facts.content_coding.is_some()
            || facts.additional_responses
            || input
                .requirements
                .input
                .is_some_and(|(_, media)| media != self.media)
            || input
                .requirements
                .output
                .is_some_and(|(_, media)| media != self.media)
        {
            return Ok(None);
        }
        if self.probe.fail_compilation == Some((input.form, input.operation)) {
            return Err(CoreError::Binding(context()));
        }
        let backing = vec![0xa5; self.probe.mapping_bytes].into_boxed_slice();
        let live = self
            .probe
            .mapping_live
            .fetch_add(backing.len(), Ordering::Relaxed);
        self.probe
            .mapping_peak
            .fetch_max(live + backing.len(), Ordering::Relaxed);
        let native = Native {
            backing,
            binding: self.binding(),
            peer: self.peer,
            endpoint: input.endpoint.into(),
            operation: input.operation,
            media: self.media,
            // The anonymous secure-route shape issues text IDs. Its
            // authenticated alternative and the controls use a numeric ID.
            ascii_continuation: self.ascii_continuation
                || (path == "secure/invoke" && nosec(input.requirements)),
            security: input.requirements.security.clone(),
            probe: self.probe.clone(),
        };
        Ok(Some(if self.invoke {
            Box::new(Invoke(native))
        } else {
            Box::new(Control(native))
        }))
    }
}
struct Access;
impl ConsumerAccessService for Access {
    fn qualification_revision(&self) -> u64 {
        0
    }

    fn authorize(&self, _: BindingRegistrationIdentity, t: &str, _: Operation) -> CoreResult<()> {
        if t.starts_with("linkedudp://127.0.0.1:") {
            Ok(())
        } else {
            Err(invalid())
        }
    }
    fn authorize_instance(
        &self,
        _: &ConsumerInstanceRef,
        b: BindingRegistrationIdentity,
        t: &str,
        o: Operation,
    ) -> CoreResult<()> {
        self.authorize(b, t, o)
    }
    fn work(&self) -> u64 {
        1
    }
    fn retained_bytes(&self) -> u64 {
        0
    }
}
struct DatagramGrant {
    audience: Box<str>,
    operation: Operation,
    key: u8,
}
fn is_datagram_key(requirement: &SecurityRequirement) -> bool {
    matches!(requirement, SecurityRequirement::Scheme { scheme, parameters }
        if scheme == "apikey"
            && parameters.len() == 2
            && parameters[0].0 == "in" && parameters[0].1 == "header"
            && parameters[1].0 == "name" && parameters[1].1 == "X-Action-Key")
}
struct DatagramKeyAccess {
    credential: AtomicU8,
    denied: AtomicBool,
    native: bool,
    authorizations: AtomicUsize,
    issuances: AtomicUsize,
}
impl DatagramKeyAccess {
    fn new(native: bool) -> Self {
        Self {
            credential: AtomicU8::new(0),
            denied: AtomicBool::new(false),
            native,
            authorizations: AtomicUsize::new(0),
            issuances: AtomicUsize::new(0),
        }
    }
}
impl ConsumerAccessService for DatagramKeyAccess {
    fn qualification_revision(&self) -> u64 {
        0
    }
    fn supports_security(&self, requirement: &SecurityRequirement) -> bool {
        is_datagram_key(requirement)
    }
    fn supports_native_grant(
        &self,
        requirement: &SecurityRequirement,
        representation: TypeId,
    ) -> bool {
        self.native
            && is_datagram_key(requirement)
            && representation == TypeId::of::<DatagramGrant>()
    }
    fn authorize(&self, _: BindingRegistrationIdentity, _: &str, _: Operation) -> CoreResult<()> {
        panic!("selection and installation must not call authorization");
    }
    fn authorize_instance(
        &self,
        _: &ConsumerInstanceRef,
        _: BindingRegistrationIdentity,
        target: &str,
        _: Operation,
    ) -> CoreResult<()> {
        self.authorizations.fetch_add(1, Ordering::Relaxed);
        if self.denied.load(Ordering::Relaxed) || !target.contains("/secure/") {
            return Err(CoreError::Security {
                reason: SecurityFailureReason::AuthorizationDenied,
                context: context(),
            });
        }
        Ok(())
    }
    fn outbound_security(
        &self,
        _: &ConsumerInstanceRef,
        _: BindingRegistrationIdentity,
        target: &str,
        operation: Operation,
        requirement: &SecurityRequirement,
    ) -> CoreResult<Option<OutboundSecurity>> {
        assert!(is_datagram_key(requirement));
        self.issuances.fetch_add(1, Ordering::Relaxed);
        let key = self.credential.load(Ordering::Relaxed);
        if key == 0 {
            return Err(CoreError::Security {
                reason: SecurityFailureReason::MissingCredentials,
                context: context(),
            });
        }
        Ok(Some(OutboundSecurity::new(DatagramGrant {
            audience: target.into(),
            operation,
            key,
        })))
    }
    fn work(&self) -> u64 {
        1
    }
    fn retained_bytes(&self) -> u64 {
        size_of::<Self>() as u64
    }
}

fn work() -> WorkBudget {
    WorkClass::ALL
        .into_iter()
        .fold(WorkBudget::new(), |b, c| b.with_remaining(c, 1_000_000))
}
fn now() -> MonotonicInstant {
    MonotonicInstant::new(ClockId::new(1), 0)
}
fn cx() -> Context<'static> {
    Context::from_waker(Waker::noop())
}
fn invalid() -> CoreError {
    CoreError::Validation(ErrorContext::new(ErrorPhase::Binding, RetryClass::Never))
}
fn unsupported_action() -> CoreError {
    CoreError::UnsupportedOperation(context())
}
fn nosec(requirements: ConsumerActionRequirements<'_>) -> bool {
    *requirements.security == clinkz_wot_core::security::SecurityRequirement::NOSEC
}
fn instance() -> ConsumerInstance {
    ConsumerInstance::new(ThingSlotId::new(SlotIndex::new(1), Generation::INITIAL))
}
fn datagram_registry(peer: SocketAddr, probe: &Arc<NativeProbe>) -> ConsumerActionRegistry {
    ConsumerActionRegistry::try_new_fixed(selection::datagram_registrations(
        peer,
        probe,
        &[(70, true, false), (71, false, false)],
    ))
    .unwrap()
}
fn client(
    peer: SocketAddr,
    bank: Arc<HostResourceAccounts>,
    probe: Arc<NativeProbe>,
    data: Arc<Probe>,
    owner: &ConsumerInstance,
) -> (ConsumerActionAssociation, ConsumerActions) {
    *probe.bank.lock().unwrap() = Some(bank.clone());
    let registry = datagram_registry(peer, &probe);
    let td = serde_json::from_value(serde_json::json!({"@context":"https://www.w3.org/2022/wot/td/v1.1", "title":"native Action", "security":["n"], "securityDefinitions":{"n":{"scheme":"nosec"}},
        "actions":{"run":{"input":{"type":"integer"}, "output":{"type":"integer"}, "forms":[
            {"href":format!("linkedudp://{peer}/action"), "op":["invokeaction","queryaction","cancelaction"]}]}}})).unwrap();
    let d = registry
        .prepare_action(
            &td,
            "run",
            ConsumerActionSelectors::default(),
            GatewayDefaultV1::LIMITS,
            bank.clone(),
            &mut work(),
        )
        .unwrap();
    drop(td);
    drop(registry);
    let services = retain_datagram_services(services(data).data, &bank);
    bind_datagram_action(d, owner, bank, &services, &probe)
}

fn retain_datagram_services(
    data: Arc<dyn ConsumerDataService>,
    bank: &Arc<HostResourceAccounts>,
) -> RetainedConsumerServices {
    RetainedConsumerServices {
        data: ConsumerServiceOwner::retain_data(data, bank).ok().unwrap(),
        access: ConsumerServiceOwner::retain_access(Arc::new(Access), bank)
            .ok()
            .unwrap(),
    }
}
fn bind_datagram_action(
    definition: ConsumerActionDefinition,
    owner: &ConsumerInstance,
    bank: Arc<HostResourceAccounts>,
    services: &RetainedConsumerServices,
    probe: &Arc<NativeProbe>,
) -> (ConsumerActionAssociation, ConsumerActions) {
    let execution = ConsumerActionExecutions::for_definition(&definition, |op| {
        ConsumerActionExecution::new(
            Rc::new(DatagramExecutor::new(op.binding, probe.clone())),
            services,
        )
    });
    let installation = ConsumerActionInstallation::try_new(Rc::new(definition), execution, &bank)
        .unwrap_or_else(|e| panic!("{:?}", e.error()));
    let association =
        ConsumerActionAssociation::try_new(owner.reference(), installation, bank.clone())
            .unwrap_or_else(|e| panic!("{:?}", e.error()));
    (association, ConsumerActions::try_new(1, bank).unwrap())
}
fn drive(h: &ConsumerActionHandle, expected: ConsumerActionState) {
    let start = Instant::now();
    loop {
        h.progress(&mut cx(), now()).unwrap();
        if h.state().unwrap() == expected {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(2));
        std::thread::yield_now();
    }
}
fn clean(b: &HostResourceAccounts) {
    for k in ResourceKind::ALL {
        assert_eq!(b.account(k).used(), 0, "{k:?}");
    }
}
fn peer(
    messages: Vec<(&'static [u8], &'static [u8])>,
) -> (SocketAddr, std::thread::JoinHandle<()>) {
    let s = UdpSocket::bind("127.0.0.1:0").unwrap();
    s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let address = s.local_addr().unwrap();
    (
        address,
        std::thread::spawn(move || {
            for (expected, answer) in messages {
                let mut bytes = [0u8; 128];
                let (n, address) = s.recv_from(&mut bytes).unwrap();
                assert_eq!(&bytes[..n], expected);
                s.send_to(answer, address).unwrap();
            }
        }),
    )
}
#[test]
fn distinct_downstream_invoke_and_control_bindings_execute_native_action_lifecycle() {
    let (address, peer) = peer(vec![
        (b"INVOKE 12", b"ACCEPT 7"),
        (b"QUERY 7", b"WAIT"),
        (b"CANCEL 7", b"STOP REQUESTED"),
        (b"QUERY 7", b"OUTPUT 24"),
    ]);
    let b = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let p = Arc::new(NativeProbe::default());
    let data = Arc::new(Probe::default());
    let owner = instance();
    let runtime = client(address, b.clone(), p.clone(), data.clone(), &owner);
    let h = runtime
        .1
        .invoke_action(
            &runtime.0,
            Some(Payload::new(b"12".as_slice(), "application/json")),
            Deadline::NONE,
            now(),
        )
        .ok()
        .unwrap();
    assert!(matches!(
        h.progress(&mut cx(), now()).unwrap(),
        ActionTurn::Waiting | ActionTurn::Advanced
    ));
    // The peer can reply in the first poll. Retirement still needs its own turn.
    assert_eq!(p.polls.load(Ordering::Relaxed), 1);
    assert_eq!(p.live.load(Ordering::Relaxed), 1);
    assert_eq!(h.state().unwrap(), ConsumerActionState::Invoking);
    drive(&h, ConsumerActionState::Pending);
    h.query(now()).unwrap();
    drive(&h, ConsumerActionState::Pending);
    h.request_cancel(now()).unwrap();
    drive(&h, ConsumerActionState::Pending);
    h.query(now()).unwrap();
    drive(&h, ConsumerActionState::Completed);
    let s = h.take_settlement(now()).unwrap();
    assert!(s.accepted());
    assert_eq!(
        s.remote_cancellation(),
        ConsumerActionCancellation::Requested
    );
    assert_eq!(s.result().unwrap().data().unwrap().body.as_ref(), b"24");
    assert_ne!(
        s.selected_form(Operation::InvokeAction).unwrap().0,
        s.selected_form(Operation::QueryAction).unwrap().0
    );
    assert_eq!(p.live.load(Ordering::Relaxed), 0);
    assert_eq!(p.drops_funded.load(Ordering::Relaxed), 4);
    drop(h);
    drop(runtime);
    drop(owner);
    assert!(b.account(ResourceKind::EngineLiveBytesGlobalMax).used() > 0);
    drop(s);
    clean(&b);
    peer.join().unwrap();
}
#[test]
fn delayed_cleanup_keeps_raw_late_output_first_cause_and_original_funding() {
    let (address, peer) = peer(vec![
        (b"INVOKE 12", b"ACCEPT 7"),
        (b"QUERY 7", b"OUTPUT invalid"),
    ]);
    let b = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let p = Arc::new(NativeProbe::default());
    let data = Arc::new(Probe::default());
    let owner = instance();
    let runtime = client(address, b.clone(), p.clone(), data.clone(), &owner);
    let h = runtime
        .1
        .invoke_action(
            &runtime.0,
            Some(Payload::new(b"12".as_slice(), "application/json")),
            Deadline::NONE,
            now(),
        )
        .ok()
        .unwrap();
    drive(&h, ConsumerActionState::Pending);
    p.close_blocked.store(true, Ordering::Relaxed);
    h.query(now()).unwrap();
    let start = Instant::now();
    while p.replies.load(Ordering::Relaxed) < 2 {
        h.progress(&mut cx(), now()).unwrap();
        assert!(start.elapsed() < Duration::from_secs(2));
        std::thread::yield_now();
    }
    h.cancel_local();
    owner.revoke();
    p.fail_close.store(true, Ordering::Relaxed);
    h.progress(&mut cx(), now()).unwrap();
    assert!(h.take_settlement(now()).is_err());
    assert_eq!(p.live.load(Ordering::Relaxed), 1);
    assert!(b.account(ResourceKind::CleanupBytesMax).used() > 0);
    // Losing the root does not dispose work retained by its original handle.
    drop(runtime);
    let replacement = instance();
    drop(replacement);
    p.close_blocked.store(false, Ordering::Relaxed);
    drive(&h, ConsumerActionState::Closed);
    let s = h.take_settlement(now()).unwrap();
    assert!(matches!(s.first_cause(), Some(CoreError::Cancelled(_))));
    assert!(s.cleanup_error().is_some());
    assert!(s.validation_error().is_none());
    assert!(s.native_result().unwrap().is_ok());
    assert!(s.result().is_err());
    assert!(s.accepted());
    assert_eq!(data.validates.load(Ordering::Relaxed), 1);
    assert_eq!(p.live.load(Ordering::Relaxed), 0);
    assert_eq!(p.drops_funded.load(Ordering::Relaxed), 2);
    drop(h);
    drop(owner);
    drop(s);
    clean(&b);
    peer.join().unwrap();
}

#[test]
fn last_local_owner_uses_funded_nonblocking_abort_without_remote_cancel() {
    let peer = UdpSocket::bind("127.0.0.1:0").unwrap();
    peer.set_nonblocking(true).unwrap();
    let b = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let p = Arc::new(NativeProbe::default());
    let data = Arc::new(Probe::default());
    let owner = instance();
    let runtime = client(
        peer.local_addr().unwrap(),
        b.clone(),
        p.clone(),
        data,
        &owner,
    );
    let h = runtime
        .1
        .invoke_action(
            &runtime.0,
            Some(Payload::new(b"12".as_slice(), "application/json")),
            Deadline::NONE,
            now(),
        )
        .ok()
        .unwrap();
    p.close_blocked.store(true, Ordering::Relaxed);
    drop(runtime);
    h.progress(&mut cx(), now()).unwrap();
    assert!(h.take_settlement(now()).is_err());
    assert_eq!(p.live.load(Ordering::Relaxed), 1);
    drop(h);
    drop(owner);
    assert_eq!(p.live.load(Ordering::Relaxed), 0);
    assert_eq!(p.drops_funded.load(Ordering::Relaxed), 1);
    for port in p.ports.lock().unwrap().iter() {
        drop(UdpSocket::bind(port).unwrap());
    }
    let mut bytes = [0; 32];
    assert_eq!(
        peer.recv(&mut bytes).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    clean(&b);
}

#[derive(Default)]
struct CodecProbe {
    validations: AtomicUsize,
    unavailable: ConsumerAvailabilityState,
    changed: AtomicBool,
}
/// Two actual representations of one output schema. An output-only variant
/// deliberately cannot validate the Action's integer input.
struct Representation {
    operation: Operation,
    body: u64,
    output_only: bool,
    probe: Arc<CodecProbe>,
    bank: Arc<HostResourceAccounts>,
}
impl ValueValidator for Representation {
    fn content_type(&self) -> &str {
        ConsumerDataService::content_type(self)
    }
    fn supports(&self, schema: &data_schema::PreparedSchema) -> bool {
        ConsumerDataService::supports_schema(self, schema)
    }
    fn body_bytes(&self) -> usize {
        self.policy().body_bytes as usize
    }
    fn available(&self) -> bool {
        ConsumerDataService::availability(self).is_available()
    }
    fn validate(
        &self,
        schema: &data_schema::PreparedSchema,
        payload: PayloadView<'_>,
    ) -> CoreResult<()> {
        self.probe.validations.fetch_add(1, Ordering::Relaxed);
        assert!(
            self.bank
                .account(ResourceKind::BindingPollTemporaryBytesGlobalMax)
                .used()
                >= self.policy().temporary_bytes
        );
        if payload.content_type != ConsumerDataService::content_type(self)
            || payload.content_coding.is_some()
            || payload.body.len() as u64 > self.body
        {
            return Err(invalid());
        }
        if self.operation == Operation::InvokeAction {
            return clinkz_wot_codec_json::validate_json(schema, payload.body);
        }
        // The native text is borrowed directly, with shared constraint meaning
        // evaluated by Core. There is no intermediate JSON or conversion API.
        struct Text<'a>(&'a str);
        impl data_schema::ValueAccess for Text<'_> {
            type Node = Option<i64>;
            fn kind(
                &self,
                node: Self::Node,
            ) -> Result<data_schema::ValueType, data_schema::SchemaViolation> {
                Ok(if node.is_some() {
                    data_schema::ValueType::Integer
                } else {
                    data_schema::ValueType::String
                })
            }
            fn number(
                &self,
                node: Self::Node,
            ) -> Result<data_schema::NumberValue<'_>, data_schema::SchemaViolation> {
                node.map(data_schema::NumberValue::Signed)
                    .ok_or(data_schema::SchemaViolation::Value)
            }
            fn string_length(&self, _: Self::Node) -> Result<usize, data_schema::SchemaViolation> {
                Ok(self.0.chars().count())
            }
            fn property(
                &self,
                _: Self::Node,
                _: &str,
            ) -> Result<Option<Self::Node>, data_schema::SchemaViolation> {
                Err(data_schema::SchemaViolation::Value)
            }
        }
        let text = std::str::from_utf8(payload.body).map_err(|_| invalid())?;
        let node = if schema.accepts_kind(data_schema::ValueType::Integer) {
            Some(text.parse::<i64>().map_err(|_| invalid())?)
        } else {
            None
        };
        schema.validate(&Text(text), node).map_err(|_| invalid())
    }
}
impl ConsumerDataService for Representation {
    fn action_validator(&self) -> Option<&dyn ValueValidator> {
        Some(self)
    }

    fn qualification_revision(&self) -> u64 {
        u64::from(self.probe.changed.load(Ordering::Relaxed))
    }

    fn content_type(&self) -> &str {
        if self.operation == Operation::InvokeAction {
            "application/json"
        } else {
            "text/plain"
        }
    }
    fn supports_schema(&self, schema: &data_schema::PreparedSchema) -> bool {
        use data_schema::{PreparedSchema as S, ValueType as T};
        match self.operation {
            Operation::InvokeAction => true,
            Operation::QueryAction => {
                matches!(schema, S::String { .. } | S::Type(T::String))
                    || (!self.output_only
                        && matches!(schema, S::Integer { .. } | S::Type(T::Integer)))
            }
            _ => false, // A Cancel acknowledgement is not an application value.
        }
    }
    fn availability(&self) -> ConsumerAvailability {
        self.probe.unavailable.snapshot()
    }
    fn policy(&self) -> ConsumerDataPolicy {
        ConsumerDataPolicy {
            retained_bytes: 64,
            temporary_bytes: match self.operation {
                Operation::InvokeAction => 64,
                Operation::QueryAction => 1024,
                _ => 2048, // This unused application-codec role needs no scratch.
            },
            body_bytes: self.body,
            encoded_selection_bytes: 0,
            validation_work: if self.operation == Operation::InvokeAction {
                47
            } else {
                7
            },
        }
    }
    fn validate(&self, schema: &data_schema::PreparedSchema, payload: &Payload) -> CoreResult<()> {
        ValueValidator::validate(self, schema, payload.view())
    }
}
fn representation_client(
    peer: SocketAddr,
    bank: &Arc<HostResourceAccounts>,
    native: &Arc<NativeProbe>,
    codecs: &[Arc<CodecProbe>; 3],
    limits: (u64, u64),
    output_only: bool,
    owner: &ConsumerInstance,
) -> (ConsumerActionAssociation, ConsumerActions) {
    *native.bank.lock().unwrap() = Some(bank.clone());
    let operations = [
        Operation::InvokeAction,
        Operation::QueryAction,
        Operation::CancelAction,
    ];
    let registry = ConsumerActionRegistry::try_new_fixed(
        operations
            .iter()
            .enumerate()
            .map(|(i, _)| {
                ConsumerActionRegistration::new(
                    Compiler {
                        id: BindingRegistrationIdentity::new(
                            BindingId::new(80 + i as u32),
                            BindingGeneration::INITIAL,
                            configuration().configuration(),
                            configuration().native_compatibility(),
                            i as u32,
                        ),
                        invoke: i == 0,
                        media: if i == 0 {
                            "application/json"
                        } else {
                            "text/plain"
                        },
                        peer,
                        ascii_continuation: false,
                        probe: native.clone(),
                    },
                    nosec,
                )
            })
            .collect(),
    )
    .unwrap();
    let td = serde_json::from_value(serde_json::json!({
        "@context":"https://www.w3.org/2022/wot/td/v1.1", "title":"independent representations",
        "security":["n"], "securityDefinitions":{"n":{"scheme":"nosec"}},
        "actions":{"run":{"input":{"type":"integer"},
            "output":{"type":"string", "minLength":5, "maxLength":5}, "forms":[
                {"href":format!("linkedudp://{peer}/invoke"),"contentType":"application/json","op":"invokeaction"},
                {"href":format!("linkedudp://{peer}/query"),"contentType":"application/json","response":{"contentType":"text/plain"},"op":"queryaction"},
                {"href":format!("linkedudp://{peer}/cancel"),"contentType":"text/plain","op":"cancelaction"}
        ]}}})).unwrap();
    let selectors = ConsumerActionSelectors {
        invoke: ConsumerSelector {
            form: Some(0),
            binding: Some(BindingId::new(80)),
        },
        query: ConsumerSelector {
            form: Some(1),
            binding: Some(BindingId::new(81)),
        },
        cancel: ConsumerSelector {
            form: Some(2),
            binding: Some(BindingId::new(82)),
        },
    };
    let definition = registry
        .prepare_action(
            &td,
            "run",
            selectors,
            GatewayDefaultV1::LIMITS,
            bank.clone(),
            &mut work(),
        )
        .unwrap();
    drop((td, registry));
    let access = ConsumerServiceOwner::retain_access(Arc::new(Access), bank)
        .ok()
        .unwrap();
    let execution = ConsumerActionExecutions::for_definition(&definition, |op| {
        let i = (op.binding.get() - 80) as usize;
        let data = (i != 2).then(|| {
            ConsumerServiceOwner::retain_data(
                Arc::new(Representation {
                    operation: operations[i],
                    body: if i == 0 { limits.0 } else { limits.1 },
                    output_only,
                    probe: codecs[i].clone(),
                    bank: bank.clone(),
                }),
                bank,
            )
            .ok()
            .unwrap()
        });
        ConsumerActionExecution {
            executor: Rc::new(DatagramExecutor::new(op.binding, native.clone())),
            input: data.clone(),
            output: data,
            access: access.clone(),
        }
    });
    let installed = ConsumerActionInstallation::try_new(Rc::new(definition), execution, bank)
        .unwrap_or_else(|e| panic!("{:?}", e.error()));
    let association =
        ConsumerActionAssociation::try_new(owner.reference(), installed, bank.clone())
            .unwrap_or_else(|e| panic!("{:?}", e.error()));
    (
        association,
        ConsumerActions::try_new(1, bank.clone()).unwrap(),
    )
}

#[test]
fn independent_query_representation_owns_schema_validation_limits_and_per_operation_backing() {
    // Same Action output meaning, independent body limits and codecs. Also
    // reject a valid text representation that violates the shared schema.
    for (invoke_limit, query_limit, output_only, answer, valid) in [
        (2, 64, false, b"OUTPUT ready".as_slice(), true),
        (64, 64, false, b"OUTPUT ready".as_slice(), true),
        (64, 64, true, b"OUTPUT ready".as_slice(), true),
        (64, 4, true, b"OUTPUT ready".as_slice(), false),
        (64, 64, true, b"OUTPUT no".as_slice(), false),
    ] {
        let (address, peer) = peer(vec![
            (b"INVOKE 12", b"ACCEPT 7"),
            (b"CANCEL 7", b"STOP REQUESTED"),
            (b"QUERY 7", answer),
        ]);
        let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
        let native = Arc::new(NativeProbe::default());
        let codecs = [0, 1, 2].map(|_| Arc::new(CodecProbe::default()));
        let owner = instance();
        let runtime = representation_client(
            address,
            &bank,
            &native,
            &codecs,
            (invoke_limit, query_limit),
            output_only,
            &owner,
        );
        let h = runtime
            .1
            .invoke_action(
                &runtime.0,
                Some(Payload::new(b"12".as_slice(), "application/json")),
                Deadline::NONE,
                now(),
            )
            .ok()
            .unwrap();
        let identity = h.identity().unwrap();
        assert_eq!(
            bank.account(ResourceKind::BindingPollTemporaryBytesGlobalMax)
                .used(),
            256
        );
        drive(&h, ConsumerActionState::Pending);
        // The generous, both-role case isolates media while Invoke remains
        // available. Other cases also prove retirement of its codec dependency.
        codecs[0]
            .unavailable
            .set_available(invoke_limit != 2 && !output_only);
        h.request_cancel(now()).unwrap();
        drive(&h, ConsumerActionState::Pending);
        assert_eq!(
            bank.account(ResourceKind::BindingPollTemporaryBytesGlobalMax)
                .used(),
            0
        );
        h.query(now()).unwrap();
        assert_eq!(
            bank.account(ResourceKind::BindingPollTemporaryBytesGlobalMax)
                .used(),
            1024
        );
        let expected = if valid {
            ConsumerActionState::Completed
        } else {
            ConsumerActionState::Closed
        };
        drive(&h, expected);
        assert_eq!(
            bank.account(ResourceKind::BindingPollTemporaryBytesGlobalMax)
                .used(),
            0
        );
        let s = h.take_settlement(now()).unwrap();
        assert_eq!(s.identity(), &identity);
        assert_eq!(
            s.remote_cancellation(),
            ConsumerActionCancellation::Requested
        );
        assert_eq!(s.result().is_ok(), valid);
        let output = s.native_result().unwrap().unwrap().data().unwrap();
        assert_eq!(output.content_type, "text/plain");
        assert_eq!(output.body, &answer[7..]);
        assert_eq!(codecs[0].validations.load(Ordering::Relaxed), 1);
        assert_eq!(
            codecs[1].validations.load(Ordering::Relaxed),
            usize::from(query_limit >= 5)
        );
        assert_eq!(codecs[2].validations.load(Ordering::Relaxed), 0);
        drop((h, runtime, owner));
        assert!(bank.account(ResourceKind::CleanupBytesMax).used() > 0);
        drop(s);
        drop(identity);
        clean(&bank);
        peer.join().unwrap();
    }
}

#[test]
fn late_query_text_keeps_original_codec_funding_and_failure_evidence() {
    for changed in [false, true] {
        let (address, peer) = peer(vec![
            (b"INVOKE 12", b"ACCEPT 7"),
            (b"QUERY 7", b"OUTPUT ready"),
        ]);
        let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
        let native = Arc::new(NativeProbe::default());
        let codecs = [0, 1, 2].map(|_| Arc::new(CodecProbe::default()));
        let owner = instance();
        let runtime =
            representation_client(address, &bank, &native, &codecs, (2, 64), true, &owner);
        let h = runtime
            .1
            .invoke_action(
                &runtime.0,
                Some(Payload::new(b"12".as_slice(), "application/json")),
                Deadline::NONE,
                now(),
            )
            .ok()
            .unwrap();
        let identity = h.identity().unwrap();
        drive(&h, ConsumerActionState::Pending);
        h.query(now()).unwrap();
        native.close_blocked.store(true, Ordering::Relaxed);
        native.fail_with_late.store(true, Ordering::Relaxed);
        drive(&h, ConsumerActionState::Closing);
        assert_eq!(codecs[1].validations.load(Ordering::Relaxed), 0);
        h.cancel_local();
        owner.revoke();
        native.fail_close.store(true, Ordering::Relaxed);
        h.progress(&mut cx(), now()).unwrap();
        assert!(h.take_settlement(now()).is_err());
        codecs[0].unavailable.set_available(false);
        codecs[1].changed.store(changed, Ordering::Relaxed);
        drop((runtime, owner));
        native.close_blocked.store(false, Ordering::Relaxed);
        drive(&h, ConsumerActionState::Closed);
        let s = h.take_settlement(now()).unwrap();
        assert_eq!(s.identity(), &identity);
        assert!(s.native_error().is_some());
        assert!(s.cleanup_error().is_some());
        assert!(s.validation_error().is_none());
        assert!(s.result().is_err());
        let output = s.native_result().unwrap().unwrap().data().unwrap();
        assert_eq!(output.content_type, "text/plain");
        assert_eq!(output.body, b"ready");
        assert_eq!(codecs[0].validations.load(Ordering::Relaxed), 1);
        assert_eq!(codecs[1].validations.load(Ordering::Relaxed), 0);
        assert_eq!(native.live.load(Ordering::Relaxed), 0);
        assert_eq!(native.drops_funded.load(Ordering::Relaxed), 2);
        drop(h);
        assert!(bank.account(ResourceKind::CleanupBytesMax).used() > 0);
        drop(s);
        drop(identity);
        clean(&bank);
        peer.join().unwrap();
    }
}

#[test]
fn actual_security_and_continuation_transfer_qualify_before_any_datagram() {
    let (address, server) = peer(vec![
        (b"INVOKE 12 A", b"ACCEPT 7"),
        (b"CANCEL 7 B", b"STOP REQUESTED"),
        (b"QUERY 7 C", b"OUTPUT 24"),
    ]);
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let probe = Arc::new(NativeProbe::default());
    *probe.bank.lock().unwrap() = Some(bank.clone());
    let registry = ConsumerActionRegistry::try_new_fixed(
        [true, false]
            .into_iter()
            .enumerate()
            .map(|(i, invoke)| {
                let binding = BindingId::new(70 + i as u32);
                ConsumerActionRegistration::new(
                    Compiler {
                        id: BindingRegistrationIdentity::new(
                            binding,
                            BindingGeneration::INITIAL,
                            configuration().configuration(),
                            configuration().native_compatibility(),
                            i as u32,
                        ),
                        invoke,
                        media: "application/json",
                        peer: address,
                        probe: probe.clone(),
                        ascii_continuation: false,
                    },
                    |r| nosec(r) || is_datagram_key(r.security),
                )
            })
            .collect(),
    )
    .unwrap();
    let td = serde_json::from_value(serde_json::json!({
        "@context":"https://www.w3.org/2022/wot/td/v1.1", "title":"secure Action transfers",
        "security":["key"], "securityDefinitions":{
            "n":{"scheme":"nosec"}, "key":{"scheme":"apikey","in":"header","name":"X-Action-Key"},
            "either":{"scheme":"combo","oneOf":["n","key"]}
        },
        "actions":{"run":{"input":{"type":"integer"},"output":{"type":"integer"},"forms":[
            {"href":format!("linkedudp://{address}/secure/invoke"),"op":"invokeaction","security":["either"]},
            {"href":format!("linkedudp://{address}/secure/query"),"op":"queryaction"},
            {"href":format!("linkedudp://{address}/secure/cancel"),"op":"cancelaction"}
        ]}}
    })).unwrap();
    let definition = Rc::new(
        registry
            .prepare_action(
                &td,
                "run",
                Default::default(),
                GatewayDefaultV1::LIMITS,
                bank.clone(),
                &mut work(),
            )
            .unwrap(),
    );
    assert!(is_datagram_key(&definition.input().invoke.security));
    drop((td, registry));

    let data = ConsumerServiceOwner::retain_data(services(Arc::new(Probe::default())).data, &bank)
        .ok()
        .unwrap();
    let offer = |access: Arc<DatagramKeyAccess>, incompatible: Option<Operation>| {
        let access = ConsumerServiceOwner::retain_access(access, &bank)
            .ok()
            .unwrap();
        ConsumerActionExecutions::for_definition(&definition, |operation| {
            let mut executor =
                DatagramExecutor::new(BindingId::new(operation.binding.get() + 10), probe.clone());
            if incompatible == Some(operation.operation) {
                executor.accepts_ascii = Some(true);
            }
            ConsumerActionExecution {
                executor: Rc::new(executor),
                input: Some(data.clone()),
                output: Some(data.clone()),
                access: access.clone(),
            }
        })
    };
    let access = Arc::new(DatagramKeyAccess::new(true));
    for operation in [Operation::QueryAction, Operation::CancelAction] {
        let error = ConsumerActionInstallation::try_new(
            definition.clone(),
            offer(access.clone(), Some(operation)),
            &bank,
        )
        .err()
        .expect("the actual control cannot use the original Invoke's token");
        let ((returned, _), error) = error.into_parts();
        assert!(matches!(error.error(), CoreError::UnsupportedOperation(_)));
        assert!(Rc::ptr_eq(&returned, &definition));
    }
    let no_grant = Arc::new(DatagramKeyAccess::new(false));
    assert!(
        ConsumerActionInstallation::try_new(
            definition.clone(),
            offer(no_grant.clone(), None),
            &bank
        )
        .is_err()
    );
    assert_eq!(no_grant.authorizations.load(Ordering::Relaxed), 0);
    assert_eq!(no_grant.issuances.load(Ordering::Relaxed), 0);
    let installed =
        ConsumerActionInstallation::try_new(definition.clone(), offer(access.clone(), None), &bank)
            .unwrap_or_else(|error| panic!("{:?}", error.error()));
    assert_eq!(access.authorizations.load(Ordering::Relaxed), 0);
    assert_eq!(access.issuances.load(Ordering::Relaxed), 0);
    assert!(probe.ports.lock().unwrap().is_empty());

    let owner = instance();
    let consumer = ConsumerActionAssociation::try_new(owner.reference(), installed, bank.clone())
        .ok()
        .unwrap();
    let runtime = ConsumerActions::try_new(1, bank.clone()).unwrap();
    let invoke = || {
        runtime.invoke_action(
            &consumer,
            Some(Payload::new(b"12".as_slice(), "application/json")),
            Deadline::NONE,
            now(),
        )
    };
    let refusal = invoke()
        .err()
        .expect("credentials are required at the effect");
    assert!(matches!(
        refusal.error().error(),
        CoreError::Security {
            reason: SecurityFailureReason::MissingCredentials,
            ..
        }
    ));
    assert!(probe.ports.lock().unwrap().is_empty());
    access.credential.store(b'A', Ordering::Relaxed);
    access.denied.store(true, Ordering::Relaxed);
    assert!(matches!(
        invoke().err().unwrap().error().error(),
        CoreError::Security {
            reason: SecurityFailureReason::AuthorizationDenied,
            ..
        }
    ));
    assert_eq!(access.issuances.load(Ordering::Relaxed), 1);
    access.denied.store(false, Ordering::Relaxed);
    let invocation = invoke().ok().unwrap();
    drive(&invocation, ConsumerActionState::Pending);
    access.credential.store(b'B', Ordering::Relaxed);
    invocation.request_cancel(now()).unwrap();
    drive(&invocation, ConsumerActionState::Pending);
    access.credential.store(b'C', Ordering::Relaxed);
    invocation.query(now()).unwrap();
    drive(&invocation, ConsumerActionState::Completed);
    let result = invocation.take_settlement(now()).unwrap();
    assert_eq!(result.result().unwrap().data().unwrap().body, b"24");
    assert_eq!(
        result
            .selected_form(Operation::QueryAction)
            .unwrap()
            .0
            .binding_id(),
        BindingId::new(81)
    );
    assert_eq!(access.issuances.load(Ordering::Relaxed), 4);
    server.join().unwrap();
    drop((
        result, invocation, runtime, consumer, definition, data, access,
    ));
    clean(&bank);
}

#[path = "support/action_selection.rs"]
mod selection;
