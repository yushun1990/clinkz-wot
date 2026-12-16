# Deferred Host Zenoh Consumer query ownership

Status: DISCUSSING — deferred protocol qualification

[WP-600](../docs/work-packages/WP-600-protocol-bindings.md#deferred-bindings-and-removal-boundary)
defers Zenoh and pico. Host HTTP/HTTPS is the first production delivery.
The [old owner study](../docs/work-packages/WP-600-host-zenoh-owner-decision.md)
and [SDK probe](https://github.com/yushun1990/clinkz-wot/blob/5091685/tools/architecture-fixtures/host-zenoh-owner/README.md)
show why counting active Reads missed outstanding work. A final reply
left its timeout task alive. After an abandoned close, a successful retry
could skip the original join.

If this Binding is selected, establish where actual input bytes and queued
jobs are bounded, how final Drop avoids blocking the driver and how original
close, abandonment and callback retirement work while siblings continue.
[Foundation](../docs/spec/foundation.md#host-allocation-and-environment-failure-scope)
defines the supported failure boundary. [Physical retirement](../docs/spec/binding-spi.md#physical-retirement)
requires last use or acknowledged transfer of the complete obligation.

The pinned SDK observations below leave that qualification unresolved.
The proposed SDK patch, recoverable allocation throughout the SDK, session
epochs, process isolation and the old Property Read admission and test
sequence impose no Engine prerequisite.

## Authority and predecessors at `6185e2af`

The Consumer Read [gate](../docs/work-packages/consumer-property-read-architecture-gate.toml)
and [Runtime acceptance](https://github.com/yushun1990/clinkz-wot/pull/171#pullrequestreview-5514507904)
covered a finite mock author. These were the inputs to that investigation.

| Predecessor boundary | Authoritative evidence owners |
| --- | --- |
| Complete borrowed TD inspection and semantic lending; call values/response predicate | `WP-100-consumer-borrowed-td-admission.toml`, `WP-100-consumer-call-values-response-validation.toml` |
| Selected request, closed compiler support, all-readable aggregate and unique owned output/root | `WP-200-consumer-property-read-planning-selection.toml`, `WP-200-consumer-compiler-support.toml`, `WP-200-consumer-property-read-aggregate.toml`, `WP-200-consumer-output-ownership.toml` |
| Installed normal/late result seal, complete Consumer-only registration and recoverable Host call backing | `WP-300-consumer-property-read-binding-execution.toml`, `WP-300-consumer-only-registration.toml`, `WP-300-consumer-host-call-construction.toml` |
| Publication, one generation/call, exact local/parent capacity, manual cancellation and reclamation | `WP-400-consumer-property-read-runtime.toml` |

The [package index](../docs/work-packages/index.toml) classifies these
tranches as historical. Their call and queue limits could not certify
constructor, callback, backing or Drop behavior inside the SDK.

## Binding and SDK evidence at the investigation revision

- `protocol-bindings/protocols/zenoh/src/protocol_binding.rs` returns legacy
  `Arc<dyn clinkz_wot_core::ClientBinding>` components, not the target
  `clinkz_wot_core::binding::ClientBinding`/complete Consumer registration.
  `zenoh.rs::invoke` validates TD/Form again and consults a pointer-keyed Form
  cache. `runtime/pool.rs` lazily opens and retains sessions by authority.
  These edges cannot be the target path.
- `runtime/zenoh.rs::get` starts a query with `builder.wait()`, waits with
  `recv_timeout`, copies the sample into infallibly allocated payload storage,
  and returns an output. It retains no generation-bearing query cleanup call.
  `selector.rs` also uses infallible variable String backing. Replacing those
  edges is necessary implementation work; API naming alone is not the blocker.
- `tests/target_property_read_feedback_probe.rs` defines its target compiler
  and Host/static server in the test file. Its compiler accepts ProducerRoute
  only. Its client uses raw SDK queries. The seven real-network cases reaffirm
  route/permit/carrier ownership, not production Consumer qualification.
- `Cargo.lock` pins Zenoh 1.9.0, checksum
  `85e22d7002ac149ef17fe400bb40a267ebbba40a83413bab03da7762256fa94e`.
  The published crate's VCS revision is
  `81c6c933b6e41d72a05f04c4442ef57717ddc72b`. The following findings use that
  source, not a later SDK.

In the pinned
[query builder](https://github.com/eclipse-zenoh/zenoh/blob/81c6c933b6e41d72a05f04c4442ef57717ddc72b/zenoh/src/api/builders/query.rs#L380),
`IntoFuture` constructs `Ready(self.wait())`; `await` does not defer query
submission into cooperatively polled steps. The same is true of the open
builder. Moving these expressions into a boxed async block defers invocation
but does not bound the synchronous work it eventually executes.

In the pinned
[session query implementation](https://github.com/eclipse-zenoh/zenoh/blob/81c6c933b6e41d72a05f04c4442ef57717ddc72b/zenoh/src/api/session.rs#L2660),
each query spawns a session-owned timeout task. Its token is a child of the
session task controller. A final reply removes QueryState; it does not signal
that task. With no further query state, the task still sleeps until its timeout
or session termination. Dropping a default FIFO receiver does not remove
QueryState. The query cancellation API is feature-gated `unstable`, currently
disabled; it removes query state but does not itself cancel/join the timeout
task. Enabling it alone cannot close this finding.

The default FIFO is count-bounded but its callback uses blocking `send`; an
item bound is not a byte bound or a nonblocking overflow policy. Default
consolidation can retain replies. These mechanisms require explicit policy and
physical accounting, including payload/media growth, before a new client is
eligible. The probe below disables consolidation and drains every reply, so
neither mechanism explains away its retained task tail.

The first fully driven `Session::close` clears query state and awaits session
task termination. It defaults to no callback wait; callback/get/reactor jobs
also need their own quiescence proof. The close implementation takes the
session primitives before its await. If that original future is abandoned or
times out, a later close can return without repeating its join. Retain the
original close owner and its capacity until actual retirement or truthful
residual; `Ok(())` from a retry, `Drop` or `is_closed()` cannot replace that
evidence. The close timeout and the admitted cancellation-drain policy must
also agree. A session clone inside a call does not grant authority to close
other users' Consumer or Producer work. These are qualification cases for
every session-based alternative, including an epoch owner.

## Minimal reproduction and limits

The complete disposable probe is below. It uses only public SDK APIs and never
implements an engine binding or fabricates an engine request. Every receiver
reaches disconnection and is destroyed before the next query starts. All 201
queries finish before the 30-second SDK timer; one warmup is outside the delta.
The local case has no matching queryable. The network case uses two sessions
connected through a loopback TCP socket and checks exactly one successful reply
per query.

Rust 1.99.0, x86_64-unknown-linux-gnu, System allocator, locked default Zenoh
features, with multicast/gossip disabled:

| Mode | Live bytes after warmup | After 100 more | After 200 more | After client close |
| --- | ---: | ---: | ---: | ---: |
| Local | 64,959 | 115,551 | 166,175 | 59,599 |
| TCP round trip | 458,011 | 508,659 | 559,283 | 155,850 |

The local increments are 50,592/101,216 bytes; TCP increments are
50,648/101,272. These are process-wide requested live heap bytes, not an exact
task Layout, an engine account measurement, a leak claim or a universal SDK
footprint. TCP close also retires transport storage while the server remains
live. Source inspection identifies the retained timeout tasks; the experiment
falsifies the claim that sequential terminal query receivers imply bounded
one-call physical retention. The tasks may eventually expire normally. That
does not supply a reusable capacity reservation in the current binding. A
separate, bounded epoch reservation can cover these tasks until whole-epoch
retirement without observing each task individually.

### Probe source

```rust
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicI64, Ordering},
    time::{Duration, Instant},
};
use zenoh::{Wait, query::ConsolidationMode};

struct Meter;
static LIVE: AtomicI64 = AtomicI64::new(0);
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            LIVE.fetch_add(l.size() as i64, Ordering::SeqCst);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as i64, Ordering::SeqCst);
        unsafe { System.dealloc(p, l) };
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            LIVE.fetch_add(n as i64 - l.size() as i64, Ordering::SeqCst);
        }
        q
    }
}
#[global_allocator]
static METER: Meter = Meter;

fn drain(session: &zenoh::Session, network: bool) {
    let replies = session
        .get("wp600/query-tail")
        .consolidation(ConsolidationMode::None)
        .timeout(Duration::from_secs(30))
        .wait()
        .unwrap();
    let mut count = 0;
    loop {
        match replies.recv_timeout(Duration::from_secs(1)) {
            Ok(Some(reply)) => {
                assert!(reply.result().is_ok());
                count += 1;
            }
            Ok(None) => panic!("query did not finalize within one second"),
            Err(_) => break,
        }
    }
    assert_eq!(count, usize::from(network));
}

fn main() {
    let network = std::env::args().any(|a| a == "--network");
    let started = Instant::now();
    let mut config = zenoh::Config::default();
    config.insert_json5("mode", "\"peer\"").unwrap();
    config
        .insert_json5("scouting/multicast/enabled", "false")
        .unwrap();
    config
        .insert_json5("scouting/gossip/enabled", "false")
        .unwrap();
    config.insert_json5("listen/endpoints", "[]").unwrap();
    let mut server = None;
    let mut queryable = None;
    if network {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("tcp/127.0.0.1:{}", listener.local_addr().unwrap().port());
        drop(listener);
        let mut server_config = config.clone();
        server_config
            .insert_json5("listen/endpoints", &format!("[\"{endpoint}\"]"))
            .unwrap();
        let s = zenoh::open(server_config).wait().unwrap();
        queryable = Some(
            s.declare_queryable("wp600/query-tail")
                .callback(|query| {
                    query.reply("wp600/query-tail", "ok").wait().unwrap();
                })
                .wait()
                .unwrap(),
        );
        config.insert_json5("mode", "\"client\"").unwrap();
        config
            .insert_json5("connect/endpoints", &format!("[\"{endpoint}\"]"))
            .unwrap();
        server = Some(s);
    }
    let session = zenoh::open(config).wait().unwrap();
    std::thread::sleep(Duration::from_millis(500));
    // Every query receiver is fully drained and destroyed before the next starts.
    drain(&session, network);
    std::thread::sleep(Duration::from_millis(100));
    let base = LIVE.load(Ordering::SeqCst);
    for _ in 0..100 {
        drain(&session, network);
    }
    std::thread::sleep(Duration::from_millis(100));
    let first = LIVE.load(Ordering::SeqCst);
    for _ in 0..100 {
        drain(&session, network);
    }
    std::thread::sleep(Duration::from_millis(100));
    let second = LIVE.load(Ordering::SeqCst);
    assert!(started.elapsed() < Duration::from_secs(30));
    session.close().wait().unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let closed = LIVE.load(Ordering::SeqCst);
    println!(
        "network={network} base={base} after100={first} after200={second} closed={closed} delta100={} delta200={} recovered={}",
        first - base,
        second - base,
        second - closed
    );
    if let Some(q) = queryable {
        q.undeclare().wait().unwrap();
    }
    if let Some(s) = server {
        s.close().wait().unwrap();
    }
}
```

### Reproduction command

Run at the repository root. The command extracts only the probe above into a
temporary directory, builds the existing backend with the repository lock and
discovers the exact SDK rlib from Cargo's artifact messages. It writes no
repository source or lockfile.

```sh
CARGO_INCREMENTAL=0 python3 - <<'PY'
import json, pathlib, subprocess, tempfile
topic = pathlib.Path("workspace/0083-host-zenoh-consumer-query-ownership.md")
source = topic.read_text().split("\x60\x60\x60rust\n", 1)[1].split("\x60\x60\x60", 1)[0]
build = subprocess.run([
    "cargo", "build", "--locked", "--offline", "-p",
    "clinkz-wot-protocol-bindings-zenoh", "--message-format=json",
], check=True, text=True, stdout=subprocess.PIPE)
artifacts = [json.loads(line) for line in build.stdout.splitlines() if line.startswith("{")]
sdk = next(pathlib.Path(p) for a in artifacts
           if a.get("reason") == "compiler-artifact" and a["target"]["name"] == "zenoh"
           for p in a["filenames"] if p.endswith(".rlib"))
with tempfile.TemporaryDirectory(prefix="wp600-query-tail-") as folder:
    folder = pathlib.Path(folder)
    rs, binary = folder / "probe.rs", folder / "probe"
    rs.write_text(source)
    subprocess.run(["rustc", "--edition=2024", str(rs), "-o", str(binary),
                    "-L", f"dependency={sdk.parent}", "--extern", f"zenoh={sdk}"], check=True)
    subprocess.run([str(binary)], check=True)
    subprocess.run([str(binary), "--network"], check=True)
PY
```

## Bounded reusable-session discriminator

[The independent review's disposable reproducer](https://github.com/yushun1990/clinkz-wot/pull/174#pullrequestreview-5515584302)
uses the probe's allocator, drain function, configuration and locked SDK. A
local reproduction at `bb723a6fd88d401d4f10a8b3655e0df5e5609a27` completed 1,024
reads in each local/TCP mode across 32 Consumer epochs, all before the first
30-second timeout. Each epoch starts with K=32 submission credits. A credit is
consumed before SDK get and never restored on a receiver result or deadline.
Ten attempts at saturation return the identical test input without another get.
The next epoch opens only after successful close and destruction of the previous
session. The separate Producer queryable remains usable after all TCP epochs.

| Mode | Closed live bytes at epoch 15 | At epoch 31 |
| --- | ---: | ---: |
| Local | 48,512 | 48,512 |
| TCP | 145,070 | 145,070 |

At most K queries are submitted per epoch, so the inspected path can create at
most K timeout tasks even if none expire. Whole-epoch retirement can therefore
acknowledge those tasks together; per-query SDK joins or an SDK correction are
optional alternatives. The measurements are process-wide requested live bytes,
not a production byte ceiling. This discriminator supplies no callback/job
quiescence, hostile-input bound, recoverable backing, registration shutdown or
final-root residual proof. Those obligations remain open for production.

## Historical alternatives for the pinned SDK

Decide the concrete **query plus session-work owner**, its supported deployment
configuration and its actual release barrier before writing a production
adapter. Preserve the accepted request/seal/first-cause/lease/cleanup contracts.

| Alternative | Assessment |
| --- | --- |
| Wrap the legacy transport in HostBindingCall | Rejected: retains TD/Form re-entry, blocking execution, infallible variable backing and no full query-work owner. |
| Use SDK get/open `await` and drop the future/receiver on cancellation | Rejected: eager synchronous resolution and retained session tasks remain. |
| Limit active calls to one, cap FIFO items, shorten timeout, or add a grace sleep | Rejected as the ownership proof: repeated terminal calls retain overlapping timer work; elapsed time is not acknowledged destruction. Shorter timeout alone supplies no declared maximum outstanding work or admission enforcement. |
| Retain one reusable Consumer session epoch with K submission credits; debit before each SDK get, backpressure at K and replenish only after complete epoch retirement | Credible narrower candidate, supported by the discriminator above. SDK tail credits remain consumed across successful reads and deadlines. Retain actual registration/epoch ownership and original accounts through session-task, callback and reactor-job quiescence. Physical byte/input bounds, opening/rotation, failed or abandoned close and finite registration shutdown/Drop still require qualification. No per-query retirement hook or SDK change is inherently needed. |
| Own an exclusive session with each call; use a declared bounded protocol reactor for synchronous SDK work and await complete retirement | Alternative equivalent to an epoch with K=1. It also needs callback/job quiescence, truthful close failure/residual and physical bounds; measure per-read connection cost. The evidence does not establish that every read needs its own session. |
| Retain a reusable session with bounded permits returned on individually acknowledged query/task retirement, possibly via a pinned SDK correction | Optional finer-grained alternative if it supplies actual retirement and enforceable input/byte bounds. A fabricated side table or polling a deadline is insufficient. Compare its SDK/dependency cost against whole-epoch retirement; it is not a requirement for all reusable owners. |
| Relax boundedness or treat SDK memory/tasks as outside binding accounting | Rejected under current authority. That would require an explicit architecture decision and affected evidence review. |

A bounded reactor may advance protocol I/O and wake the engine; it receives no
TD, selector, handler dispatch or publication authority. Naming a worker does
not establish complete ownership, recoverable construction, a join barrier or
reserved capacity. Compare these candidates before choosing one. The concrete
decision must identify which state is call-owned, registration-owned, shared
SDK infrastructure or residual, who charges each physical allocation, and what
acknowledges its final release. A shared-session close must never serve as a
per-call cancellation mechanism affecting a sibling role. Epoch submission
credits and their SDK backing are distinct from the Runtime's reusable semantic
call opportunity: terminal call acknowledgement may free that opportunity while
the original registration/epoch charge stays held. A candidate must bind both
lifetimes to actual owners and prevent new epoch admission until full retirement.
The retired Runtime assumed bounded registration destruction. A future
Binding still needs to demonstrate shutdown and abandonment on its actual
driver.

## Historical production proposal

The proposed experiment paired a Host Consumer with a promoted Producer
route on TCP. After discarding the source TD, it would read two Properties
through non-first Form choices, then test repeated use and retirement.
A raw SDK responder could isolate SDK behavior but could not demonstrate
both production roles.

The [original qualification proposal](https://github.com/yushun1990/clinkz-wot/blob/8d6c15903f542ba32afc599e542defd1ce9b45fa/workspace/0083-host-zenoh-consumer-query-ownership.md)
listed six prospective evidence keys, predecessor checks and admission
steps for this candidate. They belong to that retired path. Preserve the
discriminator if Zenoh is selected again. Repeat prompt completions
within one timeout window, withhold retirement of the original callbacks
and observe whether new work remains bounded through close and abandonment.
