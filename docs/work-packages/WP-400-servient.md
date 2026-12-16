# WP-400 — Servient admission, management and accepted work

Execution uses WP-100 and WP-300. The integrated façade additionally composes
Preparation and optionally Discovery. Each admitted Thing has a scoped
management address and each accepted obligation keeps its original identity.
[Servient safety](../spec/runtime-safety.md) · [Module dependencies](../architecture/20-module-boundaries.md)

## Manage a Thing by name

The [Host baseline](https://github.com/yushun1990/clinkz-wot/blob/efd1a36ba82795184fd188ae65688c3c305f30f4/servient/finite/src/host_consumer.rs)
installs complete Read interfaces and recovers managed Things by alias or
TD ID. `ConsumerScope` owns the namespace. A refused candidate preserves
the incumbent and returns its definition. Removal wakes parked Reads under
peer silence. Shutdown and last manager drop fence all names before waking
waiters or disposing of workers. Retain these behaviors and the ordinary
[HTTP example](../../protocol-bindings/protocols/http/examples/read_property.rs).
The [API inventory](../api-ownership.csv) records the current exports and
their migration. The following changes supersede the conflicting expectations
in the [Host tests](../../tools/architecture-fixtures/open-consumer/tests/host_thing.rs).

1. **Remove client authority from Read.** Delete `ConsumerClient`, its façade
   export, `client`, `client_for`, `revoke` and access checks on lookup,
   listing, accepted work, `ReadCall`, `ReadSend` and disclosure that exist
   only for that client. Migrate callers to scope management and views bound
   to the original admission. The registration use of `ReadGate` still
   protects a real lifecycle boundary. Keep that fence, actual worker
   validity and request-specific credential selection. Replace tests
   of client revocation with independent calls using different credentials,
   a fixed grant with no policy callback, and the [two recipient cases](../architecture/10-primary-data-flows.md#a-locally-exposed-intermediary)
   where those restrictions apply. Exercise lookup after view drop,
   conditional replacement, stale views, shutdown during qualification and
   withdrawal between start and parking. Keep driving or drop parked futures.
2. **Separate Read results from live work.** `PropertyValue`, also embedded
   in a declared `ReadFailure`, currently retains a scope slot and both
   participation senders for owned and loaned bytes alike. Migrate the
   Binding handoff and these carriers together. With one live slot, retain an
   owned HTTP 200, a declared 422 body and a final failure across replacement.
   Read again, drain the displaced registration and shut down while keeping
   the snapshots readable with their own media, IDs and evidence.
   Separately hold a UDP loan through removal. Check the occupied cell,
   stable bytes, original drain and last release. Hold a callback and drop
   the answer to show which owner still prevents reuse. Preserve [existing claims during cutover](../spec/foundation.md#migration-of-existing-limits).

As management expands to Producers, repeat listing, removal and replacement
with anonymous Things and the same ID in consumed and exposed scopes.
Migrate callers directly and retire obsolete exports and expectations in
the same change. [Scoped management](../spec/runtime-safety.md#scoped-thing-addressing)

## One Host registration for a Read and a continuing Action

Build on the revised Read lifetime. The baseline `ReadTarget` and
`ReadDefinition` reject the mixed individual. The lower-level
[`ConsumerActionRegistry`](../../planning/src/open_consumer/action.rs)
selects one Action separately. Its [caller-driven installation](../../servient/finite/src/consumer_action.rs)
has its own instance, clock and driving contract. Attaching those entries
individually cannot establish whole-Thing admission.

### Reuse from the mixed Host experiment

[PR #350 at `6f55609d`](https://github.com/yushun1990/clinkz-wot/tree/6f55609d6acd366cf4eed44c2e0ea68ba103d497)
is implementation evidence for a bounded integer convention with fixed
explicit controls. Port capabilities and regression cases selectively.
Its assignment and lifetime contracts require revision before integration.

| Capability to preserve | Migration and evidence |
| --- | --- |
| One effective individual, closed definition, one scoped commit | Extend the [mixed preparation](https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/planning/src/host_consumer.rs) and [installation](https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs) cases under WP-200. Omit `MixedPair`, `with_pair`, `ConsumerWorkers::pair` and the nested `qualify_pair` walk. Replace mandatory pair rejection with independent providers and real shared-resource tests. Keep rollback when a late qualification invalidates an earlier worker. |
| Named async Invoke and independent Query and Cancel on the issued job | Retain [control ordering](https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer/action.rs), delayed native attribution, reentry and [silent-peer tests](https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/support/host_action.rs). Omit `ClientAccess`, all three revokers including `revoke_sends` and `revoke_disclosure`, and client watches, pins, broadcasts, timestamps and race cases. Preserve registration and job stops, close versus expiry on a delayed poll, and real destination and disclosure restrictions. |
| Settlement, original callback custody and late acceptance | [`ControlResult` and accepted `ActionFailure`](https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs) retain the exchange and job. Split snapshots from live rights. Preserve the capability behind `continuing()` and later evidence. Remove duplicate receipt publication and checks that only supervise a conforming callback. Retain checks of new or independently varying outputs and authoritative job transitions. |

Exercise a Read while a Query is outstanding on the same installed Thing
after dropping its source and compiler. Demonstrate the [qualified control schedule](WP-300-bindings.md#explicit-action-controls).
With one Query slot, retain a Pending answer, malformed-reply failure or
pre-send timeout and successfully Query again after actual exchange release.
Retain a Cancel acknowledgement and repeat a local terminal Query without
a new send or live permit. Hold these snapshots across job release, removal
and shutdown. Separately hold a native callback beyond answer drop and
verify drain waits for that callback.

Before changing late recovery, specify who can recover a timed-out Invoke's
only receipt, the retention interval and disposal on abandonment. Exercise
late acceptance, eligible retrieval, an ineligible handoff after replacement,
unchanged first disposition, no replay and final release. Compare using the
original receipt directly with separate bounded storage only if needed.

The experiment's single Action provider, mandatory overlap, one send and
particular acknowledgement and terminal rules qualify that convention
alone. Keep manual HTTP, broader data and split-provider controls and
caller-owned execution until successors cover those capabilities.
[Remaining callers](WP-000-foundation.md#remaining-callers-of-legacy-accounting)

## Public finite publication, acceptance and retirement

Accept authored or completed descriptions and behaviors. Stage closed,
establish final public facts, and retain the rollback owner through local
commit. Exercise an assigned endpoint, late collision, a coexisting incumbent
and two concurrent candidates. Make the committed descriptive inputs available
for authorized on-demand construction. On caller-driven publication with
zero turn allowance, observe zero native setup and no route staging. [Empty-turn correction](https://github.com/yushun1990/clinkz-wot/pull/345#discussion_r4822082263) · [Local exposure](https://github.com/yushun1990/clinkz-wot/issues/295) · [TD construction](https://github.com/yushun1990/clinkz-wot/issues/334)

A finite Producer behavior yields for an independently admitted Consumer
Read. With compatible facilities, return the upstream value on the original
inbound reply and show a sibling progressing. Refuse an assignment where the
parent and its mandatory child need the same exclusive slot for overlapping
lifetimes. On the compatible assignment, occupy the child's lane with
independent work and settle the parent on the original reply when its child
is refused before effect. Between accepting a parent and starting its child,
replace the by-name child with one that needs the parent's held lane. The
declared forward must be fenced before queueing or sending on that pairing.
Settle the accepted parent on its original reply. Exercise the replacement
independently and advance a sibling route. Restore a compatible pairing and
forward again. In a separate ordering, replace after child acceptance and
retain that child's original owner through settlement and retirement.
[Finite publication baseline](../evidence/finite-producer-publication.md) · [Native recipient matching](https://github.com/yushun1990/clinkz-wot/issues/332) · [Two-hop behavior](https://github.com/yushun1990/clinkz-wot/issues/333) · [Original-work retirement](https://github.com/yushun1990/clinkz-wot/issues/296)

On the existing shared HTTP route, expire one accepted reply. With result
handoff deferred, let native cleanup run and observe physical release at
the original connection while a sibling remains usable. Then collect the
first cause and effect evidence once. Cover the actual work to finish a
reserved record under pressure. [Queue and cleanup evidence](WP-000-foundation.md#capacity-and-progress-at-the-enforcing-owner) · [Finite retirement case](https://github.com/yushun1990/clinkz-wot/issues/296)

## Retire a Producer Action independently of business Cancel

This change can proceed independently of mixed Consumer admission.
The [raw Producer](../../servient/finite/src/action.rs) stores the invoker's
principal ID and filters Query, Cancel and root inventory by equality.
[`RawActionHandler::authorize`](../../core/src/action.rs) currently lacks
the original job context. Keep restrictive behavior until the application
can decide for that invocation. Cover direct methods, routed controls and
root status together. Retain root authorization and enforce visibility per
entry, including retained terminal outputs. Test delegated access for a
different caller, equal names from different issuers, anonymous requests,
a visible job with denied Cancel and an invisible sibling on the same Action.
Repeat with permission changing between entry and delivery. Use the
supplied monotonic clock for job retention.

Explicit Cancel, abandonment, close and revoked exposure can currently set
the same request flag and reach `RawActionWork::request_cancel`. Separate
business intent from local stop throughout the handler, progress, settlement,
[composed owner](../../servient/src/producer_composition.rs) and root drop
paths. Retain bounded local close, abort or acknowledged transfer and the
first cleanup failure. Remove expectations that a disposal callback requests
a business effect. The [raw tests](../../servient/finite/tests/action_lifecycle.rs)
and [aggregate evidence](../evidence/host-execution-integration.md) establish
the older callback behavior.

Start two calibrations, lose one initiating reply, Query the second and
explicitly Cancel only the first. Observe each original control disposition
and the second job's terminal status. With a policy that lets upstream work
continue on removal, compare close, abandonment and withdrawal with and
without an accepted Cancel. Expect zero upstream attempts for retirement
alone and one authorized attempt on the eligible test path. Also withdraw
before dispatch and verify suppression and one disposition. After dispatch
retain the possible effect. Observe actual submissions separately from
callbacks. Race replacement, saturation and peer silence. Both local owners
must retire and the sibling must progress. [Job access and retirement](../spec/interaction-core.md#producer-job-access-and-retirement)

## Raw Consumer notification conversation

Move the retained consumers and emitters to demand-driven handoff with
Binding-owned ingress. Drop a pending receive after its wake and before the
next poll. With a retaining ingress, the next demand can take the same item
once. With an exclusive reply already acquired, check exactly one disposition
at its original owner. Exercise an independent subscriber during both races,
a held original reply, duplicate stop and isolated emission failure.
Use the same semantic cases for Host wake/recheck and caller-owned manual
progress, including a notification/response. [Notification migration](https://github.com/yushun1990/clinkz-wot/issues/320) · [Profile evidence](https://github.com/yushun1990/clinkz-wot/issues/299) · [Retained conversation regressions](../evidence/consumer-notification-composition.md)

Send valid, invalid and valid Events to one subscription over real UDP on both
sides of occurrence transfer: an intact datagram rejected inside the Binding's
native format decoder before occurrence construction (for example `1`, `22`,
`3` on a single-byte format), and an intact natively decoded item rejected by
semantic validation after transfer. Observe both valid values and a bounded,
attributable item rejection without a native loss report, with any
untransferred exclusive reply kept at its ingress owner through mapped refusal
or retirement. In a required-reply mapping, keep the continuing grant and
listener live, hold, fail and retry only that reply's retirement, verify its
original payload custody, mapped refusal or failed/uncertain disposition and
single release, then deliver a valid item on the same required-reply
subscription. Race refusal with loss and restoration of the continuing grant.
The old subscription stays fenced. Also break framing, attribution, decoder
state or continuing reply correlation on a shared facility and check that only
the subscriptions whose future safe delivery or replies depend on the lost
state are fenced while an independent sibling continues. The downstream
datagram and required-reply fixtures can qualify these Servient semantics.
[UDP and required-reply probes](https://github.com/yushun1990/clinkz-wot/pull/339#discussion_r4786382484)

The [current association](../../servient/finite/src/consumer_notification.rs)
can establish `nosec` support under its access revision. That revision
cannot replace checks of a different data service. Retain schema probes
until the selected codec, media and roles are fixed or their own revision
covers them. During validation lose only string response support on an
integer Event. Check valid and malformed inputs, zero sends, no revival
after restoration and one release of the original reply. Distinguish an
attributable local gap reported before the next affected item from a native
loss count that cannot locate a gap. Keep prefetch optional.

## Publish Property changes and Events from an exposed Thing

Expose a read-only observable temperature Property, establish a peer
observation, and report one changed sensor sample through the exposed Thing
and Property with no incoming Write or caller-selected Binding. Verify that
the peer receives that value once. One outward facility suffices for this
case. [Read-only Property source case](https://github.com/yushun1990/clinkz-wot/pull/338#discussion_r4782825208)

When a parameterized Property or Event offers distinct room sources, use
one Thing, member and Binding with simultaneous east-only and west-only
interests. Produce the same value first in the east room, then in the west.
Verify one delivery to the east observer alone, then one to the west observer
alone. [Producer sources](../spec/interaction-core.md#producer-sources-and-subscriptions)

Start from an authored TD with two alias Forms for A's publication and a
third Form for independent facility B. Carry both aliases through Preparation,
closed installation and TD rendering. Exercise the two aliased Forms with
one native submission at A. Change one Form to a different topic on the same
client and observe both topic sends. Make one Form's required representation
or security mechanism unsupported and check refusal of the entire exposure
before visibility. Independent Binding fixtures can supply these facilities.

On the admitted alias case, let A publish and B refuse before effect. Repeat
with B visited first. In each order count one attempt apiece, observe both
dispositions and the first failure cause even if the combined report cannot be
allocated, and verify zero redispatch. A direct view of the original evidence
can use zero extra report capacity. Check final release of loans, callbacks
and send capacity. Keep unconfirmed delivery uncertain. On the same current
exposure, restore B and emit identical data. Each facility gets a new attempt.
Any native retransmission remains with the original Binding submission.

Through the public `emit_event` call, give A and B independent send capacity
and usable input backing. Let A accept first and hold its local publication
pending. Repeat with A already locally published and its retirement held.
In each case, make B ready while A is held. With the deployment driver
running, B's peer must observe one emission **before A is released**.
Then release A, check the original publication outcomes and verify final
release at both owners. Repeat with exclusive input. Qualify a viable
schedule or independent backing, or refuse before commitment. The aggregate
result may wait for publication evidence.

In a separate ordering, withdraw or replace the exposure during A's handoff
before B receives a submission. Record B as never submitted. A's accepted work keeps its
original effect and cleanup owner. Reuse the same key, member and payload on
the replacement. A new call on the displaced view must fail as stale with
zero native starts. Emit through the replacement view and check one new
submission per eligible facility. This case supersedes the Event retry step
in [the original migration issue](https://github.com/yushun1990/clinkz-wot/issues/320).
[Event outcome contract](../spec/interaction-core.md#error-and-retry-contract) · [Committed exposure](https://github.com/yushun1990/clinkz-wot/issues/295)

## Owned composed Host Producer

The earlier composed Host takes an explicitly assembled set of finite, Action
and notification participants. Its shared listener, closed publication,
authority recheck and original retirement tests still exercise those cases.
The finite Host and borrowed Read paths add real endpoint and independent
reply evidence. Preserve those oracles as public callers migrate. [Earlier composed handoff](https://github.com/yushun1990/clinkz-wot/blob/5435168bb8dc02b6382ff865a0474a9cf1356156/docs/work-packages/WP-400-servient.md#owned-composed-host-producer) · [Caller-owned Producer](../../servient/finite/tests/borrowed_producer.rs) · [Host integration](../evidence/host-execution-integration.md)
