# WP-400 — Servient admission, management and accepted work

Execution uses WP-100 and WP-300. The integrated façade additionally composes
Preparation and optionally Discovery. Each admitted Thing has a scoped
management address and each accepted obligation keeps its original identity.
[Servient safety](../spec/runtime-safety.md) · [Module dependencies](../architecture/20-module-boundaries.md)

## Manage a Thing by name

Deliver consumed-side scoped registration with WP-200's first public caller.
For an anonymous TD, use `consume_as("inlet", &td)`, drop the view, then
recover the Thing by that name under current authority. Read pressure from
the HTTP peer and the second Property from the UDP peer on that registration.
Exercise late refusal at both a vacant and an occupied key using
[WP-200's two-worker replacement case](WP-200-planning.md#consumer-operation-composition).
Migrate registration and replacement off `ConsumerInstance::try_new_funded`
together. The registration owner acquires its actual storage and returns the
candidate's protected inputs on refusal.
[Consumer admission](https://github.com/yushun1990/clinkz-wot/issues/293) · [Scoped management](https://github.com/yushun1990/clinkz-wot/issues/300)

Replace the ordinary Host example's accounts, repeated work credits and timer
polling with application-level consume, authorized lookup and a Read driven
by actual readiness or deadline. Registration owns the name and lifetime.
Select the deployment's providers directly or through its registry where it
supports substitution. On one registration issue concurrent Reads for two
authenticated operators with different device credentials. Inspect the actual
peer credentials, revoke one operator's disclosure after both sends, and
deliver the other operator's result while both original calls retire.
[Host example](../../protocol-bindings/protocols/http/examples/read_property.rs)

With the first public caller, exercise the integrated import and check the
execution-only dependency graph for absence of TD, Planning and Discovery.
For each of HTTP and the independent UDP Binding, park a caller on a Read
with no deadline through the same Host façade, then send the delayed peer
reply. Verify that the selected Binding and driver wake the parked caller
without a periodic repoll by the test. Also exercise a silent peer's deadline, a wake racing
registration, and original retirement after the pending waiter drops. [Host progress evidence](https://github.com/yushun1990/clinkz-wot/pull/339#discussion_r4785488801)

As public management expands to Producers, exercise authorized listing,
removal and replacement with an anonymous TD and the same public ID in
consumed and exposed scopes. Keep per-caller authority and compatible
facility choices independent of the Thing's lifetime.
Migrate Producer and Notification callers when their respective successors
cover service checks, storage and cleanup. [Caller migration](https://github.com/yushun1990/clinkz-wot/issues/300)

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

On the existing exact HTTP route with shared capacity, expire one accepted
reply. With queue storage free, allow native cleanup and grant zero FIFO
insertion work. Observe physical release at the original connection while a
sibling remains usable. Restore handoff work and collect the original first
cause and effect evidence once. [Finite retirement case](https://github.com/yushun1990/clinkz-wot/issues/296)

For a continuing Producer Action start two calibrations of the same member.
Query the second while requesting Cancel on the first. Return the first
request's mapped Cancel outcome, complete the second with its own output and
query its retained terminal status. Lose an initiating reply and race a late
control with replacement. Check the number of behavior starts, original
control recipients, and local release. [Original invocation](../spec/interaction-core.md#actions)

## Raw Consumer notification conversation

Move the retained consumers and emitters to demand-driven handoff with
Binding-owned ingress. Drop a pending receive after its wake and before the
next poll. With a retaining ingress, the next demand can take the same item
once. With an exclusive reply already acquired, check exactly one disposition
at its original owner. Exercise an independent subscriber during both races,
a held original reply, duplicate stop and isolated emission failure.
Use the same semantic cases for Host wake/recheck and caller-owned manual
progress, including a notification/response. Use the supplied clock for
Producer Action retention. [Notification migration](https://github.com/yushun1990/clinkz-wot/issues/320) · [Profile evidence](https://github.com/yushun1990/clinkz-wot/issues/299) · [Retained conversation regressions](../evidence/consumer-notification-composition.md)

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
release at both owners. The aggregate result may wait for publication evidence.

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
