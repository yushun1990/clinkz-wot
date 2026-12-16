# Independently linked Consumers

## Ordinary Host consumption

`tests/host_thing.rs` uses the integrated public façade with HTTP and
`src/async_read.rs`. That UDP fixture uses a native echoed nonce and an
async-io UDP socket. The receive cell is lent through disposal of the checked value.
The fixture qualifies the reactor, media carrier and decoder layout during
installation, and acquires the receive cell on each Read. Its native nonce
isolates delayed replies when a successor reuses the same socket address
within the process.

```sh
cargo test --locked --manifest-path tools/architecture-fixtures/open-consumer/Cargo.toml --test host_thing
```

The datagram convention is scoped to this test transport. The test exercises
complete admission, authority by scoped name, worker refusal, rollback,
replacement and original-work settlement, and readiness with the caller parked.
The UDP compiler also lowers a bounded integer enum from resolved TD facts.
It retains the membership check in its entry and applies it to real peer
replies after the source and compiler are gone. The same regression has HTTP
decline that schema and uses a different HTTP Property on the same Thing.
The keyed loopback convention uses one byte in its native request header.
A worker confines each test credential and receive cell to its authenticated
operator and the configured peer. Two operators read the same Property on one
registration while the supervisor revokes one caller's disclosure.
That client revocation and the charge for fully transferred Read bodies
characterize the existing Host implementation. [WP-400](../../../docs/work-packages/WP-400-servient.md#manage-a-thing-by-name)
retires those expectations while preserving credential isolation, actual
loan ownership and scoped withdrawal.

## Caller-driven composition

This crate is a standalone Cargo workspace, excluded from root membership. Its
library authors a real non-HTTP finite datagram Binding through public Core and
Planning APIs. The native request is an owned variable `Vec<u8>` assembled by a
resumable byte-by-byte compiler. Its destructor, compiler callbacks, native
calls, validation and final socket disposal are independently observable.
The peer speaks `READ /temperature\n` and returns a JSON integer datagram; it
uses an actual loopback socket, not a synthetic Binding result.

Run from the repository root:

```sh
cargo test --locked --offline --manifest-path tools/architecture-fixtures/open-consumer/Cargo.toml -- --test-threads=1
cargo check --locked --offline --manifest-path tools/architecture-fixtures/open-consumer/Cargo.toml --no-default-features
cargo tree --locked --offline --manifest-path tools/architecture-fixtures/open-consumer/Cargo.toml --no-default-features --edges normal
```

The integration binary composes this Binding and the existing HTTP participant
through one public TD-based preparation path. Its separate installer checks the
actual executor and services. The offline case drops the TD, profile and compiler
before provisioning independent UDP executors. Both install the same definition
and use independent instance authority and capacity. Other cases exercise
per-operation support, ambiguity, selectors, schema/security refusals, source-free
funding, typed/static generic registration, failed/cancelled compilation, invalid
artifacts, bounded lifetime, actual allocator refusal, service/configuration loss,
late/unread results, replacement and pending/failed cleanup. Failure-path
artifact destructors must observe their original byte funding; oversized
alternatives retain per-operation unsupported/selector reports; rotating runtime
priority must progress independent I/O and cleanup with one native credit. The library's normal
`--no-default-features` graph has no TD/Planning/compiler dependency. Dev-only
integration participants are deliberately outside that normal graph.

The datagram mapping and integer codec are test participants, not a production
protocol or general JSON/schema implementation. The Host runtime is manually
progressed. These checks do not qualify notification I/O, SSE, constrained device
execution, authentication, every DataSchema assertion, or package/release gates.

The same compiler/finite owner also executes explicitly synchronous Actions with
separate input/output type schemas, including a Property and Action sharing a
name. `tests/support/composition.rs` authors a separate raw observation Binding
over a shared real datagram socket. One independent Consumer authority fences
both lifecycles while local facet close and sibling native ownership remain
independent. These are test protocols, not new production Bindings or TD-qualified
notification support. The moved notification lifecycle regressions run in
`clinkz-wot-servient-finite`, with Core/Foundation as the only normal project
dependencies. HTTP SSE is deferred.

`tests/event_selection.rs` registers the independent TCP and UDP Event
transports from `src/event.rs` together. The runtime-only library also builds
their concrete selected output. Enabling `prepare` adds the native Form
compilers. [Heterogeneous Event evidence](../../../docs/evidence/consumer-notification-composition.md#heterogeneous-event-selection)

`tests/notification.rs` prepares an Event with a `dataResponse` schema through
the public typed notification registry and destroys TD/registry owners before
execution. Its in-memory response-capable Binding verifies that the composed
`decline_response` path retains pending reply ownership, data and funding, then
permits advance and the next Event without a send or subscription stop. Required
and already submitted responses remain non-declinable. The in-memory test exercises
the composed API and original response lifetime.

The downstream observation Binding also implements the typed notification
preparation facet. Its TD-selected observable Property receives a real datagram
after the source TD and registry are dropped, through captured value validation
and Property operation authorization. This is external Binding SPI evidence;
the test protocol remains unqualified for production use.


`tests/action.rs` implements the new continuing Action preparation and native
facets entirely outside the workspace. Different invoke/control Binding types
execute real datagrams with an opaque token after the source TD/compilers disappear.
One TD Form describes all three operations, with independently selected mappings.
The tests cover pending/query/cancel/completion, zero-credit progress and blocked/
failed cleanup around a late invalid output. They retain first local cause,
validation/native evidence and original funding through settlement and final local
socket disposal. The test protocol makes no production interoperability claim.


`tests/support/collection_write.rs` joins a TD-prepared selected-write Consumer
and a raw finite Producer over the fixture's GROUP/REPORT datagram protocol.
Independent member schemas, native member statuses (including zero), mixed
completion/rejection/uncertainty, atomic refusal, original-set mismatch,
cancellation/revocation, retained charges and final socket reuse challenge the
shared result contract. The concrete JSON codec supplies bounded selected-map
validation. The Producer is deliberately raw: this is public SPI and real-I/O
evidence, not complete TD Producer qualification, WebDAV or a production mapping.
The HTTP joined slice supplies TD qualification evidence for its own PUT/204 subset.
