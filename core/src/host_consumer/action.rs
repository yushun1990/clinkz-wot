//! A direct Host pairing for continuing Actions with explicit Query and
//! Cancel. The native continuation stays in the issuing Binding.
use super::*;
use crate::Operation;
use core::ops::RangeInclusive;

/// Positive qualification of this Host convention by compiler and worker.
/// Fixed explicit targets, one irreversible submission per exchange, overlapping
/// controls, ACK bars repeat Cancel only. Terminal evidence fences all sends.
/// Only an open job with a known terminal value permits local Query. Pending
/// never reopens it. Distinct authoritative terminal outcomes have no precedence.
/// Bindings must reject conventions that do not implement these rules.
pub struct ExplicitControls<T>(pub T);

/// The Binding recognized completion but cannot present its output as i64.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidOutput;

/// This Host entry presents exact, finite integer intervals in both directions.
/// Only admit a schema when the entire declared domain fits.
#[derive(Clone)]
pub struct ActionData {
    pub input: RangeInclusive<i64>,
    pub output: RangeInclusive<i64>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum ActionResponse {
    Pending,
    Completed(i64),
    Failed,
    CancelAcknowledged,
    Cancelled,
}

impl fmt::Debug for ActionResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Pending => "Pending",
            Self::Completed(_) => "Completed",
            Self::Failed => "Failed",
            Self::CancelAcknowledged => "CancelAcknowledged",
            Self::Cancelled => "Cancelled",
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Terminal {
    Known(ActionResponse),
    InvalidOutput,
    Conflicting,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct InvocationState {
    pub closed: bool,
    pub cancel_submitted: bool,
    pub cancel_acknowledged: bool,
    pub terminal: Option<Terminal>,
}

impl InvocationState {
    pub fn check_open(&self, operation: Operation) -> CoreResult<()> {
        if self.closed {
            Err(CoreError::Cancelled(context(
                ErrorPhase::Handler,
                "Invocation closed locally",
            )))
        } else if self.terminal.is_some() {
            Err(CoreError::Lifecycle(context(
                ErrorPhase::Handler,
                "Invocation already terminal",
            )))
        } else if operation == Operation::CancelAction && self.cancel_acknowledged {
            Err(CoreError::Lifecycle(context(
                ErrorPhase::Handler,
                "Cancel already acknowledged",
            )))
        } else {
            Ok(())
        }
    }
}

/// A Binding whose native access can outlive the future must retain this
/// original participation before acquiring such work. Keep it through last
/// access, including abandoned waits, failed close attempts and late replies.
/// It carries no send capability. Report a mapped control response as soon
/// as it is known, even when disposal or delivery must wait.
pub trait ActionRetirement: Send + Sync {
    /// Publish the original continuing right if the Invoke receipt becomes
    /// known before or after the initiating waiter settles. A returned
    /// continuation must be this same receipt and must not retain this owner.
    fn accepted(&self, continuation: Continuation) -> CoreResult<()>;

    /// Publish only correlated, authoritative evidence after native duplicate
    /// and ordering checks. First observation supplies the control response.
    /// Later observations still inform the original job, even after settlement.
    fn observe(&self, response: Result<ActionResponse, InvalidOutput>) -> CoreResult<()>;
}

/// The borrowed send authority ends with the exchange future. The owned
/// retirement handle can instead travel with a native callback.
pub struct ActionCall<'a> {
    authority: CallAuthority<'a>,
    state: &'a Mutex<InvocationState>,
    sent: &'a AtomicBool,
    operation: Operation,
    retirement: Arc<dyn ActionRetirement>,
}

impl<'a> ActionCall<'a> {
    pub fn new(
        authority: CallAuthority<'a>,
        state: &'a Mutex<InvocationState>,
        sent: &'a AtomicBool,
        operation: Operation,
        retirement: Arc<dyn ActionRetirement>,
    ) -> Self {
        Self {
            authority,
            state,
            sent,
            operation,
            retirement,
        }
    }

    pub fn principal(&self) -> Option<&crate::security::Principal> {
        self.authority.principal
    }

    pub fn retirement(&self) -> Arc<dyn ActionRetirement> {
        self.retirement.clone()
    }

    /// Recheck the installed Invoke tuple before acquiring or waiting for
    /// native capacity. This grants no effect right. Existing controls use
    /// their receipt's own dependencies instead.
    pub fn check_assignment(&self) -> CoreResult<()> {
        if let Some(stamp) = self.authority.stamp {
            drop(stamp.pin()?);
        }
        Ok(())
    }

    /// Only the qualified, bounded primitive runs inside this critical section.
    /// Finish queueing, SDK calls, callback custody and audience selection
    /// before entry. No permit escapes to a callback, even in this poll.
    pub fn submit(&self, primitive: &mut impl NonReentrantSend) -> CoreResult<bool> {
        let mut state = self.state.lock().unwrap();
        state.check_open(self.operation)?;
        if self.sent.load(Ordering::Acquire) {
            return Err(CoreError::Lifecycle(context(
                ErrorPhase::Binding,
                "Already submitted",
            )));
        }
        let _permit = self.authority.authorize_send()?;
        if !primitive.try_send()? {
            return Ok(false);
        }
        state.cancel_submitted |= self.operation == Operation::CancelAction;
        self.sent.store(true, Ordering::Release);
        Ok(true)
    }
}

/// A single bounded nonblocking operation, e.g. a connected datagram syscall.
/// No callbacks, SDK entry, waiting, shared lock acquisition or reentry.
/// True means irreversible handoff. False (would block) and errors leave
/// nothing submitted. Retry through ActionCall after releasing all pins.
/// Decline workers that cannot isolate this primitive from inline callbacks.
pub trait NonReentrantSend {
    fn try_send(&mut self) -> CoreResult<bool>;
}

pub type ActionFuture<'a, T> = Pin<Box<dyn Future<Output = CoreResult<T>> + Send + 'a>>;

/// One issued receipt with private correlation and both controls. The
/// continuation is inert between calls. Each call owns its native exchange.
/// Retain original correlation and guard shared and operation-specific
/// dependencies through each submit attempt. Report through observe before
/// returning success, including when completion runs inline after submit.
/// Dropping a future withdraws local interest only. Release synchronously or
/// leave a driven owner with the exchange and its ActionRetirement.
pub trait NativeInvocation: Send + Sync {
    fn query<'a>(&'a self, call: &'a ActionCall<'_>) -> CoreResult<ActionFuture<'a, ()>>;
    fn cancel<'a>(&'a self, call: &'a ActionCall<'_>) -> CoreResult<ActionFuture<'a, ()>>;
}

pub type Continuation = Arc<dyn NativeInvocation>;

/// One native assignment covers all three Forms on the same continuing job.
/// Qualify the actual worker's data, destinations, readiness, independent
/// progress and retirement together. Refuse if Query can strand Cancel,
/// including through shared loans, exclusive continuations or other starts.
/// The stamp covers the whole tuple through publication and new Invoke.
/// The deployment assembler separately qualifies coexistence with Read.
pub trait NativeAction: Send + Sync + 'static {
    type Worker: Send + Sync + 'static;

    fn qualify(&self, worker: &Self::Worker) -> CoreResult<ExplicitControls<Option<WorkerStamp>>>;

    fn invoke<'a>(
        self: Arc<Self>,
        worker: Arc<Self::Worker>,
        call: &'a ActionCall<'_>,
        input: i64,
    ) -> CoreResult<ActionFuture<'a, Continuation>>;
}

type Invoke = dyn for<'a> Fn(&'a ActionCall<'_>, i64) -> CoreResult<ActionFuture<'a, Continuation>>
    + Send
    + Sync;

pub struct AssignedAction {
    pub data: ActionData,
    pub stamp: Option<WorkerStamp>,
    invoke: Box<Invoke>,
}

impl AssignedAction {
    pub fn pin(&self) -> CoreResult<Option<RwLockReadGuard<'_, u64>>> {
        self.stamp.as_ref().map(WorkerStamp::pin).transpose()
    }

    pub fn invoke<'a>(
        &'a self,
        call: &'a ActionCall<'_>,
        input: i64,
    ) -> CoreResult<ActionFuture<'a, Continuation>> {
        (self.invoke)(call, input)
    }
}

type AttachAction = dyn Fn(&ConsumerWorkers) -> CoreResult<AssignedAction> + Send + Sync;
pub struct PreparedAction {
    pub(super) provider: ProviderId,
    pub(super) program: core::any::TypeId,
    attach: Box<AttachAction>,
}

impl PreparedAction {
    pub fn new<P: NativeAction>(
        provider: ProviderId,
        ExplicitControls(entry): ExplicitControls<P>,
        data: ActionData,
    ) -> Self {
        let entry = Arc::new(entry);
        Self {
            provider,
            program: core::any::TypeId::of::<P>(),
            attach: Box::new(move |workers| {
                let worker = workers
                    .worker(provider)?
                    .downcast::<P::Worker>()
                    .map_err(|_| incompatible())?;
                let ExplicitControls(stamp) = entry.qualify(&worker)?;
                let entry = entry.clone();
                Ok(AssignedAction {
                    data: data.clone(),
                    stamp,
                    invoke: Box::new(move |call, input| {
                        entry.clone().invoke(worker.clone(), call, input)
                    }),
                })
            }),
        }
    }

    pub fn qualify(&self, workers: &ConsumerWorkers) -> CoreResult<AssignedAction> {
        (self.attach)(workers)
    }
}
