//! Call-owned Hyper driver and bounded ingress. No HTTP framing implementation:
//! httparse inspects the raw head; Hyper owns request/response/body framing.
use super::*;
use bytes::Bytes;
use clinkz_wot_core::host_consumer::ReadCall;
use http_body_util::{BodyExt, Full};
use hyper_util::rt::TokioIo;
use std::{future::poll_fn, io};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::TcpStream,
};

pub(super) const IO_BYTES_PER_POLL: usize = 4096;
const METADATA_BYTES: usize = 8192;
const METADATA_FIELDS: usize = 32;
const HYPER_READ_BUFFER_BYTES: usize = 8192;
// The pinned Hyper decoder caps cumulative chunk extension bytes.
const CHUNK_EXTENSION_BYTES: usize = 16 * 1024;

pub(super) fn runtime() -> CoreResult<tokio::runtime::Handle> {
    let handle = tokio::runtime::Handle::try_current()
        .map_err(|_| error(603, "entered Tokio I/O runtime required"))?;
    // Tokio has no public nonpanicking I/O-driver query. Register and immediately
    // drop one unconnected nonblocking socket. No bind/connect/read/write occurs.
    // This detects a runtime built without enable_io before accepting the call.
    let socket = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None)
        .map_err(|_| error(603, "runtime probe socket unavailable"))?;
    socket
        .set_nonblocking(true)
        .map_err(|_| error(603, "runtime probe unavailable"))?;
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        TcpStream::from_std(socket.into())
    }))
    .map_err(|_| error(603, "Tokio I/O driver required"))?
    .map_err(|_| error(603, "Tokio I/O registration failed"))?;
    Ok(handle)
}

/// Shared per-poll encrypted byte credit. rustls owns record/handshake parsing;
/// bounded local crypto callbacks can process buffered records atomically.
struct WireQuota {
    socket: TcpStream,
    allowance: Arc<AtomicUsize>,
}
impl AsyncRead for WireQuota {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        output: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let n = output
            .remaining()
            .min(IO_BYTES_PER_POLL)
            .min(self.allowance.load(Ordering::Relaxed));
        if n == 0 {
            cx.waker().wake_by_ref();
            return Poll::Pending;
        }
        let mut bytes = [0; IO_BYTES_PER_POLL];
        let mut buf = ReadBuf::new(&mut bytes[..n]);
        match Pin::new(&mut self.socket).poll_read(cx, &mut buf) {
            Poll::Ready(Ok(())) => {
                self.allowance
                    .fetch_sub(buf.filled().len(), Ordering::Relaxed);
                output.put_slice(buf.filled());
                Poll::Ready(Ok(()))
            }
            result => result,
        }
    }
}
impl AsyncWrite for WireQuota {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        let n = bytes
            .len()
            .min(IO_BYTES_PER_POLL)
            .min(self.allowance.load(Ordering::Relaxed));
        if n == 0 && !bytes.is_empty() {
            cx.waker().wake_by_ref();
            return Poll::Pending;
        }
        match Pin::new(&mut self.socket).poll_write(cx, &bytes[..n]) {
            Poll::Ready(Ok(n)) => {
                self.allowance.fetch_sub(n, Ordering::Relaxed);
                Poll::Ready(Ok(n))
            }
            result => result,
        }
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.socket).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.socket).poll_shutdown(cx)
    }
}
#[derive(Clone, Copy)]
pub(super) struct ReceiveLimits {
    pub body: usize,
    pub wire: usize,
    policy: BindingConfigurationDigest,
}

impl ReceiveLimits {
    const FINITE: Self = Self {
        body: BODY as usize,
        wire: 32768,
        policy: BindingConfigurationDigest::new(PRIVATE),
    };

    pub fn for_read(body: usize) -> CoreResult<Self> {
        // Each byte can arrive in its own chunk with five framing bytes.
        // Allow the terminal chunk, full head/trailer windows and Hyper's
        // cumulative chunk-extension envelope. Extra padding shares this cap.
        let wire = body
            .checked_mul(6)
            .and_then(|n| n.checked_add(2 * METADATA_BYTES + CHUNK_EXTENSION_BYTES + 5))
            .filter(|_| body > 0)
            .ok_or_else(|| {
                CoreError::Validation(clinkz_wot_core::host_consumer::context(
                    ErrorPhase::Readiness,
                    "HTTP Read needs a positive, representable receive limit",
                ))
            })?;
        let policy = BindingConfigurationDigest::new(
            sha2_const_stable::Sha256::new()
                .update(b"clinkz-http-host-read-receiver-v1\0")
                .update(&(body as u64).to_be_bytes())
                .update(&(wire as u64).to_be_bytes())
                .finalize(),
        );
        Ok(Self { body, wire, policy })
    }

    pub fn policy_context(self, phase: ErrorPhase, domain: ResourceFailureDomain) -> ErrorContext {
        ErrorContext::new(phase, RetryClass::Never).with_resource_failure(
            self.policy,
            domain,
            None,
            None,
        )
    }

    pub fn resource_error(
        self,
        code: u16,
        cause: &str,
        domain: ResourceFailureDomain,
    ) -> CoreError {
        CoreError::Binding(
            self.policy_context(ErrorPhase::Binding, domain)
                .with_redacted_cause(code, cause),
        )
    }

    fn error(self, code: u16, cause: &str) -> CoreError {
        self.resource_error(code, cause, ResourceFailureDomain::BindingPolicy)
    }

    pub fn size_context(
        self,
        phase: ErrorPhase,
        code: u16,
        quantity: &str,
        cap: usize,
        lower_bound: u64,
    ) -> ErrorContext {
        use std::io::Write;
        let mut bytes = [0; 96];
        let mut message = io::Cursor::new(bytes.as_mut_slice());
        let _ = write!(
            message,
            "HTTP {quantity} exceeds {cap} bytes (at least {lower_bound})"
        );
        let len = message.position() as usize;
        self.policy_context(phase, ResourceFailureDomain::BindingPolicy)
            .with_redacted_cause(code, std::str::from_utf8(&bytes[..len]).unwrap())
    }

    fn body_allocation_error(self) -> CoreError {
        self.resource_error(
            607,
            "HTTP body backing unavailable",
            ResourceFailureDomain::DeploymentFailure,
        )
    }

    fn connect_error(self) -> CoreError {
        self.resource_error(
            604,
            "HTTP connect failed",
            ResourceFailureDomain::DeploymentFailure,
        )
    }
}

type HostRead<'a> = (&'a ReadCall<'a>, ReceiveLimits);

struct Ingress<'a, S = TcpStream> {
    socket: S,
    read_call: Option<&'a ReadCall<'a>>,
    limits: ReceiveLimits,
    head: [u8; METADATA_BYTES],
    head_len: usize,
    selection: Option<ResponseSelection>,
    head_done: bool,
    wire: usize,
    allowance: Arc<AtomicUsize>,
    write: bool,
    buffer_head: bool,
    responses: crate::responses::HttpResponses,
    write_eof: bool,
    head_sent: usize,
}
fn forbidden_trailer(name: &str) -> bool {
    [
        "content-type",
        "content-length",
        "transfer-encoding",
        "content-encoding",
        "trailer",
        "upgrade",
        "connection",
        "host",
        "te",
    ]
    .iter()
    .any(|field| name.eq_ignore_ascii_case(field))
}
fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "HTTP ingress rejected")
}
impl<S> Ingress<'_, S> {
    fn inspect(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.wire = self.wire.checked_add(bytes.len()).ok_or_else(invalid)?;
        if self.wire > self.limits.wire {
            if let Some(call) = self.read_call {
                call.fail(CoreError::Binding(self.limits.size_context(
                    ErrorPhase::Binding,
                    611,
                    "wire ingress",
                    self.limits.wire,
                    self.wire as u64,
                )));
            }
            return Err(invalid());
        }
        if self.head_done {
            return if self.write && !bytes.is_empty() {
                Err(invalid())
            } else {
                Ok(())
            };
        }
        let n = bytes.len().min(self.head.len() - self.head_len);
        self.head[self.head_len..self.head_len + n].copy_from_slice(&bytes[..n]);
        self.head_len += n;
        let mut headers = [httparse::EMPTY_HEADER; METADATA_FIELDS];
        let mut response = httparse::Response::new(&mut headers);
        let parsed = response.parse(&self.head[..self.head_len]);
        // httparse sets reason (even an empty one) only after the status
        // line ends. The code alone can still be a malformed prefix. Retain
        // the mapping once, even if the same read overflows the header table.
        if self.selection.is_none() && response.reason.is_some() {
            if response.version != Some(1) {
                return Err(invalid());
            }
            let (selection, _, empty) = self
                .responses
                .classify(response.code.ok_or_else(invalid)?)
                .map_err(|_| invalid())?;
            if let Some(call) = self.read_call {
                call.observe_response(selection);
            }
            self.selection = Some(selection);
            self.write = empty;
        }
        match parsed.map_err(|_| invalid())? {
            httparse::Status::Partial => {
                if self.head_len == self.head.len() {
                    return Err(invalid());
                }
            }
            httparse::Status::Complete(end) => {
                let selection = self.selection.ok_or_else(invalid)?;
                let expected_media = self.responses.media(selection).map_err(|_| invalid())?;
                let mut media = 0;
                let mut transfer = 0;
                let mut lengths = 0;
                let mut content_length = 0;
                let mut declares_trailers = false;
                for header in response.headers.iter() {
                    if ["content-encoding", "upgrade"]
                        .iter()
                        .any(|name| header.name.eq_ignore_ascii_case(name))
                    {
                        return Err(invalid());
                    }
                    if header.name.eq_ignore_ascii_case("transfer-encoding") {
                        transfer += 1;
                        if !header.value.eq_ignore_ascii_case(b"chunked") {
                            return Err(invalid());
                        }
                    }
                    if header.name.eq_ignore_ascii_case("trailer") {
                        declares_trailers = true;
                        for field in header.value.split(|b| *b == b',') {
                            let field = std::str::from_utf8(field)
                                .map_err(|_| invalid())?
                                .trim_matches([' ', '\t']);
                            // RFC 9110 list recipients ignore empty members.
                            if field.is_empty() {
                                continue;
                            }
                            if hyper::header::HeaderName::from_bytes(field.as_bytes()).is_err()
                                || forbidden_trailer(field)
                            {
                                return Err(invalid());
                            }
                        }
                    }
                    if header.name.eq_ignore_ascii_case("content-type") {
                        media += 1;
                        if header.value != expected_media.as_bytes() {
                            return Err(invalid());
                        }
                    }
                    if header.name.eq_ignore_ascii_case("content-length") {
                        lengths += 1;
                        let digits = header.value;
                        if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
                            return Err(invalid());
                        }
                        content_length = std::str::from_utf8(digits)
                            .unwrap()
                            .parse::<u64>()
                            .unwrap_or(u64::MAX);
                    }
                }
                if (!self.write && media != 1)
                    || (self.write
                        && (media > 1
                            || transfer != 0
                            || lengths != 0
                            || declares_trailers
                            || self.wire != end))
                    || transfer > 1
                    || lengths > 1
                    || (transfer != 0 && lengths != 0)
                    || (declares_trailers && transfer == 0)
                {
                    return Err(invalid());
                }
                if content_length > self.limits.body as u64 {
                    if let Some(call) = self.read_call {
                        call.fail(CoreError::Binding(self.limits.size_context(
                            ErrorPhase::Binding,
                            608,
                            "body",
                            self.limits.body,
                            content_length,
                        )));
                    }
                    return Err(invalid());
                }
                self.head_done = true;
            }
        }
        Ok(())
    }

    /// Hyper completes a 204 at the header terminator. This mapping additionally
    /// requires an empty remainder through peer EOF on its Connection: close
    /// exchange. Keep the bounded existing head private until that check passes,
    /// then lend it to Hyper under the same per-callback byte allowance.
    fn poll_write_head(
        &mut self,
        cx: &mut Context<'_>,
        output: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let n = (self.head_len - self.head_sent)
            .min(output.remaining())
            .min(IO_BYTES_PER_POLL)
            .min(self.allowance.load(Ordering::Relaxed));
        if n == 0 && self.head_sent != self.head_len {
            cx.waker().wake_by_ref();
            return Poll::Pending;
        }
        output.put_slice(&self.head[self.head_sent..self.head_sent + n]);
        self.head_sent += n;
        self.allowance.fetch_sub(n, Ordering::Relaxed);
        Poll::Ready(Ok(()))
    }
}
impl<S: AsyncRead + Unpin> AsyncRead for Ingress<'_, S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        output: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if output.remaining() == 0 {
            return Poll::Ready(Ok(()));
        }
        if self.write_eof
            || self.buffer_head && self.head_done && !self.write && self.head_sent < self.head_len
        {
            return self.poll_write_head(cx, output);
        }
        let remaining = self.limits.wire.saturating_sub(self.wire);
        if self.wire > self.limits.wire || (remaining == 0 && self.read_call.is_none()) {
            return Poll::Ready(Err(invalid()));
        }
        // An EOF-delimited body can finish exactly at the Host wire limit.
        // At that boundary probe one byte privately for EOF or excess.
        let mut available = self
            .allowance
            .load(Ordering::Relaxed)
            .min(IO_BYTES_PER_POLL)
            .min(output.remaining())
            .min(remaining.max(1));
        if self.buffer_head && !self.head_done {
            available = available.min(self.head.len() - self.head_len);
        }
        if available == 0 {
            cx.waker().wake_by_ref();
            return Poll::Pending;
        }
        let mut scratch = [0; IO_BYTES_PER_POLL];
        let mut read = ReadBuf::new(&mut scratch[..available]);
        match Pin::new(&mut self.socket).poll_read(cx, &mut read) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(Err(e)) => Poll::Ready(Err(e)),
            Poll::Ready(Ok(())) => {
                let bytes = read.filled();
                self.allowance
                    .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                        Some(n.saturating_sub(bytes.len()))
                    })
                    .ok();
                let buffering = self.buffer_head && !self.head_done;
                self.inspect(bytes)?;
                if self.write {
                    if bytes.is_empty() {
                        if !self.head_done {
                            return Poll::Ready(Err(invalid()));
                        }
                        self.write_eof = true;
                        return self.poll_write_head(cx, output);
                    }
                    cx.waker().wake_by_ref();
                    return Poll::Pending;
                }
                if buffering {
                    if self.head_done {
                        return self.poll_write_head(cx, output);
                    }
                    if bytes.is_empty() {
                        return Poll::Ready(Err(invalid()));
                    }
                    cx.waker().wake_by_ref();
                    return Poll::Pending;
                }
                output.put_slice(bytes);
                Poll::Ready(Ok(()))
            }
        }
    }
}
impl<S: AsyncWrite + Unpin> AsyncWrite for Ingress<'_, S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        let permit = self
            .read_call
            .filter(|_| !bytes.is_empty())
            .map(ReadCall::authorize_send)
            .transpose()
            .map_err(|_| io::Error::from(io::ErrorKind::PermissionDenied))?;
        let sent = Pin::new(&mut self.socket).poll_write(cx, bytes);
        if let (Some(permit), Poll::Ready(Ok(n))) = (permit, &sent)
            && *n != 0
        {
            if *n == bytes.len() {
                permit.mark_effect();
            } else {
                permit.mark_partial_effect();
            }
        }
        sent
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.socket).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.socket).poll_shutdown(cx)
    }
}

#[cfg(test)]
pub(super) async fn exchange(
    target: Target,
    instructions: HttpArtifact,
    input: Option<Payload>,
    allowance: Arc<AtomicUsize>,
) -> CoreResult<crate::responses::HttpResponse> {
    exchange_secured(target, instructions, input, allowance, None, None).await
}
pub(super) async fn exchange_secured(
    target: Target,
    program: HttpArtifact,
    input: Option<Payload>,
    allowance: Arc<AtomicUsize>,
    tls: Option<HttpClientTls>,
    security: Option<clinkz_wot_core::security::OutboundSecurity>,
) -> CoreResult<crate::responses::HttpResponse> {
    let instructions = program.instructions;
    let socket = TcpStream::connect(target.address)
        .await
        .map_err(|_| ReceiveLimits::FINITE.connect_error())?;
    if target.uri.scheme_str() == Some("https") {
        let tls =
            tls.ok_or_else(|| crate::security::denied(SecurityFailureReason::ProviderFailure))?;
        let grant = security
            .as_ref()
            .and_then(|s| s.downcast_ref::<crate::security::HttpGrant>());
        let branch = instructions
            .authentication
            .selected()
            .ok_or_else(|| crate::security::denied(SecurityFailureReason::UnsupportedScheme))?;
        if branch != 0 && grant.is_none_or(|g| g.branch != branch) {
            return Err(crate::security::denied(
                SecurityFailureReason::MissingCredentials,
            ));
        }
        if let Some(grant) = grant {
            grant.check(program.target())?;
        }
        let name = rustls::pki_types::ServerName::IpAddress(target.address.ip().into());
        let socket = tokio_rustls::TlsConnector::from(tls.0)
            .connect(
                name,
                WireQuota {
                    socket,
                    allowance: allowance.clone(),
                },
            )
            .await
            .map_err(|_| crate::security::denied(SecurityFailureReason::ProviderFailure))?;
        // Obtain transport credentials only after verified TLS. No redirect,
        // origin rewrite, proxy, retry, resumption or early-data path exists.
        let headers = grant
            .map(|g| g.headers(program.target()))
            .transpose()?
            .unwrap_or_default();
        send(
            socket,
            target,
            instructions,
            input,
            allowance,
            headers,
            None,
        )
        .await
    } else {
        if tls.is_some() || security.is_some() || instructions.secure {
            return Err(crate::security::denied(
                SecurityFailureReason::UnsupportedScheme,
            ));
        }
        send(
            socket,
            target,
            instructions,
            input,
            allowance,
            Vec::new(),
            None,
        )
        .await
    }
}
/// The ordinary client registers its socket with an independently driven
/// native reactor. Hyper and the bounded receiver run in the caller's future.
pub(super) async fn exchange_read(
    target: Target,
    instructions: HttpInstructions,
    allowance: Arc<AtomicUsize>,
    call: &ReadCall<'_>,
    limits: ReceiveLimits,
) -> CoreResult<crate::responses::HttpResponse> {
    use tokio_util::compat::FuturesAsyncReadCompatExt;
    let mut connect = std::pin::pin!(async_io::Async::<std::net::TcpStream>::connect(
        target.address
    ));
    let socket = poll_fn(|cx| {
        let _permit = call.authorize_send()?;
        connect
            .as_mut()
            .poll(cx)
            .map_err(|_| limits.connect_error())
    })
    .await?;
    send(
        socket.compat(),
        target,
        instructions,
        None,
        allowance,
        Vec::new(),
        Some((call, limits)),
    )
    .await
}

async fn send<S: AsyncRead + AsyncWrite + Unpin>(
    socket: S,
    target: Target,
    instructions: HttpInstructions,
    input: Option<Payload>,
    allowance: Arc<AtomicUsize>,
    credential_headers: Vec<(&'static str, hyper::header::HeaderValue)>,
    read: Option<HostRead<'_>>,
) -> CoreResult<crate::responses::HttpResponse> {
    let (read_call, limits) = read.map_or((None, ReceiveLimits::FINITE), |(call, limits)| {
        (Some(call), limits)
    });
    let io = TokioIo::new(Ingress {
        socket,
        read_call,
        limits,
        head: [0; METADATA_BYTES],
        head_len: 0,
        selection: None,
        head_done: false,
        wire: 0,
        allowance,
        write: matches!(
            instructions.operation,
            Operation::WriteProperty
                | Operation::WriteAllProperties
                | Operation::WriteMultipleProperties
        ),
        buffer_head: matches!(
            instructions.operation,
            Operation::WriteProperty
                | Operation::WriteAllProperties
                | Operation::WriteMultipleProperties
        ),
        responses: instructions.responses,
        write_eof: false,
        head_sent: 0,
    });
    let (mut sender, connection) = hyper::client::conn::http1::Builder::new()
        .max_headers(METADATA_FIELDS)
        .max_header_size(METADATA_BYTES)
        .max_buf_size(HYPER_READ_BUFFER_BYTES)
        .writev(false)
        .handshake::<_, Full<Bytes>>(io)
        .await
        .map_err(|_| limits.error(605, "HTTP handshake failed"))?;
    let path_and_query = target.uri.path_and_query().map_or("/", |v| v.as_str());
    // RFC 9112 §3.2.1 requires '/' for an empty URI path. http::Uri can
    // retain '?query' verbatim; that alone is not a valid origin-form target.
    // This wire representation does not replace the authorized absolute URI.
    let origin: std::borrow::Cow<'_, str> = if path_and_query.starts_with('?') {
        std::borrow::Cow::Owned(format!("/{path_and_query}"))
    } else {
        std::borrow::Cow::Borrowed(path_and_query)
    };
    let mut request = hyper::Request::builder()
        .method(instructions.method())
        .uri(origin.as_ref())
        .header("host", target.uri.authority().unwrap().as_str())
        .header("connection", "close");
    for (name, value) in credential_headers {
        request = request.header(name, value);
    }
    if !instructions
        .headers()
        .any(|(n, _)| n.eq_ignore_ascii_case("accept"))
    {
        request = request.header("accept", "application/json");
    }
    for (name, value) in instructions.headers() {
        request = request.header(name, value);
    }
    if input.is_some()
        && !instructions
            .headers()
            .any(|(n, _)| n.eq_ignore_ascii_case("content-type"))
    {
        request = request.header("content-type", "application/json");
    }
    let request = request
        .body(Full::new(
            input
                .as_ref()
                .map_or_else(Bytes::new, |p| Bytes::copy_from_slice(&p.body)),
        ))
        .map_err(|_| limits.error(605, "HTTP request failed"))?;
    let operation = async {
        let response = sender
            .send_request(request)
            .await
            .map_err(|_| limits.error(606, "HTTP response rejected"))?;
        // Defense in depth; the raw-head guard rejects before Hyper can hide
        // informational messages, normalize whitespace or remove framing fields.
        let status = response.status().as_u16();
        let (selection, semantic_status, empty) = instructions.responses.classify(status)?;
        let mut body = response.into_body();
        let mut result = Vec::new();
        if read_call.is_none() {
            result
                .try_reserve_exact(limits.body)
                .map_err(|_| limits.body_allocation_error())?;
        }
        while let Some(frame) = body.frame().await {
            let frame = frame.map_err(|_| limits.error(606, "HTTP body rejected"))?;
            match frame.into_data() {
                Ok(data) => {
                    let needed = result.len().saturating_add(data.len());
                    if needed > limits.body {
                        return Err(if read_call.is_some() {
                            CoreError::Binding(limits.size_context(
                                ErrorPhase::Binding,
                                608,
                                "body",
                                limits.body,
                                needed as u64,
                            ))
                        } else {
                            limits.error(608, "HTTP body limit exceeded")
                        });
                    }
                    if needed > result.capacity() {
                        // Geometric growth is capped by the receiver's policy.
                        // This original backing transfers with the value.
                        let capacity = result
                            .capacity()
                            .saturating_mul(2)
                            .max(needed)
                            .min(limits.body);
                        result
                            .try_reserve_exact(capacity - result.len())
                            .map_err(|_| limits.body_allocation_error())?;
                    }
                    result.extend_from_slice(&data);
                }
                Err(frame) => {
                    let trailers = frame
                        .into_trailers()
                        .map_err(|_| limits.error(606, "HTTP frame rejected"))?;
                    if trailers.keys().any(|name| forbidden_trailer(name.as_str())) {
                        return Err(limits.error(606, "HTTP trailer field rejected"));
                    }
                    // Trailer metadata never changes the primary media, status
                    // or Core result. Stock Hyper checked the shared raw limits.
                }
            }
        }
        if empty && !result.is_empty() {
            return Err(limits.error(606, "HTTP write response body rejected"));
        }
        Ok(crate::responses::HttpResponse {
            code: status,
            selection,
            status: semantic_status,
            empty,
            media: instructions.responses.media(selection)?,
            body: result,
        })
    };
    let mut operation = std::pin::pin!(operation);
    let mut connection = std::pin::pin!(connection);
    let mut driver_done = false;
    // The connection driver is polled here, never spawned or transferred.
    // Returning or dropping this future destroys the socket before settlement.
    poll_fn(|cx| {
        let mut driver_error = false;
        if !driver_done {
            match connection.as_mut().poll(cx) {
                Poll::Ready(result) => {
                    driver_done = true;
                    driver_error = result.is_err();
                }
                Poll::Pending => {}
            }
        }
        match operation.as_mut().poll(cx) {
            Poll::Ready(result) => Poll::Ready(result),
            Poll::Pending if driver_done => Poll::Ready(Err(limits.error(
                606,
                if driver_error {
                    "HTTP connection failed"
                } else {
                    "HTTP connection ended"
                },
            ))),
            Poll::Pending => Poll::Pending,
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, task::Waker};

    #[test]
    fn real_socket_ingress_shares_one_callback_credit_and_never_refills_wire() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let peer = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut bytes = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n".to_vec();
            bytes.resize(32769, b'1');
            socket.write_all(&bytes).unwrap();
        });
        tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .build()
            .unwrap()
            .block_on(async {
                let socket = TcpStream::connect(address).await.unwrap();
                let allowance = Arc::new(AtomicUsize::new(0));
                let mut ingress = Ingress {
                    socket,
                    read_call: None,
                    limits: ReceiveLimits::FINITE,
                    head: [0; METADATA_BYTES],
                    head_len: 0,
                    selection: None,
                    head_done: false,
                    wire: 0,
                    allowance: allowance.clone(),
                    write: false,
                    buffer_head: false,
                    responses: crate::responses::HttpResponses::default(),
                    write_eof: false,
                    head_sent: 0,
                };
                let mut storage = [0; 16384];
                let mut cx = Context::from_waker(Waker::noop());
                assert!(
                    Pin::new(&mut ingress)
                        .poll_read(&mut cx, &mut ReadBuf::new(&mut storage))
                        .is_pending()
                );
                assert_eq!(ingress.wire, 0);
                for callback in 1..=8 {
                    allowance.store(4096, Ordering::Relaxed);
                    let mut received = 0;
                    while allowance.load(Ordering::Relaxed) != 0 {
                        // Vary requested capacity so multiple reads must share
                        // the allowance, independently of Hyper's read strategy.
                        let capacity = if received == 0 { 17 } else { storage.len() };
                        let n = poll_fn(|cx| {
                            let mut output = ReadBuf::new(&mut storage[..capacity]);
                            match Pin::new(&mut ingress).poll_read(cx, &mut output) {
                                Poll::Ready(Ok(())) => Poll::Ready(output.filled().len()),
                                Poll::Ready(Err(e)) => panic!("unexpected ingress error: {e}"),
                                Poll::Pending => Poll::Pending,
                            }
                        })
                        .await;
                        assert!((1..=4096).contains(&n));
                        received += n;
                    }
                    assert_eq!(received, 4096);
                    assert_eq!(ingress.wire, callback * 4096);
                    if callback != 8 {
                        assert!(
                            Pin::new(&mut ingress)
                                .poll_read(&mut cx, &mut ReadBuf::new(&mut storage))
                                .is_pending()
                        );
                    }
                }
                allowance.store(4096, Ordering::Relaxed);
                assert!(matches!(
                    Pin::new(&mut ingress).poll_read(&mut cx, &mut ReadBuf::new(&mut storage)),
                    Poll::Ready(Err(_))
                ));
                assert_eq!(ingress.wire, 32768);
                assert_eq!(allowance.load(Ordering::Relaxed), 4096);
                // The byte beyond the lifetime wire ceiling stayed in the OS;
                // it was never received into parser/body backing.
                let mut byte = [0];
                let n = poll_fn(|cx| {
                    let mut output = ReadBuf::new(&mut byte);
                    Pin::new(&mut ingress.socket)
                        .poll_read(cx, &mut output)
                        .map_ok(|()| output.filled().len())
                })
                .await
                .unwrap();
                assert_eq!(n, 1);
            });
        peer.join().unwrap();
    }
}
