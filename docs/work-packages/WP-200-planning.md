# WP-200 — Preparation and complete interface coverage

Pass related Forms and their effective scopes from WP-100 together to the
relevant Binding Compiler. Under WP-300's contract, a Binding can qualify
Invoke, Query and Cancel for the same job. Call a determined implementation
directly. Bound any search to providers that can affect selection on the
specified target. The deployed worker checks remaining operand and facility
conditions. [Preparation](../spec/planning.md) · [Package dependencies](index.toml)

## Consumer operation composition

Deliver ordinary consume with WP-400. The caller supplies the TD and deployment
before choosing an operation. Qualify every obligation against its actual
worker before publishing one scoped registration. After dropping the first
view, recover the Thing by name and read either Property over its HTTP or UDP
peer. At a vacant key, make the last worker incompatible after successful
static Preparation. Both peers stay quiet, lookup finds no Thing, provisional
backing is released and a compatible retry succeeds at the same key. Use the shared validity,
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

The finite Consumer and portable Producer Property Read planner now call
`BindingCompilerExtension::start` and `step`. A pending or failed step
returns the native cursor. Its Rust owner releases partial construction on
cancellation, abandonment or failure. A completed artifact carries the native
value, compatibility identity and, for Producer routes, the reservation
identity. Envelope and payload rejection return the original owned value.
[Compiler](../../planning/src/binding_compiler.rs) · [Artifact](../../core/src/artifact.rs)

Finite preparation, checked reuse and inspection share the forward TD walk
and Form, security and provider selection. The Host registry searches the
deployment's supplied target set. Its default report and required-set limit
is 128 entries. One assessment defaults to 1,024 native starts and polls
across candidates, refusals and yields. A deployment can set either limit
on the registry. The source-free Host installation table separately enforces
its own 32 registrations and 128 installed operations. The executing carrier
must accommodate the fixed media label of every payload-bearing branch.
Body growth and actual result backing are checked at use.
[Finite selection](../../planning/src/open_consumer/finite.rs) · [Installation](../../core/src/binding.rs) · [Behavioral evidence](../evidence/independent-finite-preparation.md)

The TD reader owns its stack, URI scratch and cumulative document traversal.
The Host default takes Gateway's TD source limits. A deployment can select
a checked TD source profile or change the document traversal limit once
for its walks. A single semantic resolution also fits the resolver's arena,
depth and 65,536-unit work limits. A refused ready Form retains its reason
until acknowledged. A later Form can qualify on the remaining document work.
[Forward Form walk](../../td/src/validated/producer.rs) · [Semantic resolver](../../td/src/semantic.rs)

The portable Producer's first-match implementation examines at most 1,024
Properties, 4,096 Forms and a 32-operation prefix on each examined Form.
It bounds each selected operand at 16 KiB and consults the base only when TD
resolution uses it. Its cursor retains the projection and the deployment's
native call limit across failed starts and polls. At the legacy static
Servient, a funded planning turn drives one native transition. The frozen
plan waits for a funded server turn before route setup. These bounds describe
the named implementations. A different Binding Compiler can choose its own
native representation and bounded algorithm.
[Portable planner](../../planning/src/property_read.rs) · [Static driver](../../servient/src/property_read.rs) · [External join](../../td/tests/semantic-join/src/join.rs)

Check validity at each affordance. For a usable UDP Property `a` beside
`properties.b.forms: []`, ordinary consume and bounded inspection identify
Property `b` itself. Refuse before registration or traffic.
[Shared TD validity](https://github.com/yushun1990/clinkz-wot/issues/328)

Derive coverage from effective Forms, TD defaults and applicable communication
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

For Producers, authored Forms constrain coverage. Binding contributions from
committed public facts can establish coverage by construction. Recheck changed
dependencies during closed setup. A trusted model constructor can establish
invariants once. Compare its decisions with materializing the individual,
including changed eligibility, ambiguity and refusal. [Final local coverage](https://github.com/yushun1990/clinkz-wot/issues/295) · [Reuse comparison](https://github.com/yushun1990/clinkz-wot/issues/298)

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
