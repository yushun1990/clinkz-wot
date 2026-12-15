//! An invocation owns the receipt and continuing right. An exchange owns
//! just one Invoke, Query or Cancel disposition and any late observations.
use super::*;
pub use clinkz_wot_core::host_consumer::action::{ActionResponse, InvocationState, Terminal};
use clinkz_wot_core::{
    Operation::{self, CancelAction, InvokeAction, QueryAction},
    host_consumer::action::{ActionCall, ActionRetirement, Continuation, InvalidOutput},
};
use std::sync::OnceLock;

#[derive(Clone)]
pub struct InvocationId {
    registration: RegistrationId,
    identity: Arc<()>,
}

impl InvocationId {
    pub fn registration(&self) -> &RegistrationId {
        &self.registration
    }
}

impl PartialEq for InvocationId {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.identity, &other.identity)
    }
}
impl Eq for InvocationId {}

impl fmt::Debug for InvocationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InvocationId").finish_non_exhaustive()
    }
}

struct Original {
    id: InvocationId,
    client: ConsumerClient,
    index: usize,
    continuation: OnceLock<Continuation>,
    state: Mutex<InvocationState>,
    // Set under state so delayed wakes can order close against each deadline.
    closed_at: OnceLock<Instant>,
    changed: watch::Sender<()>,
    _slot: Slot,
    // Release the continuation and slot before the registration can drain.
    registration: Arc<Registration>,
}

impl Original {
    fn action(&self) -> &AssignedAction {
        &self.registration.actions[self.index].assignment
    }

    fn authority(&self, deadline: Option<Instant>) -> CallAuthority<'_> {
        self.client.authority(&self.registration, None, deadline)
    }

    fn interest(&self) -> Interest {
        Interest::new(&self.registration, &self.client)
    }
}

/// The public job is the receipt of an accepted continuing invocation.
/// Dropping it releases interest. No remote request is implicit.
pub struct Invocation(Arc<Exchange>);

impl fmt::Debug for Invocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Invocation")
            .field("id", self.id())
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActionEvidence {
    pub operation: Operation,
    pub submitted: bool,
    pub accepted: bool,
    pub response: Option<ActionResponse>,
    pub invalid_output: bool,
}

struct Exchange {
    operation: Operation,
    sent: AtomicBool,
    response: OnceLock<Result<ActionResponse, InvalidOutput>>,
    settlement: OnceLock<CoreResult<()>>,
    _control: Option<Slot>,
    original: Arc<Original>,
}

impl Exchange {
    fn new(original: Arc<Original>, operation: Operation, slot: Option<Slot>) -> Arc<Self> {
        Arc::new(Self {
            operation,
            sent: AtomicBool::new(false),
            response: OnceLock::new(),
            settlement: OnceLock::new(),
            _control: slot,
            original,
        })
    }

    fn call(self: &Arc<Self>, deadline: Option<Instant>) -> ActionCall<'_> {
        let mut authority = self.original.authority(deadline);
        // Only new Invoke depends on all three capabilities. The native
        // receipt guards the original shared and selected control facilities.
        if self.operation == InvokeAction {
            authority.stamp = self.original.action().stamp.as_ref();
        }
        ActionCall::new(
            authority,
            &self.original.state,
            &self.sent,
            self.operation,
            self.clone(),
        )
    }

    fn evidence(&self) -> ActionEvidence {
        let observed = self.response.get().copied();
        ActionEvidence {
            operation: self.operation,
            submitted: self.sent.load(Ordering::Acquire),
            accepted: self.operation == InvokeAction && self.original.continuation.get().is_some(),
            response: observed.and_then(Result::ok),
            invalid_output: observed == Some(Err(InvalidOutput)),
        }
    }

    fn finish<T>(
        self: &Arc<Self>,
        result: CoreResult<T>,
        deadline: Option<Instant>,
    ) -> Result<T, ActionFailure> {
        let authority = self.original.authority(deadline);
        let disclosure = authority.disclose();
        let withheld = disclosure.as_ref().err().cloned();
        let cause = result
            .as_ref()
            .err()
            .cloned()
            .or_else(|| authority.expired().then(timed_out))
            .or_else(|| withheld.clone());
        let disposition = cause.clone().map_or(Ok(()), Err);
        self.settlement
            .set(disposition)
            .expect("one waiter per exchange");
        match cause {
            Some(error) => Err(ActionFailure {
                id: self.original.id.registration.clone(),
                invocation: Some(self.original.id.clone()),
                error: withheld.unwrap_or(error),
                original: Some(self.clone()),
            }),
            None => Ok(result.expect("settled success")),
        }
    }

    // A terminal observation stops a reversible control. A request already
    // handed to the native facility can still receive its own disposition.
    async fn control(&self, call: &ActionCall<'_>) -> CoreResult<ActionResponse> {
        let job = &self.original;
        let mut changes = job.changed.subscribe();
        let mut signal = pin!(async { while changes.changed().await.is_ok() {} });
        let continuation = job.continuation.get().expect("issued invocation");
        let mut native = pin!(async {
            match self.operation {
                QueryAction => continuation.query(call)?.await,
                CancelAction => continuation.cancel(call)?.await,
                _ => unreachable!(),
            }
        });
        poll_fn(|cx| {
            let _ = signal.as_mut().poll(cx);
            {
                let state = job.state.lock().unwrap();
                if state.closed || !self.sent.load(Ordering::Acquire) {
                    state.check_open(self.operation)?;
                }
            }
            native.as_mut().poll(cx)
        })
        .await?;
        self.response
            .get()
            .copied()
            .and_then(Result::ok)
            .ok_or_else(|| {
                CoreError::Validation(context(
                    ErrorPhase::Delivery,
                    "Missing or invalid Action response",
                ))
            })
    }
}

impl ActionRetirement for Exchange {
    fn accepted(&self, continuation: Continuation) -> CoreResult<()> {
        // A concurrent callback can arrive between the syscall and the
        // publication of its effect. Join that handoff before inspecting sent.
        let _state = self.original.state.lock().unwrap();
        if self.operation != InvokeAction || !self.sent.load(Ordering::Acquire) {
            return Err(CoreError::Validation(context(
                ErrorPhase::Delivery,
                "Unexpected invocation receipt",
            )));
        }
        let stored = self
            .original
            .continuation
            .get_or_init(|| continuation.clone());
        if !Arc::ptr_eq(stored, &continuation) {
            return Err(CoreError::Validation(context(
                ErrorPhase::Delivery,
                "Conflicting invocation receipt",
            )));
        }
        Ok(())
    }

    fn observe(&self, response: Result<ActionResponse, InvalidOutput>) -> CoreResult<()> {
        use ActionResponse::*;
        let job = &self.original;
        let invalid =
            || CoreError::Validation(context(ErrorPhase::Delivery, "Invalid Action response"));
        let observation = match (self.operation, response) {
            (QueryAction, Ok(Completed(value))) if !job.action().data.output.contains(&value) => {
                Err(InvalidOutput)
            }
            (QueryAction, Ok(Pending | Completed(_) | Failed | Cancelled) | Err(InvalidOutput))
            | (CancelAction, Ok(CancelAcknowledged | Cancelled)) => response,
            _ => return Err(invalid()),
        };
        // The Binding can publish before returning from its future, or
        // through a late callback. Never wait for its native release.
        let mut state = job.state.lock().unwrap();
        if !self.sent.load(Ordering::Acquire) {
            return Err(invalid());
        }
        // Preserve the exchange's first response independently of the
        // mapping's subsequent authoritative observations about this job.
        let _ = self.response.set(observation);
        let before = state.terminal;
        match observation {
            Ok(Pending) => {}
            Ok(CancelAcknowledged) => state.cancel_acknowledged = true,
            Ok(Completed(_) | Failed | Cancelled) | Err(InvalidOutput) => {
                let terminal = observation.map_or(Terminal::InvalidOutput, Terminal::Known);
                state.terminal = Some(match before {
                    None => terminal,
                    Some(earlier) if earlier == terminal => earlier,
                    Some(_) => Terminal::Conflicting,
                });
            }
        }
        let wake =
            (before.is_none() && state.terminal.is_some()) || observation == Ok(CancelAcknowledged);
        drop(state);
        if wake {
            job.changed.send_replace(());
        }
        // Invalid output is attributable evidence. The waiter independently
        // decides whether the first response can be delivered.
        Ok(())
    }
}

// Only the waiter settles. A callback may add evidence even after this guard
// records abandonment. The native owner holds its own Arc through last use.
struct Waiter<'a>(&'a Exchange);
impl Drop for Waiter<'_> {
    fn drop(&mut self) {
        self.0.settlement.get_or_init(|| {
            Err(CoreError::Cancelled(context(
                ErrorPhase::Handler,
                "Action waiter abandoned",
            )))
        });
    }
}

/// One checked control result. Its scope participation survives replacement.
pub struct ControlResult {
    exchange: Arc<Exchange>,
    response: ActionResponse,
}

impl ControlResult {
    pub fn id(&self) -> &InvocationId {
        &self.exchange.original.id
    }

    pub fn response(&self) -> ActionResponse {
        self.response
    }

    pub fn evidence(&self) -> ActionEvidence {
        self.exchange.evidence()
    }
}

impl fmt::Debug for ControlResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ControlResult")
            .field("response", &self.response)
            .finish_non_exhaustive()
    }
}

pub struct ActionFailure {
    id: RegistrationId,
    invocation: Option<InvocationId>,
    error: CoreError,
    original: Option<Arc<Exchange>>,
}

impl ActionFailure {
    fn refused(id: &RegistrationId, error: CoreError) -> Self {
        Self {
            id: id.clone(),
            invocation: None,
            error,
            original: None,
        }
    }

    pub fn id(&self) -> &RegistrationId {
        &self.id
    }

    pub fn invocation(&self) -> Option<&InvocationId> {
        self.invocation.as_ref()
    }

    pub fn cause(&self) -> &CoreError {
        &self.error
    }

    /// A timed-out Invoke can still acquire its original receipt during
    /// retirement. Recover that same job without repeating the effect.
    pub fn continuing(&self) -> CoreResult<Option<Invocation>> {
        let Some(exchange) = self
            .original
            .as_ref()
            .filter(|e| e.operation == InvokeAction)
        else {
            return Ok(None);
        };
        let _permit = exchange.original.authority(None).disclose()?;
        Ok(exchange
            .original
            .continuation
            .get()
            .map(|_| Invocation(exchange.clone())))
    }

    /// Late native evidence is a fresh disclosure on the same registration.
    pub fn evidence(&self) -> Option<ActionEvidence> {
        let exchange = self.original.as_ref()?;
        let _permit = exchange.original.authority(None).disclose().ok()?;
        Some(exchange.evidence())
    }
}

impl fmt::Debug for ActionFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActionFailure")
            .field("cause", &self.error)
            .finish_non_exhaustive()
    }
}

impl fmt::Display for ActionFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.error.fmt(f)
    }
}

impl std::error::Error for ActionFailure {}

impl ConsumedThing {
    pub fn actions(&self) -> CoreResult<Vec<Arc<str>>> {
        let registration = self.current()?;
        let _permit = self
            .client
            .authority(&registration, None, None)
            .disclose()?;
        let mut names = Vec::new();
        names
            .try_reserve_exact(registration.actions.len())
            .map_err(|_| pressure(ErrorPhase::Delivery, "Action listing backing unavailable"))?;
        names.extend(registration.actions.iter().map(|a| a.name.clone()));
        Ok(names)
    }

    pub async fn invoke_action(&self, name: &str, input: i64) -> Result<Invocation, ActionFailure> {
        self.invoke(name, input, None).await
    }

    pub async fn invoke_action_until(
        &self,
        name: &str,
        input: i64,
        deadline: Instant,
    ) -> Result<Invocation, ActionFailure> {
        self.invoke(name, input, Some(deadline)).await
    }

    fn accept_invoke(
        &self,
        name: &str,
        input: i64,
        deadline: Option<Instant>,
    ) -> CoreResult<(Arc<Exchange>, Interest)> {
        let registration = self.current()?;
        let index = registration
            .actions
            .binary_search_by(|a| a.name.as_ref().cmp(name))
            .map_err(|_| CoreError::NotFound(context(ErrorPhase::Handler, "Unknown Action")))?;
        let action = &registration.actions[index].assignment;
        if !action.data.input.contains(&input) {
            return Err(CoreError::Validation(context(
                ErrorPhase::Handler,
                "Invalid Action input",
            )));
        }
        let interest = Interest::new(&registration, &self.client);
        let slot = {
            let authority = self
                .client
                .authority(&registration, action.stamp.as_ref(), deadline);
            let _permit = authority.authorize_send()?;
            self.client
                .scope
                .invocations
                .try_acquire(ErrorPhase::Handler, "Invocation limit reached")?
        };
        let original = Arc::new(Original {
            id: InvocationId {
                registration: self.id.clone(),
                identity: Arc::new(()),
            },
            client: self.client.clone(),
            index,
            continuation: OnceLock::new(),
            state: Mutex::default(),
            closed_at: OnceLock::new(),
            changed: watch::channel(()).0,
            _slot: slot,
            registration,
        });
        Ok((Exchange::new(original, InvokeAction, None), interest))
    }

    async fn invoke(
        &self,
        name: &str,
        input: i64,
        deadline: Option<Instant>,
    ) -> Result<Invocation, ActionFailure> {
        let (exchange, interest) = self
            .accept_invoke(name, input, deadline)
            .map_err(|e| ActionFailure::refused(&self.id, e))?;
        let _waiter = Waiter(&exchange);
        let original = &exchange.original;
        let call = exchange.call(deadline);
        let received = interest
            .wait(
                original.authority(deadline),
                || !exchange.sent.load(Ordering::Acquire),
                async {
                    let continuation = original.action().invoke(&call, input)?.await?;
                    exchange.accepted(continuation)
                },
            )
            .await;
        exchange.finish(received, deadline)?;
        Ok(Invocation(exchange.clone()))
    }
}

impl Invocation {
    pub fn id(&self) -> &InvocationId {
        &self.0.original.id
    }

    pub fn receipt(&self) -> CoreResult<ActionEvidence> {
        let _permit = self.0.original.authority(None).disclose()?;
        Ok(self.0.evidence())
    }

    /// Read retained evidence without a send or a live credential.
    pub fn state(&self) -> CoreResult<InvocationState> {
        let job = &self.0.original;
        let _permit = job.authority(None).disclose()?;
        Ok(*job.state.lock().unwrap())
    }

    /// Local abandonment fences outstanding and future controls. It never
    /// submits Cancel and cannot change the remote terminal outcome.
    pub fn close(&self) {
        let job = &self.0.original;
        let mut state = job.state.lock().unwrap();
        if !state.closed {
            job.closed_at.set(Instant::now()).unwrap();
            state.closed = true;
            drop(state);
            job.changed.send_replace(());
        }
    }

    pub async fn query(&self) -> Result<ControlResult, ActionFailure> {
        self.run(QueryAction, None).await
    }

    pub async fn query_until(&self, deadline: Instant) -> Result<ControlResult, ActionFailure> {
        self.run(QueryAction, Some(deadline)).await
    }

    pub async fn cancel(&self) -> Result<ControlResult, ActionFailure> {
        self.run(CancelAction, None).await
    }

    pub async fn cancel_until(&self, deadline: Instant) -> Result<ControlResult, ActionFailure> {
        self.run(CancelAction, Some(deadline)).await
    }

    async fn run(
        &self,
        operation: Operation,
        deadline: Option<Instant>,
    ) -> Result<ControlResult, ActionFailure> {
        let job = &self.0.original;
        let interest = job.interest();
        let authority = job.authority(deadline);
        let accept = || {
            authority.check_active()?;
            let state = job.state.lock().unwrap();
            let cached = match (operation, state.terminal) {
                (QueryAction, Some(Terminal::Known(reply))) if !state.closed => Some(reply),
                _ => None,
            };
            if cached.is_none() {
                state.check_open(operation)?;
            }
            let _permit = cached
                .is_none()
                .then(|| authority.authorize_send())
                .transpose()?;
            let scope = &job.client.scope;
            let slot = match operation {
                QueryAction => scope
                    .queries
                    .try_acquire(ErrorPhase::Handler, "Query limit reached"),
                _ => scope
                    .cancels
                    .try_acquire(ErrorPhase::Handler, "Cancel limit reached"),
            }?;
            Ok((cached, slot))
        };
        let (cached, slot) = accept().map_err(|e| ActionFailure {
            id: self.id().registration().clone(),
            invocation: Some(self.id().clone()),
            error: authority.disclose().err().unwrap_or(e),
            original: None,
        })?;
        let exchange = Exchange::new(job.clone(), operation, Some(slot));
        let _waiter = Waiter(&exchange);
        let call = exchange.call(deadline);
        // Finish polling and dropping the native future before locking.
        // Its last poll or destructor can reenter close or publish evidence.
        let received = match cached {
            Some(reply) => Ok(reply),
            None => {
                interest
                    .wait(
                        authority,
                        || !exchange.sent.load(Ordering::Acquire),
                        exchange.control(&call),
                    )
                    .await
            }
        };
        let response = {
            let state = job.state.lock().unwrap();
            let current = if let Some(closed) = job.closed_at.get() {
                if deadline.is_some_and(|limit| limit <= *closed) {
                    Err(timed_out())
                } else {
                    Err(CoreError::Cancelled(context(
                        ErrorPhase::Handler,
                        "Invocation closed locally",
                    )))
                }
            } else if let Some(reply) = cached {
                // A local handoff must still be decisive. It contributes
                // no new remote evidence.
                if state.terminal == Some(Terminal::Known(reply)) {
                    let _ = exchange.response.set(Ok(reply));
                    Ok(reply)
                } else {
                    Err(CoreError::Lifecycle(context(
                        ErrorPhase::Delivery,
                        "Cached Action result no longer available",
                    )))
                }
            } else {
                received
            };
            exchange.finish(current, deadline)?
        };
        Ok(ControlResult {
            exchange: exchange.clone(),
            response,
        })
    }
}
