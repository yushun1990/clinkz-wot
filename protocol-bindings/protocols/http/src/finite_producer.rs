//! Direct native participation in the shared finite execution architecture.
//! No old installation, accept permit, handler or Servient dependency is used.
use crate::{
    HttpFiniteListener, HttpProducerConfig, HttpProducerProgram,
    producer_transport::NativeConnection,
};
use clinkz_wot_core::publication::PublicationObserver;
use clinkz_wot_core::{finite::*, producer::*, *};
use clinkz_wot_foundation::MonotonicInstant;
use std::{
    any::Any,
    net::TcpListener,
    sync::{Arc, Weak},
    task::{Context, Poll},
};

pub(super) const MAX_FINITE_MAPPINGS: usize = 32;
pub(super) type AssignedSocket = Arc<std::sync::Mutex<Option<std::net::TcpListener>>>;

/// Complete immutable source-free operands for one bounded HTTP participant.
/// This is native configuration, not a final-TD qualification certificate.
/// The program comes from pure HTTP preparation; callers provision the owned
/// snapshot before runtime admission. Equality is bounded and passive.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HttpFiniteConfig {
    listen: HttpProducerConfig,
    mappings: Arc<[(AffordanceTarget, HttpProducerProgram)]>,
    instance: ProducerInstanceKey,
    request_timeout_ticks: u64,
    security: Option<crate::HttpServerSecurity>,
    listener: Option<HttpFiniteListener>,
}

impl HttpFiniteConfig {
    fn valid_target(target: &AffordanceTarget, program: &HttpProducerProgram) -> bool {
        match (target, program.operation()) {
            (
                AffordanceTarget::Thing,
                Operation::ReadAllProperties
                | Operation::ReadMultipleProperties
                | Operation::WriteAllProperties
                | Operation::WriteMultipleProperties,
            ) => program.instructions.property_map.is_some(),
            (
                AffordanceTarget::Property(name),
                Operation::ReadProperty | Operation::WriteProperty,
            ) => name.len() <= 256 && program.instructions.property_map.is_none(),
            _ => false,
        }
    }
    pub fn try_new(
        listen: HttpProducerConfig,
        program: HttpProducerProgram,
        instance: ProducerInstanceKey,
        target: AffordanceTarget,
        request_timeout_ticks: u64,
    ) -> Result<Self, BindingInputRejection<(HttpProducerProgram, AffordanceTarget)>> {
        // Program fields are private and produced by the HTTP compiler. Check
        // actual listen operands as well as the bounded native target backing.
        if listen.address.port() == 0
            || program.instructions.secure != listen.secure
            || program.listen_address() != listen.listen_address()
            || !Self::valid_target(&target, &program)
            || request_timeout_ticks == 0
        {
            return Err(BindingInputRejection::new(
                (program, target),
                BindingOperationalError::new(crate::producer::producer_unsupported()),
            ));
        }
        Ok(Self {
            listen,
            mappings: Arc::from([(target, program)]),
            instance,
            request_timeout_ticks,
            security: None,
            listener: None,
        })
    }

    /// One native listener with independently prepared root/Property mappings.
    /// Native method/path collisions refuse before socket acquisition. The
    /// complete mapping set shares immutable backing across configuration loans.
    #[allow(clippy::type_complexity)] // Refusal returns the complete original mapping owners.
    pub fn try_from_mappings(
        listen: HttpProducerConfig,
        mappings: Vec<(AffordanceTarget, HttpProducerProgram)>,
        instance: ProducerInstanceKey,
        request_timeout_ticks: u64,
    ) -> Result<Self, BindingInputRejection<Vec<(AffordanceTarget, HttpProducerProgram)>>> {
        if listen.address.port() == 0
            || mappings.is_empty()
            || mappings.len() > MAX_FINITE_MAPPINGS
            || request_timeout_ticks == 0
            || mappings.iter().enumerate().any(|(i, (target, program))| {
                program.instructions.secure != listen.secure
                    || !Self::valid_target(target, program)
                    || program.listen_address() != listen.listen_address()
                    || mappings[..i].iter().any(|(_, old)| {
                        old.path_and_query() == program.path_and_query()
                            && old.method() == program.method()
                    })
            })
        {
            return Err(BindingInputRejection::new(
                mappings,
                BindingOperationalError::new(crate::producer::producer_unsupported()),
            ));
        }
        Ok(Self {
            listen,
            mappings: mappings.into(),
            instance,
            request_timeout_ticks,
            security: None,
            listener: None,
        })
    }

    pub fn with_security(mut self, security: crate::HttpServerSecurity) -> CoreResult<Self> {
        if !security.is_ready()
            || !self.listen.secure
            || self.mappings.iter().any(|(_, p)| {
                !p.instructions.secure
                    || p.security_registration.as_ref() != Some(&security.registration)
                    || !security.supports(p.instructions.authentication)
            })
        {
            return Err(crate::producer::producer_unsupported());
        }
        self.security = Some(security);
        Ok(self)
    }
    /// Share compatible native infrastructure with independent participants.
    /// The route lease is acquired at funded start, not configuration time.
    pub fn with_listener(mut self, listener: &HttpFiniteListener) -> CoreResult<Self> {
        if self.security.is_some() || !listener.compatible(self.listen, self.request_timeout_ticks)
        {
            return Err(crate::producer::producer_unsupported());
        }
        self.listener = Some(listener.clone());
        Ok(self)
    }
    pub fn listen_address(&self) -> std::net::SocketAddr {
        self.listen.listen_address()
    }
}

/// One original exclusive native opportunity. It carries no logical authority,
/// is not Clone, and cannot be constructed independently of its HTTP owner.
pub struct HttpFiniteReply {
    correlation: u64,
    mapping: usize,
    issuer: Weak<()>,
    credentials: crate::security::HttpEvidence,
    authentication: crate::security::HttpSecurity,
}

/// Manually polled HTTP participation/correlation owner. This facet directly uses
/// FiniteIngressBinding. Its only interaction with behavior is an owned candidate
/// and a borrowed result; native polling cannot dispatch application code.
///
/// At most 32 native root/Property mappings share one participant's exchange.
/// A compatible HttpFiniteListener can supply the physical listener for several
/// independent participants; each keeps its original recipient and reply.
/// HTTP/1.1 GET/PUT, exact path/Host, 16 headers/8192 bytes, JSON input/output
/// <=4096 bytes and 4096 I/O bytes per native poll. Hyper/socket allocations are native
/// Host backing, not a transitive allocation-free or aggregate-RAM guarantee.
/// Drop performs finite local socket/parser disposal without a task/network wait.
pub struct HttpFiniteBinding {
    configuration: HttpFiniteConfig,
    identity: (BindingId, BindingGeneration),
    issuer: Arc<()>,
    connection: Option<NativeConnection>,
    // An assigned socket has one move into its original ready participation.
    // Other registrations may qualify it, but cannot take or rebind it twice.
    assigned: Option<AssignedSocket>,
    listener: Option<TcpListener>,
    shared_lease: Option<u64>,
    correlation: u64,
    accepted_mapping: Option<usize>,
    request_deadline: Deadline,
    failed: Option<CoreError>,
    closed: bool,
}

impl HttpFiniteBinding {
    /// Passive actual endpoint fact for final qualification, after readiness.
    /// This does not open semantic ingress or change the supplied Form meaning.
    pub fn bound_address(&self) -> Option<std::net::SocketAddr> {
        if self.closed || self.failed.is_some() {
            return None;
        }
        if self.shared_lease.is_some() {
            return self.configuration.listener.as_ref()?.bound_address();
        }
        self.listener.as_ref()?.local_addr().ok()
    }

    /// Pure construction; first funded poll_start owns all native setup.
    pub fn new(
        configuration: HttpFiniteConfig,
        id: BindingId,
        generation: BindingGeneration,
    ) -> Self {
        Self {
            configuration,
            identity: (id, generation),
            issuer: Arc::new(()),
            connection: None,
            assigned: None,
            listener: None,
            shared_lease: None,
            correlation: 0,
            accepted_mapping: None,
            request_deadline: Deadline::NONE,
            failed: None,
            closed: false,
        }
    }

    #[cfg(feature = "prepare")]
    pub(super) fn use_assigned(&mut self, socket: AssignedSocket) {
        self.assigned = Some(socket);
    }

    fn native_error(&self, phase: ErrorPhase) -> CoreError {
        CoreError::Binding(
            ErrorContext::new(phase, RetryClass::Never)
                .with_thing(self.configuration.instance.slot())
                .with_binding(self.identity.0, self.identity.1)
                .with_redacted_cause(627, "finite HTTP native operation failed"),
        )
    }

    fn failure(&mut self, phase: ErrorPhase) -> CoreError {
        let error = self.native_error(phase);
        if self.failed.is_none() {
            self.failed = Some(error.clone());
        }
        error
    }
}

impl Drop for HttpFiniteBinding {
    fn drop(&mut self) {
        // Native disposal precedes configuration/program/service release.
        drop(self.connection.take());
        self.release_shared();
        drop(self.listener.take());
    }
}

impl FiniteIngressBinding for HttpFiniteBinding {
    type Configuration = HttpFiniteConfig;
    type Reply = HttpFiniteReply;

    fn identity(&self) -> (BindingId, BindingGeneration) {
        self.identity
    }
    fn configuration(&self) -> &Self::Configuration {
        &self.configuration
    }
    fn engine_backing_bytes(&self) -> Option<usize> {
        // Both configuration snapshots and accepted candidates share the
        // original mapping/name backing. Input body capacity is charged by the
        // runtime; include its Arc header/alignment and media backing here.
        // The native issuer allocation is retained until replies are disposed.
        Some(
            self.configuration
                .mappings
                .iter()
                .map(|(target, program)| {
                    target
                        .name()
                        .map_or(0, str::len)
                        .next_multiple_of(core::mem::size_of::<usize>())
                        + 2 * core::mem::size_of::<usize>()
                        + program.schema_backing_bytes()
                })
                .sum::<usize>()
                + self.configuration.mappings.len()
                    * core::mem::size_of::<(AffordanceTarget, HttpProducerProgram)>()
                + 4 * core::mem::size_of::<usize>()
                + 64
                + if self.assigned.is_some() {
                    core::mem::size_of::<std::sync::Mutex<Option<std::net::TcpListener>>>()
                        + 2 * core::mem::size_of::<usize>()
                } else {
                    0
                }
                + if self.configuration.security.is_some() {
                    8192
                } else {
                    0
                },
        )
    }
    fn qualified_operation_count(&self) -> Option<usize> {
        Some(self.configuration.mappings.len())
    }
    fn observe_installation(&self, facts: &mut PublicationObserver<'_>) -> CoreResult<()> {
        if let Some(listener) = &self.configuration.listener {
            listener.observe_installation(facts)?;
        }
        if self.bound_address() != Some(self.configuration.listen_address()) {
            return Err(crate::producer::producer_unsupported());
        }
        if let Some(security) = &self.configuration.security {
            security.observe_configuration(facts)?;
            if !security.is_ready() {
                return Err(crate::producer::producer_unsupported());
            }
        }
        Ok(())
    }
    fn prepared_for_instance(&self, key: ProducerInstanceKey) -> bool {
        self.configuration.instance == key
            && self.configuration.listen.secure == self.configuration.security.is_some()
    }
    fn check_ingress(&self) -> CoreResult<()> {
        if let Some(error) = &self.failed {
            return Err(error.clone());
        }
        if self.closed
            || self
                .configuration
                .listener
                .as_ref()
                .is_some_and(|listener| !listener.available())
        {
            return Err(self.native_error(ErrorPhase::Binding));
        }
        Ok(())
    }
    fn covers_definition(
        &self,
        key: ProducerInstanceKey,
        site: clinkz_wot_core::thing::AffordanceSite<'_>,
        form: u32,
        operation: Operation,
        definition: &dyn Any,
    ) -> bool {
        self.prepared_for_instance(key)
            && self.check_ingress().is_ok()
            && self.configuration.mappings.iter().any(|(target, program)| {
                (match (target, site) {
                    (AffordanceTarget::Thing, clinkz_wot_core::thing::AffordanceSite::Thing) => {
                        true
                    }
                    (
                        AffordanceTarget::Property(a),
                        clinkz_wot_core::thing::AffordanceSite::Property(b),
                    ) => a.as_ref() == b,
                    _ => false,
                }) && operation == program.instructions.operation
                    && form == program.form
                    && definition.downcast_ref::<HttpProducerProgram>() == Some(program)
            })
    }

    fn validator(&self) -> Option<&dyn FiniteValidator> {
        Some(self)
    }
    fn security_work(&self) -> u64 {
        self.configuration
            .security
            .as_ref()
            .map_or(0, |s| if s.is_ready() { s.work() } else { 0 })
    }
    fn security_revision(&self) -> u64 {
        self.configuration
            .security
            .as_ref()
            .map_or(0, |s| s.revision())
    }
    fn verify_ingress(
        &self,
        ingress: &FiniteIngress<Self::Reply>,
    ) -> CoreResult<Option<Principal>> {
        if ingress.reply.issuer.as_ptr() != Arc::as_ptr(&self.issuer)
            || ingress.reply.correlation != self.correlation
        {
            return Err(crate::security::denied(
                SecurityFailureReason::InvalidCredentials,
            ));
        }
        match &self.configuration.security {
            Some(security) => security
                .verify(ingress.reply.authentication, &ingress.reply.credentials)
                .map(Some),
            None if !self.configuration.listen.secure => Ok(None),
            None => Err(crate::security::denied(
                SecurityFailureReason::ProviderFailure,
            )),
        }
    }
    fn request_deadline(&self) -> Deadline {
        self.request_deadline
    }
    fn poll_start(&mut self, _: &mut Context<'_>) -> Poll<CoreResult<()>> {
        if self.configuration.listen.secure != self.configuration.security.is_some() {
            return Poll::Ready(Err(crate::security::denied(
                SecurityFailureReason::ProviderFailure,
            )));
        }
        if self.closed {
            return Poll::Ready(Err(crate::producer::producer_unsupported()));
        }
        if let Some(error) = &self.failed {
            return Poll::Ready(Err(error.clone()));
        }
        if self.shared_lease.is_some() {
            return Poll::Ready(Ok(()));
        }
        if let Some(listener) = &self.configuration.listener {
            return match listener.acquire(self.configuration.mappings.clone()) {
                Ok(lease) => {
                    self.shared_lease = Some(lease);
                    Poll::Ready(Ok(()))
                }
                Err(_) => Poll::Ready(Err(self.failure(ErrorPhase::Prepare))),
            };
        }
        if self.listener.is_some() {
            return Poll::Ready(Ok(()));
        }
        if let Some(assigned) = &self.assigned {
            self.listener = assigned.lock().unwrap().take();
            return if self.bound_address() == Some(self.configuration.listen_address()) {
                Poll::Ready(Ok(()))
            } else {
                Poll::Ready(Err(self.failure(ErrorPhase::Prepare)))
            };
        }
        let address = self.configuration.listen_address();
        let socket = match socket2::Socket::new(
            socket2::Domain::for_address(address),
            socket2::Type::STREAM,
            Some(socket2::Protocol::TCP),
        ) {
            Ok(socket) => socket,
            Err(_) => return Poll::Ready(Err(self.failure(ErrorPhase::Prepare))),
        };
        // Retain the partial owner before every fallible native configuration.
        self.listener = Some(socket.into());
        let configured = (|| -> std::io::Result<()> {
            let socket = socket2::SockRef::from(self.listener.as_ref().unwrap());
            socket.set_reuse_address(true)?;
            socket.bind(&address.into())?;
            // Closed setup buffers only the bounded OS listen backlog. No
            // stream is accepted/parsed before the Servient publication commit.
            // The OS owns TCP buffering; peers may wait or be refused when full.
            socket.listen(128)?;
            socket.set_nonblocking(true)
        })();
        if configured.is_err() {
            return Poll::Ready(Err(self.failure(ErrorPhase::Prepare)));
        }
        Poll::Ready(Ok(()))
    }

    fn poll_receive(
        &mut self,
        cx: &mut Context<'_>,
        now: MonotonicInstant,
    ) -> Poll<CoreResult<FiniteIngress<Self::Reply>>> {
        if self.closed || self.failed.is_some() {
            return Poll::Ready(Err(crate::producer::producer_unsupported()));
        }
        if self.connection.is_none() {
            if let Some(lease) = self.shared_lease {
                match self
                    .configuration
                    .listener
                    .as_ref()
                    .unwrap()
                    .receive(lease, cx, now)
                {
                    Ok(Some(shared)) => {
                        self.connection = Some(shared.connection);
                        self.request_deadline = shared.deadline;
                        let Some(next) = self.correlation.checked_add(1) else {
                            return Poll::Ready(Err(self.failure(ErrorPhase::Binding)));
                        };
                        self.correlation = next;
                    }
                    Ok(None) => return Poll::Pending,
                    Err(_) => return Poll::Ready(Err(self.failure(ErrorPhase::Binding))),
                }
            } else {
                let Some(expires) = now.checked_add_ticks(self.configuration.request_timeout_ticks)
                else {
                    return Poll::Ready(Err(self.failure(ErrorPhase::Binding)));
                };
                let Some(listener) = &self.listener else {
                    return Poll::Ready(Err(crate::producer::producer_unsupported()));
                };
                match listener.accept() {
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        cx.waker().wake_by_ref();
                        return Poll::Pending;
                    }
                    Err(_) => return Poll::Ready(Err(self.failure(ErrorPhase::Binding))),
                    Ok((stream, _)) => {
                        if stream.set_nonblocking(true).is_err() {
                            return Poll::Ready(Err(self.failure(ErrorPhase::Binding)));
                        }
                        let Some(next) = self.correlation.checked_add(1) else {
                            return Poll::Ready(Err(self.failure(ErrorPhase::Binding)));
                        };
                        self.correlation = next;
                        self.request_deadline = Deadline::at(expires);
                        self.connection = Some(NativeConnection::from_programs_secured(
                            stream,
                            self.configuration
                                .mappings
                                .iter()
                                .map(|(_, p)| p.clone())
                                .collect(),
                            self.configuration.security.as_ref().map(|s| s.tls.clone()),
                        ));
                    }
                }
            }
        }
        let connection = self.connection.as_mut().unwrap();
        match connection.poll(cx) {
            Poll::Ready(_) => {
                // Unsupported/malformed/disconnected input never escapes as a
                // semantic candidate. Disposing it leaves the listener usable.
                self.finish_exchange();
                Poll::Pending
            }
            Poll::Pending => {
                let Some((index, input)) = connection.take_request() else {
                    return Poll::Pending;
                };
                self.accepted_mapping = Some(index);
                let (target, program) = &self.configuration.mappings[index];
                Poll::Ready(Ok(FiniteIngress {
                    candidates: vec![FiniteCandidate {
                        instance: self.configuration.instance,
                        target: target.clone(),
                        operation: program.instructions.operation,
                    }],
                    input,
                    reply: HttpFiniteReply {
                        correlation: self.correlation,
                        mapping: index,
                        issuer: Arc::downgrade(&self.issuer),
                        credentials: connection.take_credentials(),
                        authentication: program.instructions.authentication,
                    },
                }))
            }
        }
    }

    fn poll_send(
        &mut self,
        cx: &mut Context<'_>,
        reply: &RawFiniteReply<Self::Reply>,
    ) -> Poll<CoreResult<()>> {
        if !self.owns_reply(&reply.ingress.reply) {
            return Poll::Ready(Err(crate::producer::producer_unsupported()));
        }
        let Some(connection) = self.connection.as_mut() else {
            return Poll::Ready(Err(crate::producer::producer_unsupported()));
        };
        if let Err(error) = connection.reply(reply.result.as_ref()) {
            return Poll::Ready(Err(error));
        }
        match connection.poll(cx) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(Ok(())) => {
                self.finish_exchange();
                Poll::Ready(Ok(()))
            }
            Poll::Ready(Err(_)) => Poll::Ready(Err(self.native_error(ErrorPhase::Binding))),
        }
    }

    fn poll_retire_reply(
        &mut self,
        _: &mut Context<'_>,
        reply: &RawFiniteReply<Self::Reply>,
        _: &CoreError,
    ) -> Poll<Result<FiniteDelivery, ReplyRetirementError>> {
        if !self.owns_reply(&reply.ingress.reply) {
            return Poll::Ready(Err(ReplyRetirementError::Member(
                crate::producer::producer_unsupported(),
            )));
        }
        let delivery = self.abort_delivery();
        self.finish_exchange();
        Poll::Ready(Ok(delivery))
    }

    fn poll_close(
        &mut self,
        _: &mut Context<'_>,
        _: Option<&FiniteIngress<Self::Reply>>,
        _: Option<&RawFiniteReply<Self::Reply>>,
        _: Option<&CoreError>,
    ) -> Poll<CoreResult<FiniteDelivery>> {
        let delivery = self.abort_delivery();
        self.closed = true;
        // Abort is this native facet's retirement policy; no refusal is claimed
        // delivered and a partial write is never reported as NotDelivered.
        drop(self.connection.take());
        self.accepted_mapping = None;
        self.request_deadline = Deadline::NONE;
        self.release_shared();
        drop(self.listener.take());
        Poll::Ready(Ok(delivery))
    }
}

impl HttpFiniteBinding {
    fn owns_reply(&self, reply: &HttpFiniteReply) -> bool {
        !self.closed
            && reply.issuer.as_ptr() == Arc::as_ptr(&self.issuer)
            && reply.correlation == self.correlation
            && self.accepted_mapping == Some(reply.mapping)
    }
    fn abort_delivery(&self) -> FiniteDelivery {
        if self.connection.as_ref().is_some_and(|c| c.write_started()) {
            FiniteDelivery::Unknown
        } else {
            FiniteDelivery::NotDelivered
        }
    }
    fn finish_exchange(&mut self) {
        drop(self.connection.take());
        self.accepted_mapping = None;
        self.request_deadline = Deadline::NONE;
        if let Some(lease) = self.shared_lease {
            self.configuration.listener.as_ref().unwrap().finish(lease);
        }
    }
    fn release_shared(&mut self) {
        if let Some(lease) = self.shared_lease.take() {
            self.configuration.listener.as_ref().unwrap().release(lease);
        }
    }
    fn program_for(&self, candidate: &FiniteCandidate) -> CoreResult<&HttpProducerProgram> {
        let (target, program) = self
            .accepted_mapping
            .and_then(|i| self.configuration.mappings.get(i))
            .ok_or_else(crate::producer::producer_unsupported)?;
        if candidate.instance != self.configuration.instance
            || &candidate.target != target
            || candidate.operation != program.instructions.operation
        {
            return Err(crate::producer::producer_unsupported());
        }
        Ok(program)
    }
}
impl FiniteValidator for HttpFiniteBinding {
    fn response_contract(
        &self,
        candidate: &FiniteCandidate,
    ) -> CoreResult<Option<&clinkz_wot_core::execution::responses::FiniteResponses>> {
        Ok(Some(
            &self.program_for(candidate)?.instructions.response_contract,
        ))
    }
    fn additional_validation_work(&self) -> u64 {
        let structured = self.configuration.mappings.iter().any(|(_, p)| {
            p.instructions.response_contract.iter().any(|r| matches!(&r.data, clinkz_wot_core::execution::responses::ResponseData::Value(s) if !s.is_type_only()))
                || !p.instructions.value_schema.is_type_only()
                || p.instructions.property_map
                    .as_ref()
                    .is_some_and(|s| s.members().iter().any(|m| !m.schema.is_type_only()))
        });
        let extra = if structured { 4096 * 80 } else { 0 };
        if self
            .configuration
            .mappings
            .iter()
            .any(|(_, p)| p.instructions.operation == Operation::ReadMultipleProperties)
        {
            4096 * 120 + extra
        } else if self
            .configuration
            .mappings
            .iter()
            .any(|(_, p)| p.instructions.property_map.is_some())
        {
            4096 * 40 + extra
        } else {
            extra
        }
    }
    fn validate_input(
        &self,
        candidate: &FiniteCandidate,
        input: &InteractionInput,
    ) -> CoreResult<()> {
        let program = self.program_for(candidate)?;
        if let Some(payload) = input.data.as_ref() {
            crate::responses::check_finite_body(&payload.body)?;
        }
        match (program.instructions.operation, input.data.as_ref()) {
            (Operation::ReadProperty | Operation::ReadAllProperties, None) => Ok(()),
            (Operation::ReadMultipleProperties, Some(payload)) => {
                crate::producer_validation::decode_property_selection(
                    program
                        .instructions
                        .property_map
                        .as_ref()
                        .ok_or_else(crate::producer::producer_unsupported)?,
                    payload,
                )
                .map(|_| ())
            }
            (Operation::WriteMultipleProperties, Some(payload)) => {
                crate::producer_validation::validate_property_write_map(
                    program
                        .instructions
                        .property_map
                        .as_ref()
                        .ok_or_else(crate::producer::producer_unsupported)?,
                    payload,
                )
                .map(|_| ())
            }
            (Operation::WriteAllProperties, Some(payload)) => {
                crate::producer_validation::validate_property_map(
                    program
                        .instructions
                        .property_map
                        .as_ref()
                        .ok_or_else(crate::producer::producer_unsupported)?,
                    payload,
                )
            }
            (Operation::WriteProperty, Some(payload)) => {
                crate::producer_validation::validate_payload(
                    &program.instructions.value_schema,
                    payload,
                )
            }
            _ => Err(CoreError::Validation(ErrorContext::new(
                ErrorPhase::Validate,
                RetryClass::Never,
            ))),
        }
    }
    fn validate_output(
        &self,
        candidate: &FiniteCandidate,
        input: &InteractionInput,
        output: &InteractionOutput,
    ) -> CoreResult<()> {
        let program = self.program_for(candidate)?;
        match program.instructions.operation {
            Operation::ReadMultipleProperties => {
                // This facet still admits only the ordinary primary result.
                // A valid selected map cannot certify its status or branch.
                if !raw_finite_property_shape(program.instructions.operation, output) {
                    return Err(CoreError::Validation(ErrorContext::new(
                        ErrorPhase::Validate,
                        RetryClass::Never,
                    )));
                }
                let schema = program
                    .instructions
                    .property_map
                    .as_ref()
                    .ok_or_else(crate::producer::producer_unsupported)?;
                let input = input
                    .data
                    .as_ref()
                    .ok_or_else(crate::producer::producer_unsupported)?;
                let output = output
                    .data()
                    .ok_or_else(crate::producer::producer_unsupported)?;
                crate::responses::check_finite_body(&input.body)?;
                crate::responses::check_finite_body(&output.body)?;
                let selected =
                    crate::producer_validation::decode_property_selection(schema, input)?;
                crate::producer_validation::validate_selected_property_map(schema, selected, output)
            }
            Operation::ReadProperty | Operation::WriteProperty | Operation::ReadAllProperties => {
                program.validate(output)
            }
            Operation::WriteAllProperties | Operation::WriteMultipleProperties
                if raw_finite_property_shape(program.instructions.operation, output)
                    && output.metadata().property_write_report().is_none() =>
            {
                Ok(())
            }
            _ => Err(CoreError::Validation(ErrorContext::new(
                ErrorPhase::Validate,
                RetryClass::Never,
            ))),
        }
    }
}
