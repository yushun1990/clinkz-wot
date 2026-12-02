# Consumer notification composition evidence

The neutral and downstream suites exercise the retained Property and Event paths.
Contracts remain in [Planning](https://github.com/yushun1990/clinkz-wot/blob/e38521a7fd1c7b4ef3707abcbe0315c12d584ad1/docs/spec/planning.md#open-consumer-notification-preparation),
[Core](../spec/interaction-core.md),
[Runtime Safety](https://github.com/yushun1990/clinkz-wot/blob/e38521a7fd1c7b4ef3707abcbe0315c12d584ad1/docs/spec/runtime-safety.md#notification-associations-and-conversation-capacity)
and [Foundation](../spec/foundation.md). Decision alternatives are recorded in
[topic 0123](../../workspace/0123-consumer-notification-association-capacity.md).

## Selective migration from the superseded implementation

PR #316 closed without merging. Its final revision is
`c0534c3647c128204a13d11d84cd78bf3c03081d`. The code and tests at that
revision are available for selective migration under the demand-driven contract.

| What to preserve | Implementation and regression evidence at the archived revision |
| --- | --- |
| Consume an exposed identity even when establishment refuses. Preserve stop versus revocation order between drives and allow passive fencing during callbacks. | [Archived implementation diff](https://github.com/yushun1990/clinkz-wot/compare/8a7f21bc593e25ea1e4eef44614170753809f9e1...c0534c3647c128204a13d11d84cd78bf3c03081d) · [Refused identity](https://github.com/yushun1990/clinkz-wot/blob/c0534c3647c128204a13d11d84cd78bf3c03081d/servient/finite/tests/notification.rs#L1642) · [Cause order](https://github.com/yushun1990/clinkz-wot/blob/c0534c3647c128204a13d11d84cd78bf3c03081d/servient/finite/tests/notification.rs#L2185) |
| Bound each visit. A stalled reply cannot hide grant withdrawal or an observed native fault. Keep the exact reply and its data across retirement, including after local release. | [Backing and bounded progress](https://github.com/yushun1990/clinkz-wot/commit/a5b83d930b3b5682a447a8787da05a9a57a59659) · [Stalled reply](https://github.com/yushun1990/clinkz-wot/blob/c0534c3647c128204a13d11d84cd78bf3c03081d/servient/finite/tests/notification.rs#L2314) · [Original member response](https://github.com/yushun1990/clinkz-wot/blob/c0534c3647c128204a13d11d84cd78bf3c03081d/tools/architecture-fixtures/open-consumer/tests/notification.rs#L1497) |
| Withdrawal ends permission for fresh dispatch. Back an accepted mapped operand through its actual last use. | [Original operand backing](https://github.com/yushun1990/clinkz-wot/blob/c0534c3647c128204a13d11d84cd78bf3c03081d/servient/finite/tests/notification.rs#L1531) · [Accepted control contract](../spec/binding-spi.md#notification-reception-and-control) |
| Release execution and validator backing at last use. A held report retains its own identity, coordinate and capacity through disposal. | [Report capacity](https://github.com/yushun1990/clinkz-wot/blob/c0534c3647c128204a13d11d84cd78bf3c03081d/servient/finite/tests/notification.rs#L2100) · [Validator release](https://github.com/yushun1990/clinkz-wot/blob/c0534c3647c128204a13d11d84cd78bf3c03081d/servient/finite/tests/notification.rs#L2990) · [Thing-root preparation at the measured peak](https://github.com/yushun1990/clinkz-wot/blob/c0534c3647c128204a13d11d84cd78bf3c03081d/protocol-bindings/protocols/mqtt/tests/notification_composition.rs#L587) |

[#320](https://github.com/yushun1990/clinkz-wot/issues/320) carries the remaining
cases to the new handoff and operand lifetimes. The prototype's
FIFO, overflow slot, whole-root loan, combined close/control and handwritten
MQTT mechanics are superseded. Two counterexamples remained at its final
revision. A duplicate stop could rewrite the original settlement. A
same-filter successor could acquire its predecessor's data or loss before it
was eligible. The first belongs in neutral retirement tests, the second in SDK
qualification. [Duplicate stop](https://github.com/yushun1990/clinkz-wot/pull/316#discussion_r4725858727) ·
[Successor ingress](https://github.com/yushun1990/clinkz-wot/pull/316#discussion_r4725858725)

## Retained lifecycle evidence

Two cases adapted from #316 exercise passive stop during a policy callback
while mapped cancellation is refused with its original input, and original
occurrence and reply backing through retirement after native data validation
fails. The downstream Event selection suite carries the cross-registry service
funding regression. Adding 60,000 bytes of data service backing increases
only the original service charge as two independently prepared definitions
retain it. Both original and preparation accounts return to baseline on
disposal. [Neutral lifecycle tests](../../servient/finite/tests/notification.rs) ·
[Downstream accounting test](../../tools/architecture-fixtures/open-consumer/tests/event_selection.rs)

The downstream Event fixture changes prepared codec bounds, native support
and access declarations before subscription admission. Refusals preserve the
original service, preparation, instance and capacity accounts. If an admitted
conversation observes drift before native start, restoring the declaration
leaves it fenced with its original cause and no native start.
[Pre-start declaration regression](../../tools/architecture-fixtures/open-consumer/tests/notification.rs)

The pre-cutover revision records the real-broker results for native sharing,
replacement and per-member policy. [Pre-cutover Host evidence](https://github.com/yushun1990/clinkz-wot/blob/66bae6e0cecc77c73248702931e5feb2851ccf13/docs/evidence/consumer-notification-composition.md#pre-cutover-host-evidence) ·
[SDK qualification cases](../work-packages/WP-600-protocol-bindings.md#mqtt-withdrawal-and-sdk-qualification)

The raw reply-owner counterexample refuses at acceptance, queued delivery, response
admission and delayed response send, including required replies. Zero cleanup credit
and pending native retirement retain the original payload/reply and submitted
response, with no send and no new candidate acquired. Retirement progresses without
codec/authorization credit; only subsequent paid disposal releases the payload.
A later allowed Event and reply use the same conversation. A separate native
retirement-error case fences on that actual failure and keeps the original job
through eventual cleanup. Another case withdraws the continuing grant inside an
occurrence policy callback: fresh Maintain refuses both staged and queued handoffs,
even when the item callback returned RejectOccurrence.

The response-validation regression mutates the prepared data service's work
declaration inside its actual JSON validation callback, both for valid and invalid
caller payloads. The observed mismatch fences the original conversation. Restoring
the declaration cannot reenter validation, expose/advance the occurrence or submit
the response. Ordinary malformed input and short codec credit instead leave the
same conversation Active. The exact refused caller payload is returned; zero-credit
and pending cleanup retain the original occurrence/reply and bank reservations.
Final retirement sends nothing, releases the reply once and retains the original
first cause. The regression failed before the correction: state remained Active.
An independently supplied review probe likewise changed from Active/retry accepted/
one send to Closing/retry refused/no send.

Adjacent raw counterexamples distinguish identical `CoreError` categories carrying
input/work versus dependency origin before native polling. They also reject response
validation after synchronous stop or native pairing loss, restore the pairing and
attempt retry. Both paths fence immediately and retain the original input, first
cause and reply/payload cleanup owners. Admission, cancellation and owned-native-data
validation retain their existing refusal or fatal-cleanup semantics.

The [raw lifecycle suite](../../servient/finite/tests/notification.rs) retains its
original regressions for original identities, independent permissions/stop, loss,
queue/late handoff, response cardinality, pending/error retirement, prepaid cleanup
and finite local abort.

The [independent Cargo-linked fixture](../../tools/architecture-fixtures/open-consumer/tests/notification.rs)
retains its structured four-role and exclusive response-owner regressions. Its
additional delayed-response case checks that response admission and subsequent
send authorization receive the original Event coordinate. A later denial sends
nothing and retires the original reply and payload. Independent datagram
composition exercises real downstream I/O.

Run the retained tests and checks.

```sh
cargo test --locked -p clinkz-wot-core -p clinkz-wot-planning -p clinkz-wot-servient-finite
cargo test --locked --manifest-path tools/architecture-fixtures/open-consumer/Cargo.toml
tools/check-design-artifacts.sh
cargo check --locked -p clinkz-wot-core -p clinkz-wot-planning -p clinkz-wot-servient-finite --no-default-features
```

Remaining architectural gaps include authenticated occurrence provenance with an
actual mapping/verifier and retained original trust/dependency context, including
forged/absent/ambiguous/stale evidence tests; changed-description/endpoint native
lowering reuse; constrained notification execution and authority wake integration.
The separate [continuing Action increment](consumer-action-composition.md)
addresses its F2/F3 and independent-capacity handoff.

## Heterogeneous Event selection

One downstream application registers two independently implemented Event Bindings.
The stream subscriber opens a TCP connection and receives one-byte frames.
The datagram subscriber registers its ephemeral UDP port and can decode a hex-coded
occurrence before the data service validates the JSON integer. At the same
dual-listening test endpoint either implementation can qualify a Form without
a subprotocol. Pinning the provider executes its native control at its peer.
[Peer implementations](../../tools/architecture-fixtures/open-consumer/src/event.rs)

The public preparation tests execute the preferred stream Form and the later
coded datagram Form in both registration orders. Removing the earlier Form's
NoSec service makes the later Form win. Revoking the stream instance closes
its connection while the datagram instance receives another validated value.
Its mapped cancellation reaches the original peer and releases the port.
The same fixture exercises missing data, competing providers, a reload during
qualification, a new competitor after selection, short work and overlapping
mapping capacity. Original banks return to baseline on refusal and final release.
[Selection and execution tests](../../tools/architecture-fixtures/open-consumer/tests/event_selection.rs)
