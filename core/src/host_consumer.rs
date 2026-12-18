//! Source-free Host Consumer assignments, publication dependencies and
//! authority. Each operation supplies its own native handoff and lifetime.
pub mod action;
use crate::{
    CoreError, CoreResult, ErrorContext, ErrorPhase, InteractionStatus, ResponseSelection,
    RetryClass, SecurityFailureReason, artifact::try_box,
};
use action::PreparedAction;
use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};
use core::{
    any::{Any, TypeId},
    fmt,
    future::Future,
    pin::Pin,
};
use std::{
    sync::{
        Mutex, RwLock, RwLockReadGuard, TryLockError,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

pub const MAX_PROVIDERS: usize = 16;
pub const MAX_ACTIONS: usize = 64;
pub const MAX_PROPERTIES: usize = 64;
pub const MAX_NAME_BYTES: usize = 512;

/// Deployment-local name of one compiler/worker pairing.
pub type ProviderId = &'static str;
pub type ReadFuture<'a> = Pin<Box<dyn Future<Output = CoreResult<ReadValue>> + Send + 'a>>;

/// The facts the Servient needs to settle one classified branch. The
/// Binding's compiled entry owns any rules needed to validate its value.
pub struct ReadResponse {
    pub content_type: Box<str>,
    pub success: bool,
}

/// Primary and ordered additional responses copied from the selected Form.
pub struct ReadResponses(Vec<ReadResponse>);

impl ReadResponses {
    pub fn new<'a>(
        primary_media: &'a str,
        additional: impl IntoIterator<Item = (&'a str, bool)>,
    ) -> CoreResult<Self> {
        let mut responses = Vec::new();
        for (media, success) in core::iter::once((primary_media, true)).chain(additional) {
            if responses.len() > usize::from(u16::MAX) + 1 {
                return Err(CoreError::Validation(context(
                    ErrorPhase::Prepare,
                    "Response index exceeds the Host Read representation",
                )));
            }
            let unavailable = |_| {
                pressure(
                    ErrorPhase::Prepare,
                    "Read response metadata backing unavailable",
                )
            };
            responses.try_reserve(1).map_err(unavailable)?;
            let mut content_type = String::new();
            content_type
                .try_reserve_exact(media.len())
                .map_err(unavailable)?;
            content_type.push_str(media);
            responses.push(ReadResponse {
                content_type: content_type.into_boxed_str(),
                success,
            });
        }
        Ok(Self(responses))
    }

    pub fn get(&self, branch: ResponseSelection) -> Option<&ReadResponse> {
        self.0.get(match branch {
            ResponseSelection::Primary => 0,
            ResponseSelection::Additional(index) => usize::from(index) + 1,
        })
    }
}

/// A checked, complete value. A Binding may transfer the original native
/// backing instead of copying its bytes. Dropping a loan releases it there.
pub struct ReadValue {
    body: ReadBody,
    media: &'static str,
}

enum ReadBody {
    Owned(Vec<u8>),
    Loan(Box<dyn AsRef<[u8]> + Send + Sync>),
}

impl ReadValue {
    pub fn owned(body: Vec<u8>, media: &'static str) -> Self {
        Self {
            body: ReadBody::Owned(body),
            media,
        }
    }

    pub fn loan(body: Box<dyn AsRef<[u8]> + Send + Sync>, media: &'static str) -> Self {
        Self {
            body: ReadBody::Loan(body),
            media,
        }
    }

    pub fn body(&self) -> &[u8] {
        match &self.body {
            ReadBody::Owned(bytes) => bytes,
            ReadBody::Loan(loan) => loan.as_ref().as_ref(),
        }
    }

    pub fn media(&self) -> &'static str {
        self.media
    }
}

impl fmt::Debug for ReadValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReadValue").finish_non_exhaustive()
    }
}

/// Optional revocable worker compatibility. Hold a stamp while qualifying
/// dependent facilities. Changes must take the exclusive guard before changing
/// those facilities. Immutable pairings need no stamp.
#[derive(Clone, Default)]
pub struct WorkerReadiness(Arc<RwLock<u64>>);

impl WorkerReadiness {
    pub fn check<T>(&self, check: impl FnOnce() -> CoreResult<T>) -> CoreResult<(T, WorkerStamp)> {
        let revision = self
            .0
            .try_read()
            .map_err(|_| pressure(ErrorPhase::Readiness, "Consumer worker update in progress"))?;
        Ok((
            check()?,
            WorkerStamp {
                owner: self.clone(),
                revision: *revision,
            },
        ))
    }

    /// Advance the compatibility generation even if the update fails. Never
    /// wait for a commit or an in-flight native send to release its pin.
    pub fn change<T>(&self, change: impl FnOnce() -> T) -> CoreResult<T> {
        let mut revision = self
            .0
            .try_write()
            .map_err(|_| pressure(ErrorPhase::Readiness, "Consumer worker is pinned"))?;
        *revision = revision.checked_add(1).ok_or_else(incompatible)?;
        Ok(change())
    }
}

pub struct WorkerStamp {
    owner: WorkerReadiness,
    revision: u64,
}

impl WorkerStamp {
    /// Passive pin for the local commit, or for the last reversible effect
    /// handoff. The caller does not run any qualification while holding it.
    pub fn pin(&self) -> CoreResult<RwLockReadGuard<'_, u64>> {
        let guard = self.owner.0.try_read().map_err(|error| match error {
            TryLockError::WouldBlock => {
                pressure(ErrorPhase::Readiness, "Consumer worker update in progress")
            }
            TryLockError::Poisoned(_) => incompatible(),
        })?;
        if *guard == self.revision {
            Ok(guard)
        } else {
            Err(incompatible())
        }
    }
}

/// A completed native entry owns its checked interpretation of the selected
/// Form, including the data rules for every response. Effect-free qualification checks
/// that the actual worker can implement that entry's decoding, progress,
/// representation and overlapping loans. It must not reserve call capacity.
/// An error carries no outstanding obligations. A successful mutable pairing
/// returns its original readiness stamp.
pub trait NativePropertyRead: Send + Sync + 'static {
    type Worker: Send + Sync + 'static;

    fn qualify(&self, worker: &Self::Worker) -> CoreResult<Option<WorkerStamp>>;

    /// Decode and validate against the selected branch before returning a
    /// value. Record classifiable evidence before fallible body processing.
    /// Hold an effect permit across each irreversible native handoff. Pending
    /// uses the caller's waker. This adapter requires synchronous disposal of
    /// the complete local exchange when the future is dropped, even under
    /// saturation or loss of authority. A facility that retires by later
    /// callback needs a handoff that owns the original identity, evidence and
    /// backing independently of this borrowed call and its settlement slot.
    fn read<'a>(
        &'a self,
        worker: &'a Self::Worker,
        call: &'a ReadCall<'_>,
    ) -> CoreResult<ReadFuture<'a>>;
}

/// Actual facilities are supplied independently of lowering. Heterogeneous
/// worker lookup and the typed downcast happen once, at installation.
#[derive(Default)]
pub struct ConsumerWorkers {
    workers: Vec<(ProviderId, Arc<dyn Any + Send + Sync>)>,
    mixed: Option<MixedPair>,
}

/// One deployment-specific construction for this increment. Match both
/// program types as well as the actual workers (an adapter can reuse a
/// worker type while introducing a new resource dependency).
struct MixedPair {
    read: TypeId,
    action: TypeId,
    check: Box<dyn Fn(&dyn Any, &dyn Any) -> CoreResult<()> + Send + Sync>,
}

impl ConsumerWorkers {
    /// The trusted deployment assembler must establish structural coexistence
    /// for these exact implementations, including retained loans and progress.
    /// Only immutable separation is supported. No mutable sharing or reliance
    /// on present availability. Individual readiness is pinned through commit.
    pub fn pair<R: NativePropertyRead, A: action::NativeAction>(
        &mut self,
        check: fn(&R::Worker, &A::Worker) -> CoreResult<()>,
    ) {
        self.mixed = Some(MixedPair {
            read: TypeId::of::<R>(),
            action: TypeId::of::<A>(),
            check: Box::new(move |read, action| {
                check(
                    read.downcast_ref().ok_or_else(incompatible)?,
                    action.downcast_ref().ok_or_else(incompatible)?,
                )
            }),
        });
    }

    pub fn qualify_pair(&self, read: &PreparedRead, action: &PreparedAction) -> CoreResult<()> {
        let pair = self
            .mixed
            .as_ref()
            .filter(|p| p.read == read.program && p.action == action.program)
            .ok_or_else(incompatible)?;
        (pair.check)(
            self.worker(read.provider)?.as_ref(),
            self.worker(action.provider)?.as_ref(),
        )
    }

    fn worker(&self, id: ProviderId) -> CoreResult<Arc<dyn Any + Send + Sync>> {
        self.workers
            .iter()
            .find(|(name, _)| *name == id)
            .map(|(_, worker)| worker.clone())
            .ok_or_else(incompatible)
    }

    pub fn add(&mut self, id: ProviderId, worker: Arc<dyn Any + Send + Sync>) -> CoreResult<()> {
        if id.is_empty()
            || id.len() > MAX_NAME_BYTES
            || self.workers.iter().any(|(key, _)| *key == id)
        {
            return Err(CoreError::Validation(context(
                ErrorPhase::Admission,
                "Invalid or duplicate Consumer worker name",
            )));
        }
        if self.workers.len() == MAX_PROVIDERS {
            return Err(pressure(
                ErrorPhase::Admission,
                "Consumer worker registry is full",
            ));
        }
        self.workers.try_reserve(1).map_err(|_| {
            pressure(
                ErrorPhase::Admission,
                "Consumer worker registry backing unavailable",
            )
        })?;
        self.workers.push((id, worker));
        Ok(())
    }
}

pub struct PreparedRead {
    program: TypeId,
    provider: ProviderId,
    entry: Arc<dyn Attach>,
}

impl PreparedRead {
    /// A trusted author pairs the program with the selected Form's branch
    /// metadata. The program implements and checks those exact data roles.
    pub fn new<P: NativePropertyRead>(
        provider: ProviderId,
        program: P,
        responses: ReadResponses,
    ) -> Self {
        Self {
            provider,
            program: TypeId::of::<P>(),
            entry: Arc::new(Entry { program, responses }),
        }
    }

    pub fn qualify(&self, workers: &ConsumerWorkers) -> CoreResult<AssignedRead> {
        self.entry.clone().attach(workers.worker(self.provider)?)
    }
}

trait Attach: Send + Sync {
    fn attach(self: Arc<Self>, worker: Arc<dyn Any + Send + Sync>) -> CoreResult<AssignedRead>;
}

struct Entry<P> {
    program: P,
    responses: ReadResponses,
}

impl<P: NativePropertyRead> Attach for Entry<P> {
    fn attach(self: Arc<Self>, worker: Arc<dyn Any + Send + Sync>) -> CoreResult<AssignedRead> {
        let worker = worker.downcast::<P::Worker>().map_err(|_| incompatible())?;
        let stamp = self.program.qualify(&worker)?;
        let assignment = try_box(Assignment {
            entry: self,
            worker,
        })
        .map_err(|_| pressure(ErrorPhase::Admission, "Read assignment backing unavailable"))?;
        Ok(AssignedRead { assignment, stamp })
    }
}

struct Assignment<P: NativePropertyRead> {
    entry: Arc<Entry<P>>,
    worker: Arc<P::Worker>,
}

trait Dispatch: Send + Sync {
    fn responses(&self) -> &ReadResponses;
    fn read<'a>(&'a self, call: &'a ReadCall<'_>) -> CoreResult<ReadFuture<'a>>;
}

impl<P: NativePropertyRead> Dispatch for Assignment<P> {
    fn responses(&self) -> &ReadResponses {
        &self.entry.responses
    }

    fn read<'a>(&'a self, call: &'a ReadCall<'_>) -> CoreResult<ReadFuture<'a>> {
        self.entry.program.read(&self.worker, call)
    }
}

pub struct AssignedRead {
    assignment: Box<dyn Dispatch>,
    stamp: Option<WorkerStamp>,
}

impl AssignedRead {
    pub fn pin(&self) -> CoreResult<Option<RwLockReadGuard<'_, u64>>> {
        self.stamp.as_ref().map(WorkerStamp::pin).transpose()
    }

    pub fn stamp(&self) -> Option<&WorkerStamp> {
        self.stamp.as_ref()
    }

    pub fn responses(&self) -> &ReadResponses {
        self.assignment.responses()
    }

    pub fn read<'a>(&'a self, call: &'a ReadCall<'_>) -> CoreResult<ReadFuture<'a>> {
        self.assignment.read(call)
    }
}

/// Closed evidence from the trusted whole-individual preparer (or static
/// author). Installation can share the complete definition, never edit or
/// substitute its members. Per-entry preparation has no admission authority.
#[derive(Clone)]
pub struct ThingDefinition(Arc<Interface>);

struct Interface {
    id: Option<Arc<str>>,
    properties: Vec<(Arc<str>, PreparedRead)>,
    actions: Vec<(Arc<str>, PreparedAction)>,
}

impl ThingDefinition {
    /// The author attests the supplied entries cover the complete individual.
    /// This is the deployment's trusted in-process handoff.
    pub fn from_author(
        id: Option<Arc<str>>,
        mut properties: Vec<(Arc<str>, PreparedRead)>,
        mut actions: Vec<(Arc<str>, PreparedAction)>,
    ) -> CoreResult<Self> {
        fn order<T>(entries: &mut [(Arc<str>, T)]) -> CoreResult<()> {
            if entries.iter().any(|(name, _)| name.len() > MAX_NAME_BYTES) {
                return Err(pressure(
                    ErrorPhase::Prepare,
                    "Affordance name exceeds its bound",
                ));
            }
            entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
            if entries.windows(2).any(|pair| pair[0].0 == pair[1].0) {
                return Err(CoreError::Validation(context(
                    ErrorPhase::Prepare,
                    "Duplicate affordance",
                )));
            }
            Ok(())
        }
        if properties.len() > MAX_PROPERTIES
            || actions.len() > MAX_ACTIONS
            || id.as_ref().is_some_and(|id| id.len() > MAX_NAME_BYTES)
        {
            return Err(pressure(
                ErrorPhase::Prepare,
                "Thing definition exceeds its bounds",
            ));
        }
        order(&mut properties)?;
        order(&mut actions)?;
        Ok(Self(Arc::new(Interface {
            id,
            properties,
            actions,
        })))
    }

    pub fn actions(&self) -> &[(Arc<str>, PreparedAction)] {
        &self.0.actions
    }

    pub fn id(&self) -> Option<&str> {
        self.0.id.as_deref()
    }

    pub fn properties(&self) -> &[(Arc<str>, PreparedRead)] {
        &self.0.properties
    }
}

impl fmt::Debug for ThingDefinition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ThingDefinition").finish_non_exhaustive()
    }
}

/// One locally controlled gate for registration or caller authority. Closing a
/// gate is passive and may refuse while a bounded native send pins it.
pub struct AccessGate {
    open: RwLock<bool>,
    scope_closed: Option<Arc<AtomicBool>>,
}

impl Default for AccessGate {
    fn default() -> Self {
        Self {
            open: RwLock::new(true),
            scope_closed: None,
        }
    }
}

impl AccessGate {
    /// All registrations in a scope share a one-way shutdown fence. A
    /// handoff that already pinned the gate can finish on its original owner.
    pub fn scoped(scope_closed: Arc<AtomicBool>) -> Self {
        Self {
            scope_closed: Some(scope_closed),
            ..Self::default()
        }
    }

    pub fn close(&self) -> CoreResult<()> {
        *self
            .open
            .try_write()
            .map_err(|_| pressure(ErrorPhase::Commit, "Consumer handoff in progress"))? = false;
        Ok(())
    }

    pub fn pin(&self) -> Option<RwLockReadGuard<'_, bool>> {
        let gate = self.open.read().unwrap_or_else(|e| e.into_inner());
        let closed = self
            .scope_closed
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::Acquire));
        (*gate && !closed).then_some(gate)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ReadEvidence {
    /// Native work may have reached the peer.
    pub may_have_effect: bool,
    /// A classified branch is evidence, even if the value cannot be delivered.
    pub response: Option<ResponseSelection>,
}

impl ReadEvidence {
    pub fn status(self, responses: &ReadResponses) -> Option<InteractionStatus> {
        let branch = responses.get(self.response?)?;
        Some(if branch.success {
            InteractionStatus::Ok
        } else {
            InteractionStatus::ApplicationError
        })
    }
}

#[derive(Default)]
struct Observations {
    needs_send: bool,
    evidence: ReadEvidence,
    first_failure: Option<CoreError>,
}

/// One principal can lose permission for further sends while retaining
/// delivery rights. Complete revocation fences both, including lookup.
#[derive(Default)]
pub struct ClientAccess {
    pub active: AccessGate,
    sends_withdrawn_at: RwLock<Option<Instant>>,
    pub disclosure: AccessGate,
}

impl ClientAccess {
    /// Timestamp the first successful withdrawal under the same lock that
    /// excludes submission. A refused attempt or repeat cannot move it.
    pub fn revoke_sends(&self) -> CoreResult<()> {
        self.sends_withdrawn_at
            .try_write()
            .map_err(|_| pressure(ErrorPhase::Commit, "Consumer handoff in progress"))?
            .get_or_insert_with(Instant::now);
        Ok(())
    }

    fn send_gate(&self) -> RwLockReadGuard<'_, Option<Instant>> {
        self.sends_withdrawn_at
            .read()
            .unwrap_or_else(|e| e.into_inner())
    }
}

/// Pins only cover a bounded, reversible-to-irreversible handoff. A Binding
/// confines the actual destination and credential to this caller and entry.
#[derive(Clone, Copy)]
pub struct CallAuthority<'a> {
    pub registration: &'a AccessGate,
    pub access: &'a ClientAccess,
    pub stamp: Option<&'a WorkerStamp>,
    pub principal: Option<&'a crate::security::Principal>,
    pub deadline: Option<Instant>,
}

struct ActivePin<'a> {
    _registration: RwLockReadGuard<'a, bool>,
    _active: RwLockReadGuard<'a, bool>,
}

pub struct AuthorityPin<'a> {
    _current: ActivePin<'a>,
    _permission: RwLockReadGuard<'a, bool>,
}

pub struct SendPermit<'a> {
    _current: ActivePin<'a>,
    _permission: RwLockReadGuard<'a, Option<Instant>>,
    _worker: Option<RwLockReadGuard<'a, u64>>,
}

impl<'a> CallAuthority<'a> {
    pub fn expired(&self) -> bool {
        self.deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
    }

    fn pin_active(&self) -> CoreResult<ActivePin<'a>> {
        Ok(ActivePin {
            _registration: self.registration.pin().ok_or_else(stale)?,
            _active: self.access.active.pin().ok_or_else(denied)?,
        })
    }

    pub fn check_active(&self) -> CoreResult<()> {
        self.pin_active().map(drop)
    }

    // A delayed poll can see several fences together. Compare the deadline
    // against the earliest applicable stop, never against wake order.
    fn check_stop(&self, withdrawn: Option<Instant>, closed: Option<Instant>) -> CoreResult<()> {
        let first = withdrawn.into_iter().chain(closed).min();
        if self
            .deadline
            .is_some_and(|limit| limit <= first.unwrap_or_else(Instant::now))
        {
            return Err(timed_out());
        }
        if let Some(at) = first {
            if withdrawn == Some(at) {
                return Err(denied());
            }
            return Err(CoreError::Cancelled(context(
                ErrorPhase::Handler,
                "Invocation closed locally",
            )));
        }
        Ok(())
    }

    /// Only a wait that still requires a send observes send withdrawal.
    /// Supply the original close instant under the job lock for controls.
    pub fn check_wait(&self, needs_send: bool, closed: Option<Instant>) -> CoreResult<()> {
        if needs_send {
            self.check_stop(*self.access.send_gate(), closed)
        } else {
            self.check_stop(None, closed)
        }
    }

    pub fn disclose(&self) -> CoreResult<AuthorityPin<'a>> {
        Ok(AuthorityPin {
            _current: self.pin_active()?,
            _permission: self.access.disclosure.pin().ok_or_else(denied)?,
        })
    }

    pub fn authorize_send(&self) -> CoreResult<SendPermit<'a>> {
        let current = self.pin_active()?;
        let sends = self.access.send_gate();
        if sends.is_some() {
            self.check_stop(*sends, None)?;
        }
        let permit = SendPermit {
            _current: current,
            _permission: sends,
            _worker: self.stamp.map(WorkerStamp::pin).transpose()?,
        };
        if self.expired() {
            return Err(timed_out());
        }
        Ok(permit)
    }
}

/// Only Read needs the selected response branch and the borrowed exchange.
pub struct ReadCall<'a> {
    authority: CallAuthority<'a>,
    observations: Mutex<Observations>,
}

impl<'a> ReadCall<'a> {
    pub fn new(authority: CallAuthority<'a>) -> Self {
        Self {
            authority,
            observations: Mutex::default(),
        }
    }

    pub fn principal(&self) -> Option<&crate::security::Principal> {
        self.authority.principal
    }

    /// Declare send dependence and pin this attempt. For a reversible
    /// queue, check and release the permit before parking and authorize
    /// again at the actual handoff. A purely local lookup skips this step.
    /// Never hold the permit across a yield.
    pub fn authorize_send(&self) -> CoreResult<ReadSend<'_>> {
        let permit = self
            .authority
            .authorize_send()
            .inspect_err(|e| self.fail(e.clone()))?;
        self.observations.lock().unwrap().needs_send = true;
        Ok(ReadSend {
            call: self,
            _permit: permit,
        })
    }

    /// Independent of effect evidence. A partial write still needs a
    /// send, while a local lookup may never issue one.
    pub fn needs_send(&self) -> bool {
        self.observations.lock().unwrap().needs_send
    }

    pub fn observe_response(&self, branch: ResponseSelection) {
        let mut state = self.observations.lock().unwrap();
        state.needs_send = false;
        state.evidence.response.get_or_insert(branch);
    }

    pub fn fail(&self, error: CoreError) {
        self.observations
            .lock()
            .unwrap()
            .first_failure
            .get_or_insert(error);
    }

    pub fn observed(&self) -> (ReadEvidence, Option<CoreError>) {
        let state = self.observations.lock().unwrap();
        (state.evidence, state.first_failure.clone())
    }
}

pub struct ReadSend<'a> {
    call: &'a ReadCall<'a>,
    _permit: SendPermit<'a>,
}

impl ReadSend<'_> {
    /// Mark a complete submission. Subsequent waits need only delivery rights.
    pub fn mark_effect(&self) {
        let mut state = self.call.observations.lock().unwrap();
        state.evidence.may_have_effect = true;
        state.needs_send = false;
    }

    /// Preserve irreversible bytes while the rest is still send-dependent.
    pub fn mark_partial_effect(&self) {
        let mut state = self.call.observations.lock().unwrap();
        state.evidence.may_have_effect = true;
        state.needs_send = true;
    }
}

pub fn context(phase: ErrorPhase, reason: &str) -> ErrorContext {
    ErrorContext::new(phase, RetryClass::Never).with_redacted_cause(0, reason)
}

pub fn pressure(phase: ErrorPhase, reason: &str) -> CoreError {
    CoreError::Backpressure(
        ErrorContext::new(phase, RetryClass::Safe).with_redacted_cause(0, reason),
    )
}

fn incompatible() -> CoreError {
    CoreError::UnsupportedOperation(context(
        ErrorPhase::Readiness,
        "Incompatible Consumer worker",
    ))
}

pub fn stale() -> CoreError {
    CoreError::StaleHandle(context(
        ErrorPhase::Delivery,
        "Thing registration is no longer current",
    ))
}

pub fn timed_out() -> CoreError {
    CoreError::TimedOut(context(ErrorPhase::Binding, "Consumer deadline expired"))
}

pub fn denied() -> CoreError {
    CoreError::Security {
        reason: SecurityFailureReason::AuthorizationDenied,
        context: context(ErrorPhase::Delivery, "Consumer access was withdrawn"),
    }
}
