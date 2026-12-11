# WP-200 — Preparation and complete interface coverage

Pass related Forms and their effective scopes from WP-100 together to the
relevant Binding Compiler. Under WP-300's contract, a Binding can qualify
Invoke, Query and Cancel for the same job. Call a determined implementation
directly. Bound any search to providers that can affect selection on the
specified target. The deployed worker checks remaining operand and facility
conditions. [Preparation](../spec/planning.md) · [Package dependencies](index.toml)

## Consumer operation composition

The first increment delivers ordinary Host consume with WP-400. The caller
supplies one individual TD and its deployment before choosing an operation.
HTTP and the downstream UDP Read fixture exercise independent lowering and
worker substitution. Each can implement just its assigned part of this TD.
Qualify every obligation against its actual worker before publishing one
scoped registration. After dropping the first
view, recover the Thing by name and read either Property over its HTTP or UDP
peer. At a vacant key, make the last worker incompatible after successful
lowering. Both peers stay quiet, lookup finds no Thing, provisional backing
is released and a compatible retry succeeds at the same key. Use the validity,
defaults, scoped Forms and located errors those Reads require. The caller
supplies a deployment without assembling per-family registries or a generic
work budget. Migrate the old preparation and registration callers as their
successors cover them. The next mixed-family case joins a Read and explicit
continuing Action on one registration, with the control cases in WP-300.
[Whole-Thing admission](https://github.com/yushun1990/clinkz-wot/issues/293) · [Public management](WP-400-servient.md#manage-a-thing-by-name) · [Explicit Action controls](WP-300-bindings.md#explicit-action-controls)

Start the implementation from mainline. Port a TD validity case, a located
refusal or a real-peer fixture from the previous candidate only after
checking its oracle against the current contract. Retire the superseded
per-operation entry as its last supported caller moves. Prove the first
two-property registration with an incompatible final worker and an otherwise
compatible worker that encounters pressure on its first Read. Only the
former refuses the Thing. Preserve the complete declaration and original
inputs on failed commit.

Attempt replacement at an occupied key with a coexisting, independently usable
incumbent. Have the last worker's callback invalidate the candidate's
already-checked decoder. Check that both peers saw zero candidate interaction
traffic, the caller recovered the complete input and backing, and fresh
authorized by-name Reads still reach the incumbent's HTTP and UDP endpoints.
Restore compatibility and retry at the same key. New Reads reach the
replacement while work accepted earlier settles on the original registration.
[Scoped commit](../spec/runtime-safety.md#scoped-thing-addressing)

Compile the known HTTP scope directly to a durable entry or a located
refusal. Use the independently supplied UDP compiler through its natural
interface, including its own resumable job if it needs one. Keep selection
where the deployment offers alternatives and verify compatibility at each
worker. Move the two Reads and their public callers off synthetic Host
cursors, prepaid footprints and work-vector arguments. Retire a mechanism
when its last supported caller moves. Keep custody of rejected native output.
[Current compiler](../../planning/src/binding_compiler.rs) · [Superseded candidates](../ADRs/0028-capability-oriented-engine-composition.org)

Split the decision in `open_consumer/finite.rs` from its inventory result.
Build the selected entries and decisive error data for ordinary consume.
Allocate rows and explore nondecisive alternatives only on a requested
inspection. Use a TD with more alternatives than the inspector can report.
With identical target and decision capacity, reduce diagnostic storage to zero.
Both Reads must still work. Inspection must indicate its limit or incomplete
result. Introduce a genuine tie on a required effect or exhaust actual
decision work and observe the located admission refusal before either peer
receives traffic. Keep a bounded fallback for diagnostics under pressure.
[Current shared assessment](../../planning/src/open_consumer/finite.rs) · [Independent selection controls](../../tools/architecture-fixtures/open-consumer/tests/support/finite_selection.rs)

Carry the fixed UDP media-label case from #345 into actual-worker refusal
on the two-Read path. A compiler that accepts the label cannot establish that
the installed decoder accepts it. [Actual-worker case](https://github.com/yushun1990/clinkz-wot/blob/ec88f8bd08e33e8c0c99bbf0600de3bd4efbcb2d/tools/architecture-fixtures/open-consumer/tests/integration.rs#L398)

Check validity at each affordance. For a usable UDP Property `a` beside
`properties.b.forms: []`, ordinary consume and bounded inspection identify
Property `b` itself. Refuse before registration or traffic.
[Shared TD validity](https://github.com/yushun1990/clinkz-wot/issues/328)

The direct Host path uses the same bounded individual TD entry for consume
and inspection. A prepared definition preserves the complete set of entries
as an immutable in-process handoff. On installation the worker returns the
original definition if any required pairing fails. The Servient pins the
checked worker dependencies together at the scoped commit. A scoped client
owns lookup and use authority. The Binding owns its native exchanges,
decoding, buffering and retirement. Binding workers and the scope timer keep
leases on their actual independently driven Tokio runtime. A parked Read uses
the Binding's waker and, for a timed Read, the scope's system monotonic timer.
Dropping the waiter disposes of the original exchange at its native owner.
[TD entry](../../td/src/individual.rs) · [Direct preparation](../../planning/src/host_read.rs) · [Source-free scope](../../servient/finite/src/host_consumer.rs) · [Two-peer regression](../../tools/architecture-fixtures/open-consumer/tests/host_thing.rs)

## Extending Consumer coverage

As Writes, root operations and continuing interactions enter the public path,
derive coverage from effective Forms, TD defaults and applicable communication
conventions. Hold the Property, schema and endpoint fixed. Begin with an
explicit Read, add Write on the same Form, then add a Thing-root
`readmultipleproperties` POST. Each addition introduces a distinct obligation.
Before admission, establish support for permitted response branches and any
controls a conforming reply can offer on the original interaction. Check root
membership and success result presentation. An ambiguous required Read or
unsupported alarm refuses admission. Ambiguity confined to an unused fallback
allows the covered Thing to run.
[Admission cases](https://github.com/yushun1990/clinkz-wot/issues/293)

Let A and B implement the same wire convention for `a`, with only B eligible
for `b`. Prefer A where eligible and exercise A for `a` and B for `b` in
either registration order. With the preference cleared, refuse admission at
the tie on `a` before effects. A strict pin to A fails on `b`.
If A and B imply different peer conventions,
refuse until a distinguishing Form fact, specified negotiation or authoritative
deployment fact establishes the meaning. [Selection](../spec/planning.md#selecting-among-alternatives)

## Prepare independently of execution

Extend the separately prepared finite and continuing Action paths to
Notifications and Producers. Prepare with the live services absent. For
Notifications verify that preparation makes zero live authorization calls.
Drop the source and compiler. On a compatible worker, deny setup at the
actual destination and observe zero traffic, then exercise authorized use.
Refuse an incompatible worker before admission. Qualify a control learned
from an original reply as well as one given by explicit Forms. Compare
independent and integrated entry points.
[Independent Preparation](https://github.com/yushun1990/clinkz-wot/issues/314) · [Response-derived controls](https://github.com/yushun1990/clinkz-wot/issues/331)

Offer the downstream Event compiler the same TCP Form before and after adding
an unused Thing-level URI variable. Observe compiler entry and the same Event
value at the wire. With the stream provider pinned, check one stream compilation
and zero datagram compilations in either registration order. A Form that
actually uses an unsupported operand must refuse before native effects.
[Downstream Event probe](https://github.com/yushun1990/clinkz-wot/pull/338#discussion_r4781768911) · [Pinned compiler probe](https://github.com/yushun1990/clinkz-wot/pull/338#discussion_r4782258091)

For Producers, prepare a reply-capable Event without a live listener.
Install it on a worker whose driver can hand a late response for the
selected member to behavior and retire a withdrawn scope locally under
silence. A bounded worker that waits until withdrawal qualifies for the
ordinary handoff. On a publish-only assignment refuse that same Form
before visibility or traffic, preserving a coexisting incumbent. A separate
one-way individual can use the publish-only worker without a response service.
Apply the same complete-direction check to application-defined setup or
cancellation data. [Producer handoffs](../spec/binding-spi.md#producer-event-responses)

For Producers, authored Forms constrain coverage. Binding contributions from
committed public facts can establish coverage by construction. Recheck changed
dependencies during closed setup. A trusted model constructor can establish
invariants once. Compare its decisions with materializing the individual,
including changed eligibility, ambiguity and refusal. [Final local coverage](https://github.com/yushun1990/clinkz-wot/issues/295) · [Reuse comparison](https://github.com/yushun1990/clinkz-wot/issues/298)

## Field commissioning

When a device commissions a module with an incremental compiler, repeat a
refused start within one job. Check that retries draw on its remaining work.
Cancel mid-lowering and recover the protected inputs and loans while a
coexisting incumbent remains usable. At the bounded TD reader, repeatedly
refuse a semantic loan with short scratch. Check bounded work and release
without rebuilding unbounded provisional state. For equivalent individual,
target and policy, compare the installed result or located refusal with
direct preparation. [Field preparer](../../tools/architecture-fixtures/constrained-consumer/src/preparation.rs) · [Incremental retry](https://github.com/yushun1990/clinkz-wot/blob/ec88f8bd08e33e8c0c99bbf0600de3bd4efbcb2d/planning/src/property_read.rs#L850) · [Refused loan](https://github.com/yushun1990/clinkz-wot/pull/345#discussion_r4822082268)

## Open Consumer integration

The finite UDP/HTTP fixtures still establish preference, separately bounded
inspection, incompatible-worker refusal and execution after the preparer is
dropped. The old successful partial-Thing case is a negative control for
ordinary admission. Continuing Actions establish explicit tuple compatibility
and endpoint-specialized execution. [Finite regressions](../evidence/independent-finite-preparation.md) · [Action regressions](../evidence/consumer-action-composition.md)

## Preparation/Execution migration

The historical tranche index cites the earlier Property Read migration under
this heading. Its original admission record and the later compiler, capacity
and collection records are available at their respective revisions. [Original admission record](https://github.com/yushun1990/clinkz-wot/blob/ed09f059e383b7a1b9d22902ee29aa218b4471a6/docs/work-packages/WP-200-planning.md#preparationexecution-migration) · [Earlier package record](https://github.com/yushun1990/clinkz-wot/blob/5435168bb8dc02b6382ff865a0474a9cf1356156/docs/work-packages/WP-200-planning.md)

<a id="admission-candidate-wp-200-consumer-property-read-aggregate"></a>
The former aggregate candidate records the handoff for that Property Read
tranche. [Original aggregate admission candidate](https://github.com/yushun1990/clinkz-wot/blob/b8b9e2d85a2e4feca7dccdeed565ef5d56282f7d/docs/work-packages/WP-200-planning.md#admission-candidate-wp-200-consumer-property-read-aggregate)
