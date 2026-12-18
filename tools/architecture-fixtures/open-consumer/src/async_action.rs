//! Loopback continuing Action Binding. A native datagram begins with the
//! exchange nonce and the original invocation nonce (both big endian). The
//! peer echoes both on every reply. Only an ACCEPT establishes controls.
//! Integer roles use decimal ASCII, with fixed paths for this convention.
use super::async_read::{Loan, ReceiveCell, UdpReadWorker, receive_cell};
use async_io::Async;
use clinkz_wot_core::{
    CoreError, CoreResult, ErrorPhase,
    host_consumer::{WorkerReadiness, WorkerStamp, action::*, context, denied, pressure},
    security::PrincipalId,
};
#[cfg(feature = "prepare")]
use clinkz_wot_planning::host_consumer::ActionCompileError;
use std::{
    future::{Future, poll_fn},
    net::{SocketAddr, UdpSocket},
    pin::pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};
use tokio::sync::{oneshot, watch};

const INVOKE: usize = 0;
const QUERY: usize = 1;
const CANCEL: usize = 2;
// The Read protocol compares just this prefix. Reserve all even echoes.
static NEXT: AtomicU64 = AtomicU64::new(2);

pub struct Program(SocketAddr);

#[cfg(feature = "prepare")]
pub fn compile(
    forms: &clinkz_wot_planning::host_consumer::ActionForms<'_>,
) -> Result<ExplicitControls<Program>, ActionCompileError> {
    use ActionCompileError::*;
    use clinkz_wot_core::security::SecurityRequirement;
    use clinkz_wot_td::semantic::FormOwner;
    let mut selected = None;
    for (form, path, locate) in [
        (
            &forms.invoke,
            "invoke",
            Invoke as fn(CoreError) -> ActionCompileError,
        ),
        (&forms.query, "query", Query),
        (&forms.cancel, "cancel", Cancel),
    ] {
        let facts = form
            .document
            .form(FormOwner::Action(forms.name), form.index)
            .ok_or_else(|| locate(unsupported()))?;
        let (peer, actual) =
            super::parse_target(&form.target).map_err(|_| locate(unsupported()))?;
        if !peer.is_ipv4()
            || !peer.ip().is_loopback()
            || peer.port() == 0
            || actual != path
            || !form.security.contains(&SecurityRequirement::NoSec)
            || facts.subprotocol != Some("fixture-job")
            || facts.content_type != "text/plain"
            || facts
                .response_content_type
                .is_some_and(|media| media != "text/plain")
            || facts.content_coding.is_some()
            || facts.additional_responses
        {
            return Err(locate(unsupported()));
        }
        if selected.is_some_and(|p| p != peer) {
            return Err(Tuple(unsupported()));
        }
        selected = Some(peer);
    }
    Ok(ExplicitControls(Program(selected.unwrap())))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Hold {
    BeforeSend,
    BeforeDelivery,
    Retirement,
}

struct Pause {
    at: Hold,
    entered: oneshot::Sender<SocketAddr>,
    release: oneshot::Receiver<()>,
}

pub struct Worker {
    peer: SocketAddr,
    lanes: [Arc<AtomicBool>; 3],
    changes: [watch::Sender<()>; 3],
    ready: WorkerReadiness,
    shared: WorkerReadiness,
    query: WorkerReadiness,
    cancel: WorkerReadiness,
    cancel_frame: ReceiveCell,
    operator: Option<PrincipalId>,
    pause: Mutex<Option<Pause>>,
    on_check: Option<Box<dyn Fn() + Send + Sync>>,
}

impl Worker {
    pub fn new(peer: SocketAddr) -> CoreResult<Self> {
        drop(Async::<UdpSocket>::bind(SocketAddr::from(([127, 0, 0, 1], 0))).map_err(|_| io())?);
        Ok(Self {
            peer,
            lanes: std::array::from_fn(|_| Arc::new(AtomicBool::new(false))),
            changes: std::array::from_fn(|_| watch::channel(()).0),
            ready: WorkerReadiness::default(),
            shared: WorkerReadiness::default(),
            query: WorkerReadiness::default(),
            cancel: WorkerReadiness::default(),
            cancel_frame: receive_cell()?,
            operator: None,
            pause: Mutex::default(),
            on_check: None,
        })
    }

    pub fn single_control_socket(mut self) -> Self {
        self.lanes[CANCEL] = self.lanes[QUERY].clone();
        self
    }

    pub fn for_operator(mut self, id: PrincipalId) -> Self {
        self.operator = Some(id);
        self
    }

    pub fn on_check(mut self, check: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_check = Some(Box::new(check));
        self
    }

    fn invalidate(&self, dependency: &WorkerReadiness, controls: &[usize]) -> CoreResult<()> {
        let changed = self.ready.change(|| dependency.change(|| ()))?;
        // The tuple advances even if the inner change was refused. Wake
        // outside both pins. Only an actual role change affects old receipts.
        self.changes[INVOKE].send_replace(());
        changed?;
        for &role in controls {
            self.changes[role].send_replace(());
        }
        Ok(())
    }

    pub fn change(&self) -> CoreResult<()> {
        self.invalidate(&self.shared, &[QUERY, CANCEL])
    }

    pub fn change_query(&self) -> CoreResult<()> {
        self.invalidate(&self.query, &[QUERY])
    }

    pub fn change_cancel(&self) -> CoreResult<()> {
        self.invalidate(&self.cancel, &[CANCEL])
    }

    pub fn share_cancel_frame(mut self, read: &UdpReadWorker) -> Self {
        self.cancel_frame = read.cells().next().unwrap().clone();
        self
    }

    pub fn qualify_with_read(read: &UdpReadWorker, jobs: &Worker) -> CoreResult<()> {
        // The Read can retain its entire frame until the application drops
        // the result. Cancel needs its outgoing frame before it can send.
        if read
            .cells()
            .any(|cell| Arc::ptr_eq(cell, &jobs.cancel_frame))
        {
            return Err(unsupported());
        }
        Ok(())
    }

    pub fn hold_next(&self, at: Hold) -> (oneshot::Receiver<SocketAddr>, oneshot::Sender<()>) {
        let (entered, rx) = oneshot::channel();
        let (tx, release) = oneshot::channel();
        assert!(
            self.pause
                .lock()
                .unwrap()
                .replace(Pause {
                    at,
                    entered,
                    release
                })
                .is_none()
        );
        (rx, tx)
    }

    pub fn busy(&self, lane: usize) -> bool {
        self.lanes[lane].load(Ordering::Acquire)
    }
}

impl NativeAction for Program {
    type Worker = Worker;
    fn qualify(&self, worker: &Worker) -> CoreResult<ExplicitControls<Option<WorkerStamp>>> {
        let (_, stamp) = worker.ready.check(|| {
            // A silent Query can require Cancel. Neither a held Query nor
            // its outstanding callback may occupy the only Cancel socket.
            if self.0 != worker.peer || Arc::ptr_eq(&worker.lanes[QUERY], &worker.lanes[CANCEL]) {
                return Err(unsupported());
            }
            Ok(())
        })?;
        if let Some(check) = &worker.on_check {
            check();
        }
        Ok(ExplicitControls(Some(stamp)))
    }

    fn invoke<'a>(
        self: Arc<Self>,
        worker: Arc<Worker>,
        call: &'a ActionCall<'_>,
        input: i64,
    ) -> CoreResult<ActionFuture<'a, Continuation>> {
        // Allocate the inert correlation and its backing before send.
        // All three generations are protected by the assignment stamp
        // at Invoke submission. Never take fresh stamps on an old receipt.
        let job = Arc::new(Receipt {
            shared: worker.shared.check(|| Ok(()))?.1,
            query: worker.query.check(|| Ok(()))?.1,
            cancel: worker.cancel.check(|| Ok(()))?.1,
            worker,
            token: nonce()?,
        });
        Ok(Box::pin(async move {
            job.request(call, INVOKE, &format!("INVOKE {input}"), Some(job.clone()))
                .await?;
            Ok(job as Continuation)
        }))
    }
}

struct Receipt {
    shared: WorkerStamp,
    query: WorkerStamp,
    cancel: WorkerStamp,
    worker: Arc<Worker>,
    token: u64,
}

impl NativeInvocation for Receipt {
    fn query<'a>(&'a self, call: &'a ActionCall<'_>) -> CoreResult<ActionFuture<'a, ()>> {
        Ok(Box::pin(async move {
            self.request(call, QUERY, "QUERY", None).await
        }))
    }

    fn cancel<'a>(&'a self, call: &'a ActionCall<'_>) -> CoreResult<ActionFuture<'a, ()>> {
        Ok(Box::pin(async move {
            self.request(call, CANCEL, "CANCEL", None).await
        }))
    }
}

struct Lane(Arc<AtomicBool>);
impl Drop for Lane {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

// For a delayed SDK-style close, a live callback owns the actual socket,
// lane and original exchange before the first send. At most one per lane.
// Local disposal releases the caller's socket reference before signalling.
// No executor, peer, spare lane or new allocation is needed at withdrawal.
struct Socket {
    io: Arc<Async<UdpSocket>>,
    _lane: Option<Lane>,
    _done: Option<oneshot::Sender<()>>,
}

impl Socket {
    fn deferred(
        &mut self,
        pause: Pause,
        key: [u8; 16],
        owner: Arc<dyn ActionRetirement>,
        invocation: Option<Continuation>,
        kind: usize,
        first: Arc<std::sync::OnceLock<Observation>>,
    ) -> CoreResult<()> {
        let (done, disposed) = oneshot::channel::<()>();
        let socket = self.io.clone();
        let lane = self._lane.take().unwrap();
        let addr = socket.get_ref().local_addr().map_err(|_| io())?;
        std::thread::Builder::new()
            .spawn(move || {
                let _ = disposed.blocking_recv();
                let _ = pause.entered.send(addr);
                let _ = pause.release.blocking_recv();
                // Consume at most one already queued late callback, never wait
                // for a reply. Keep the original attribution even on timeout.
                let mut bytes = [0; 64];
                if let Ok(size) = socket.get_ref().recv(&mut bytes)
                    && bytes[..size].starts_with(&key)
                {
                    let body = &bytes[16..size];
                    if let Some(job) = &invocation {
                        if body == b"ACCEPT" {
                            let _ = owner.accepted(job.clone());
                        }
                    } else if let Ok(response) = control_reply(kind, body)
                        && first.get() != Some(&response)
                    {
                        // Same mapped fact is a duplicate. A distinct valid
                        // fact is authoritative even on this same exchange.
                        let _ = owner.observe(response);
                    }
                }
                // The receipt also retains the worker on silent retirement.
                // Original participation must outlive every callback capture
                // that owns native work.
                drop(invocation);
                drop(first);
                drop(socket);
                drop(lane);
                drop(owner);
            })
            .map_err(|_| io())?;
        self._done = Some(done);
        Ok(())
    }
}

impl Receipt {
    fn check_dependencies(&self, call: &ActionCall<'_>, kind: usize) -> CoreResult<()> {
        if kind == INVOKE {
            return call.check_assignment();
        }
        let _shared = self.shared.pin()?;
        let _role = if kind == QUERY {
            self.query.pin()?
        } else {
            self.cancel.pin()?
        };
        Ok(())
    }

    // Subscribe before rechecking the original generations. A change
    // before subscription is visible to the check. A later one wakes us
    // even if the queue or socket never becomes ready.
    async fn wait_to_send<T>(
        &self,
        call: &ActionCall<'_>,
        kind: usize,
        wait: impl Future<Output = T>,
    ) -> CoreResult<T> {
        let mut changes = self.worker.changes[kind].subscribe();
        let mut signal = pin!(async { while changes.changed().await.is_ok() {} });
        let mut wait = pin!(wait);
        poll_fn(|cx| {
            let _ = signal.as_mut().poll(cx);
            self.check_dependencies(call, kind)?;
            wait.as_mut().poll(cx).map(Ok)
        })
        .await
    }

    async fn request(
        &self,
        call: &ActionCall<'_>,
        kind: usize,
        text: &str,
        invocation: Option<Continuation>,
    ) -> CoreResult<()> {
        self.check_dependencies(call, kind)?;
        let worker = &self.worker;
        let lane = worker.lanes[kind].clone();
        if lane.swap(true, Ordering::AcqRel) {
            return Err(pressure(ErrorPhase::Binding, "Native job lane occupied"));
        }
        let lane = Lane(lane);
        let raw =
            Async::<UdpSocket>::bind(SocketAddr::from(([127, 0, 0, 1], 0))).map_err(|_| io())?;
        raw.get_ref().connect(worker.peer).map_err(|_| io())?;
        let mut socket = Socket {
            io: Arc::new(raw),
            _lane: Some(lane),
            _done: None,
        };
        let addr = socket.io.get_ref().local_addr().map_err(|_| io())?;
        let mut local = [0; 64];
        let mut cancel_frame = (kind == CANCEL)
            .then(|| Loan::take(&worker.cancel_frame))
            .transpose()?;
        let request: &mut [u8] = match &mut cancel_frame {
            Some(frame) => frame.frame(),
            None => &mut local,
        };
        request[..8].copy_from_slice(&nonce()?.to_be_bytes());
        request[8..16].copy_from_slice(&self.token.to_be_bytes());
        request[16..16 + text.len()].copy_from_slice(text.as_bytes());
        let key = request[..16].try_into().unwrap();
        let mut delivery = None;
        let mut first = None;
        let pause = worker.pause.lock().unwrap().take();
        if let Some(pause) = pause {
            match pause.at {
                Hold::BeforeSend => {
                    let _ = pause.entered.send(addr);
                    let _ = self.wait_to_send(call, kind, pause.release).await?;
                }
                Hold::BeforeDelivery => delivery = Some(pause),
                Hold::Retirement => socket.deferred(
                    pause,
                    key,
                    call.retirement(),
                    invocation,
                    kind,
                    first.insert(Arc::new(std::sync::OnceLock::new())).clone(),
                )?,
            }
        }

        let request = &request[..16 + text.len()];
        loop {
            {
                if worker
                    .operator
                    .as_ref()
                    .is_some_and(|id| call.principal().is_none_or(|p| p.id != *id))
                {
                    return Err(denied());
                }
                let _shared = self.shared.pin()?;
                let _control = match kind {
                    QUERY => Some(self.query.pin()?),
                    CANCEL => Some(self.cancel.pin()?),
                    _ => None,
                };
                if call.submit(&mut Datagram(socket.io.get_ref(), request))? {
                    break;
                }
            }
            self.wait_to_send(call, kind, socket.io.writable())
                .await?
                .map_err(|_| io())?;
        }
        let mut bytes = [0; 64];
        let size = loop {
            let n = socket.io.recv(&mut bytes).await.map_err(|_| io())?;
            if bytes[..n].starts_with(&key) {
                break n;
            }
            tokio::task::yield_now().await;
        };
        let reply = &bytes[16..size];
        if kind == INVOKE {
            return if reply == b"ACCEPT" {
                Ok(())
            } else {
                Err(io())
            };
        }
        let response = control_reply(kind, reply)?;
        if let Some(first) = first {
            let _ = first.set(response);
        }
        call.retirement().observe(response)?;
        if let Some(pause) = delivery {
            let _ = pause.entered.send(addr);
            let _ = pause.release.await;
        }
        Ok(())
    }
}

struct Datagram<'a>(&'a UdpSocket, &'a [u8]);
impl NonReentrantSend for Datagram<'_> {
    fn try_send(&mut self) -> CoreResult<bool> {
        match self.0.send(self.1) {
            Ok(n) if n == self.1.len() => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(false),
            _ => Err(io()),
        }
    }
}

type Observation = Result<ActionResponse, InvalidOutput>;

// Connected peer, echoed exchange and receipt, and the operation's own
// vocabulary establish authority. There is no sequence or last-writer rule.
fn control_reply(kind: usize, bytes: &[u8]) -> CoreResult<Observation> {
    use ActionResponse::*;
    Ok(match (kind, bytes) {
        (QUERY, b"WAIT") => Ok(Pending),
        (CANCEL, b"ACK") => Ok(CancelAcknowledged),
        (QUERY | CANCEL, b"CANCELLED") => Ok(Cancelled),
        (QUERY, b"FAILED") => Ok(Failed),
        (QUERY, body) if body.starts_with(b"DONE ") => {
            // The tag classifies completion even if the operand is malformed.
            std::str::from_utf8(&body[5..])
                .ok()
                .filter(|s| s.len() <= 20)
                .and_then(|s| s.parse().ok())
                .map(Completed)
                .ok_or(InvalidOutput)
        }
        _ => return Err(io()),
    })
}

fn nonce() -> CoreResult<u64> {
    NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(2))
        .map_err(|_| io())
}

fn io() -> CoreError {
    CoreError::Binding(context(
        ErrorPhase::Binding,
        "Fixture Action exchange failed",
    ))
}

fn unsupported() -> CoreError {
    CoreError::UnsupportedOperation(context(
        ErrorPhase::Readiness,
        "Unsupported fixture job assignment",
    ))
}
