# WP-400 — Servient admission, management and accepted work

Execution uses WP-100 and WP-300. The integrated façade additionally composes
Preparation and optionally Discovery. Each admitted Thing has a scoped
management address and each accepted obligation keeps its original identity.
[Servient safety](../spec/runtime-safety.md) · [Module dependencies](../architecture/20-module-boundaries.md)

## Manage a Thing by name

The ordinary Host Servient owns the consumed namespace. A caller can drop
the first view, recover it by alias or TD ID and await a named Read.
Preparation establishes the complete Read interface. The source-free
scope owns install, lookup, list, replacement and removal. A refused
candidate preserves the incumbent and returns its definition. A removal
or replacement receipt covers accepted work and held results from the
original registration. Withdrawal wakes parked Reads so their next local
poll releases the native exchange even under peer silence. The executor
must keep polling or drop those futures. This replaces the earlier identity-only registry,
its separate named configurations and their per-name funding.
[Public example](../../protocol-bindings/protocols/http/examples/read_property.rs) ·
[Scoped execution](../../servient/finite/src/host_consumer.rs)

`ConsumerScope::shutdown` permanently fences the whole consumed namespace.
Dropping the last management clone initiates the same withdrawal. Clients
and views confer no management lifetime. The scope drain includes candidates
still qualifying, previously displaced registrations, accepted Reads and
held results. A handoff already authorized can finish on its original owner.
All names are fenced before waking waiters or disposing of linked workers.

The HTTP and UDP cases exercise parked callers on native readiness,
deadline and abandonment. Two authenticated operators keep their own
credential selection and disclosure rights on the same registration.
The scope's client can lose disclosure authority while the other
client receives its result. [Host progress and authority cases](../../tools/architecture-fixtures/open-consumer/tests/host_thing.rs)

As public management expands to Producers, exercise authorized listing,
removal and replacement with an anonymous TD and the same public ID in
consumed and exposed scopes. Keep per-caller authority and compatible
facility choices independent of the Thing's lifetime.
Migrate Producer and Notification callers when their respective successors
cover service checks, storage and cleanup. [Caller migration](https://github.com/yushun1990/clinkz-wot/issues/300)

## One Host registration for a Read and a continuing Action

The current Host combination refuses the mixed individual at its Action Form.
`ConsumerTarget` checks coverage before lowering the Properties and the
closed `ThingDefinition` carries only named Reads. `ConsumerActionRegistry`
starts another TD walk for one named Action and independently selects its
Invoke, Query and Cancel tuple. Its definition carries no coverage or
provenance for the rest of the individual. The two selections need one
coverage decision and a handoff for the same individual.
[Coverage check](../../planning/src/host_consumer.rs) ·
[Action preparation](../../planning/src/open_consumer/action.rs) ·
[Mixed refusal and quiet peers](../../tools/architecture-fixtures/open-consumer/tests/host_thing.rs)

`ConsumerScope` commits one registration, with the prepared Reads' actual
worker dependencies pinned at publication. The Action installation
qualifies its tuple separately and attaches to a caller-supplied
`ConsumerInstanceRef`. That reference observes a different authority from
the Host registration and its authenticated client. Committing the two
assignments together requires a way to establish their actual joint
compatibility, pin or revalidate both at commit, and fence both through
the same name, generation and caller on removal or replacement.
[Scoped install and replacement](../../servient/finite/src/host_consumer.rs) ·
[Action installation and association](../../servient/finite/src/consumer_action.rs)

The Read future uses Binding-owned readiness and a system-monotonic deadline.
Its scope counts original participation through future disposal and held
values. The Action runtime uses a thread-local turn, `Rc` storage, a supplied
clock and a separately driven invocation pool. Its original continuation
and accepted controls need progress and retirement even when the
registration is withdrawn. One removal receipt must observe all that
participation. The current Action idle gate can also hold Cancel behind
Query retirement. The mixed case needs a qualified schedule for the
particular facilities and independent settlement for accepted controls.
[Action rules](../spec/interaction-core.md#actions) ·
[Control and retirement cases](WP-300-bindings.md#explicit-action-controls)

Prove the first combination on one named registration after dropping its
source and compiler. Exercise a late Action worker refusal while an
incumbent still serves. On the committed replacement, drive a Read
alongside a continuing Action with an outstanding Query, exercise Cancel
on its original invocation, and observe the original obligations drain
through that one registration's removal receipt. The family-specific
native interfaces can retain their own custody and progress models.
[Source-free assignment](../spec/planning.md#independent-preparation-and-execution) ·
[Scoped removal](../spec/runtime-safety.md#scoped-thing-addressing)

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
