//! Loopback continuing Action Binding. A native datagram begins with the
//! exchange nonce and the original invocation nonce (both big endian). The
//! peer echoes both on every reply. Only an ACCEPT establishes controls.
//! Integer roles use decimal ASCII, with fixed paths for this convention.
use async_io::Async;
use clinkz_wot_core::{
    CoreError, CoreResult, ErrorPhase,
    host_consumer::{WorkerReadiness, WorkerStamp, action::*, context, denied, pressure},
    security::PrincipalId,
};
use std::{
    net::{SocketAddr, UdpSocket},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};
use tokio::sync::oneshot;

const INVOKE: usize = 0;
const QUERY: usize = 1;
const CANCEL: usize = 2;
static NEXT: AtomicU64 = AtomicU64::new(1);

pub struct Program(SocketAddr);

#[cfg(feature = "prepare")]
pub fn compile(forms: &clinkz_wot_planning::host_consumer::ActionForms<'_>) -> CoreResult<Program> {
    use clinkz_wot_core::security::SecurityRequirement;
    use clinkz_wot_td::semantic::FormOwner;
    let mut selected = None;
    for (form, path) in [
        (&forms.invoke, "invoke"),
        (&forms.query, "query"),
        (&forms.cancel, "cancel"),
    ] {
        let facts = form
            .document
            .form(FormOwner::Action(forms.name), form.index)
            .ok_or_else(unsupported)?;
        let (peer, actual) = super::parse_target(&form.target).map_err(|_| unsupported())?;
        if !peer.is_ipv4()
            || !peer.ip().is_loopback()
            || peer.port() == 0
            || selected.is_some_and(|p| p != peer)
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
            return Err(unsupported());
        }
        selected = Some(peer);
    }
    Ok(Program(selected.unwrap()))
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
    ready: WorkerReadiness,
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
            ready: WorkerReadiness::default(),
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

    pub fn change(&self) -> CoreResult<()> {
        self.ready.change(|| ())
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
    fn qualify(&self, worker: &Worker) -> CoreResult<Option<WorkerStamp>> {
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
        Ok(Some(stamp))
    }

    fn invoke<'a>(
        self: Arc<Self>,
        worker: Arc<Worker>,
        call: &'a ActionCall<'_>,
        input: i64,
    ) -> CoreResult<ActionFuture<'a, Continuation>> {
        // Allocate the inert correlation and its backing before send.
        let job = Arc::new(Receipt {
            worker,
            token: nonce()?,
        });
        Ok(Box::pin(async move {
            job.request(call, INVOKE, &format!("INVOKE {input}"))
                .await?;
            Ok(job as Continuation)
        }))
    }
}

#[derive(Clone)]
struct Receipt {
    worker: Arc<Worker>,
    token: u64,
}

impl NativeInvocation for Receipt {
    fn query<'a>(
        &'a self,
        call: &'a ActionCall<'_>,
    ) -> CoreResult<ActionFuture<'a, ActionResponse>> {
        Ok(Box::pin(async move {
            self.request(call, QUERY, "QUERY").await?.ok_or_else(io)
        }))
    }

    fn cancel<'a>(
        &'a self,
        call: &'a ActionCall<'_>,
    ) -> CoreResult<ActionFuture<'a, ActionResponse>> {
        Ok(Box::pin(async move {
            self.request(call, CANCEL, "CANCEL").await?.ok_or_else(io)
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
                    if let Some(job) = invocation {
                        if body == b"ACCEPT" {
                            let _ = owner.accepted(job);
                        }
                    } else if let Ok(response) = control_reply(body) {
                        let _ = owner.observe(response);
                    }
                }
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
    async fn request(
        &self,
        call: &ActionCall<'_>,
        kind: usize,
        text: &str,
    ) -> CoreResult<Option<ActionResponse>> {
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
        let mut request = [0; 64];
        request[..8].copy_from_slice(&nonce()?.to_be_bytes());
        request[8..16].copy_from_slice(&self.token.to_be_bytes());
        request[16..16 + text.len()].copy_from_slice(text.as_bytes());
        let key = request[..16].try_into().unwrap();
        let mut delivery = None;
        let pause = worker.pause.lock().unwrap().take();
        if let Some(pause) = pause {
            match pause.at {
                Hold::BeforeSend => {
                    let _ = pause.entered.send(addr);
                    let _ = pause.release.await;
                }
                Hold::BeforeDelivery => delivery = Some(pause),
                Hold::Retirement => socket.deferred(
                    pause,
                    key,
                    call.retirement(),
                    (kind == INVOKE).then(|| Arc::new(self.clone()) as Continuation),
                )?,
            }
        }

        let request = &request[..16 + text.len()];
        loop {
            {
                let mut permit = call.authorize_send()?;
                if worker
                    .operator
                    .as_ref()
                    .is_some_and(|id| call.principal().is_none_or(|p| p.id != *id))
                {
                    return Err(denied());
                }
                match socket.io.get_ref().send(request) {
                    Ok(n) if n == request.len() => {
                        permit.mark_effect();
                        break;
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                    _ => return Err(io()),
                }
            }
            socket.io.writable().await.map_err(|_| io())?;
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
                Ok(None)
            } else {
                Err(io())
            };
        }
        let response = control_reply(reply)?;
        call.retirement().observe(response)?;
        if let Some(pause) = delivery {
            let _ = pause.entered.send(addr);
            let _ = pause.release.await;
        }
        Ok(Some(response))
    }
}

fn control_reply(bytes: &[u8]) -> CoreResult<ActionResponse> {
    match bytes {
        b"WAIT" => Ok(ActionResponse::Pending),
        b"ACK" => Ok(ActionResponse::CancelAcknowledged),
        b"CANCELLED" => Ok(ActionResponse::Cancelled),
        b"FAILED" => Ok(ActionResponse::Failed),
        _ => {
            let value = bytes
                .strip_prefix(b"DONE ")
                .filter(|b| b.len() <= 20)
                .and_then(|b| std::str::from_utf8(b).ok())
                .and_then(|s| s.parse().ok())
                .ok_or_else(io)?;
            Ok(ActionResponse::Completed(value))
        }
    }
}

fn nonce() -> CoreResult<u64> {
    NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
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
