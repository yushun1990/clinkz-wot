//! A direct Host pairing for continuing Actions with explicit Query and
//! Cancel. The native continuation stays in the issuing Binding.
use super::*;
use crate::Operation;
use core::ops::RangeInclusive;
use std::sync::MutexGuard;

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

    fn observe(&self, response: ActionResponse) -> CoreResult<()>;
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

    /// After queueing, selecting the original correlation and confining
    /// the actual audience. Hold only over a nonblocking native handoff.
    pub fn authorize_send(&self) -> CoreResult<ActionSend<'_>> {
        let state = self.state.lock().unwrap();
        state.check_open(self.operation)?;
        Ok(ActionSend {
            _permit: self.authority.authorize_send()?,
            state,
            sent: self.sent,
            cancel: self.operation == Operation::CancelAction,
        })
    }
}

pub struct ActionSend<'a> {
    _permit: SendPermit<'a>,
    state: MutexGuard<'a, InvocationState>,
    sent: &'a AtomicBool,
    cancel: bool,
}

impl ActionSend<'_> {
    pub fn mark_effect(&mut self) {
        self.sent.store(true, Ordering::Release);
        self.state.cancel_submitted |= self.cancel;
    }
}

pub type ActionFuture<'a, T> = Pin<Box<dyn Future<Output = CoreResult<T>> + Send + 'a>>;

/// One issued receipt with private correlation and both controls. The
/// continuation is inert between calls. Each call owns its native exchange.
/// Dropping a future withdraws local interest only. Release synchronously or
/// leave a driven owner with the exchange and its ActionRetirement.
pub trait NativeInvocation: Send + Sync {
    fn query<'a>(
        &'a self,
        call: &'a ActionCall<'_>,
    ) -> CoreResult<ActionFuture<'a, ActionResponse>>;
    fn cancel<'a>(
        &'a self,
        call: &'a ActionCall<'_>,
    ) -> CoreResult<ActionFuture<'a, ActionResponse>>;
}

pub type Continuation = Arc<dyn NativeInvocation>;

/// One native assignment covers all three Forms on the same continuing job.
/// Qualify the actual worker's data, destinations, readiness, independent
/// progress and retirement together. Refuse if Query can strand Cancel,
/// including through shared loans, exclusive continuations or other starts.
/// This deployment requires that its control facilities can operate while
/// independent Read loans are held. A successful mutable pairing returns
/// the stamp covering the complete assignment.
pub trait NativeAction: Send + Sync + 'static {
    type Worker: Send + Sync + 'static;

    fn qualify(&self, worker: &Self::Worker) -> CoreResult<Option<WorkerStamp>>;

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
pub struct PreparedAction(Box<AttachAction>);

impl PreparedAction {
    pub fn new<P: NativeAction>(provider: ProviderId, entry: P, data: ActionData) -> Self {
        let entry = Arc::new(entry);
        Self(Box::new(move |workers| {
            let worker = workers
                .worker(provider)?
                .downcast::<P::Worker>()
                .map_err(|_| incompatible())?;
            let stamp = entry.qualify(&worker)?;
            let entry = entry.clone();
            Ok(AssignedAction {
                data: data.clone(),
                stamp,
                invoke: Box::new(move |call, input| {
                    entry.clone().invoke(worker.clone(), call, input)
                }),
            })
        }))
    }

    pub fn qualify(&self, workers: &ConsumerWorkers) -> CoreResult<AssignedAction> {
        (self.0)(workers)
    }
}
