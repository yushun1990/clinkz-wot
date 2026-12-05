# Engine Resource Ownership, Capacity and Admission Semantics

**Status** DISCUSSING. The proposed direction is open to independent architectural challenge.

The comparison uses master `605edd57eca307684e0ff73248acb1bba2a03d06` and
PR #343 head `d731898f291954633e0cd2e4e619a6e01ef8ecaf`. Master supplies
the architecture. The PR and its earlier heads supply counterexamples.
[Master authority](https://github.com/yushun1990/clinkz-wot/blob/605edd57eca307684e0ff73248acb1bba2a03d06/docs/spec/authority.toml) ·
[PR #343](https://github.com/yushun1990/clinkz-wot/pull/343) ·
[Review of the pinned head](https://github.com/yushun1990/clinkz-wot/pull/343#pullrequestreview-6202893204)

## Start with the work the product owes

A gateway consumes a pump, exposes pressure from it, observes changes and
handles an alarm. A client can Invoke a described Action and later choose
among its offered controls on the same job. A pending gateway Read may hold
an inbound reply while an independent outbound Read uses the pump. Both
legs must settle even if the child is refused. Other Things on the listener
must be able to advance, and a late reply must still belong to its original
registration after replacement. Small devices need these same properties.
The W3C Recommendations define the interaction model, Forms, data and
protocol mappings. ClinkZ sets the complete-interface, local capacity and
retirement contracts. [Product goals](../docs/architecture/00-system-goals-and-context.md) ·
[Intermediary flow](../docs/architecture/10-primary-data-flows.md#a-locally-exposed-intermediary) ·
[WoT Architecture 1.1](https://www.w3.org/TR/2023/REC-wot-architecture11-20231205/#sec-interaction-model) ·
[TD 1.1 Forms](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#form)

Master assigns interpretation to TD, bounded effect-free coverage to
Preparation, shared semantics to Core, local authority and accepted work
to Servient, and actual communication to Bindings. ADR-0026 requires
source-free instantiation on the actual deployment and complete Consumer
coverage, including permitted responses and controls with a common original
job or subscription. Producer coverage includes every outward alternative
it advertises. Foundation already calls for owner-enforced growth, backed
handoffs and bounded drive. The flat accounting and work vector in the
current code are migration inputs. Topics 0133 and 0134 supply earlier
contention and notification counterexamples. [ADR-0026](../docs/ADRs/0026-complete-interface-admission.org) ·
[Module boundaries](../docs/architecture/20-module-boundaries.md) ·
[Preparation](../docs/spec/planning.md) · [Foundation](../docs/spec/foundation.md) ·
[Earlier resource investigation](0133-resource-management-proposal.md) ·
[Notification investigation](0134-notification-execution-architecture.md)

The promises attach to different decisions and release points.

| Boundary | Guarantee visible to the caller |
| --- | --- |
| Interpret, prepare or inspect | Bound input work, delegated search, scratch, output and diagnostics. Keep a resumable cursor and its owners when yielding. Return a located refusal or inconclusive limit when the assessment stops. Selected definitions survive loss of the TD and compiler. Inspection has its own storage and output bound. |
| Admit or replace a Thing | Establish complete coverage and a coherent, feasible assignment on the actual deployment. Retain the Thing, mappings and behavior for the scoped registration. A failed coexisting candidate returns protected inputs and preserves the incumbent. On Producer exposure secure rollback before each reversible acquisition, keep ingress closed, and commit the final members, public facts and readiness together. |
| Accept one obligation | Before consuming an exclusive offer or enabling an effect, secure original authority, deadline, input or loan, owed reply, continuation if any, usable outcome and handoff backing, and a runnable local retirement path. Pre-acceptance refusal returns the protected input and original rights. A later failure settles the original accepted work with its evidence. |
| Settle, disclose and retire | Preserve first local cause, late evidence and effect uncertainty. Recheck permission on disclosure and before each new effect. Explicit stop, remove and shutdown fence original authority. Retire locally or transfer the complete obligation to an acknowledging owner. The local fence, native quiescence, remote disposition and disposal of a held result have independent lifetimes. |

Resource bounds matter at each owner even when every individual request is
small. Bound both the population and the retained shape of candidates,
definitions, participants, work, queues, drains and held results wherever
either dimension can exhaust that owner. The progress environment must
provide a wake or supplied drive for retirement under saturation. Deadlines
fence local effects when observed. Peer quiescence, CPU latency, durability
and process survival require distinct evidence at their actual owners.
[Handoff and bounded work](../docs/spec/foundation.md) ·
[Servient lifecycles](../docs/spec/runtime-safety.md)

## What admission has to establish

| Question | Meaning and disposition |
| --- | --- |
| Semantic capability | The implementation realizes the effective operation, roles, schemas, branches, permitted controls and result presentation. An absent decoder or an `i64`-only decoder for an unrestricted integer domain is a support failure. |
| Deployment compatibility | The assigned worker understands the native definition and its actual codec, policy services, facilities and instance operands support the same realization. A typed pairing can establish this directly. A transported definition needs an actual compatible receiver. An issuer/receiver pair for later controls also needs a compatible continuation lifetime and schedule. |
| Permanent resource infeasibility | Under the assigned configuration there is no legal local path, even with elastic occupancy released. Examples include zero usable call slots, a mandatory body that always exceeds its native envelope, or an invocation whose held slot rules out every legal Cancel schedule. The qualification must include backing the deployment and original work necessarily keep live. Refuse the assignment. |
| Temporary exhaustion | A start, setup stage or publication needs capacity held by an independently releasable claimant, or encounters a recoverable allocation failure. Report the enforcing limit and retry disposition. A wait is viable only with an independently progressing release path. An oversized individual value also gets a specific execution refusal. |
| Advance availability | A separately promised amount, eligible use, interval and release point come with usable capacity set aside at every actual supplier. Examples include a provisioned firmware control slot or a tenant's contracted concurrency. The supplying owners exclude competitors and cover overlap. Ordinary admission establishes feasibility, and each accepted obligation secures actual backing at its acceptance boundary. |

For ordinary admission, establish a feasible local path for every promised
operation and each applicable branch, including legal later choices. This
means one legal end-to-end shape or a construction that establishes
existence within the declared envelope. Where constraints interact, the
operands, representation, complete native envelope and later schedule must
fit together. Independent witnesses that assume inconsistent values or
exclusive uses of the same slot are insufficient. Include candidate and
deployment storage that must coexist, and count shared storage once at its
supplying owner. Other Things' releasable occupancy and caller-held past
results can cause explicit pressure. Same-job backing that must be held
through a promised control is part of that control's feasibility.

For example, a Producer whose advertised Read always forwards a child
call needs an idle path where both legs can coexist. If its sole native
slot is held by the reply until the child returns, it needs a separate
child path or a way to release that slot while retaining the reply.
A behavior that can settle when its optional child is refused has a
different obligation. [Composed work](../docs/spec/runtime-safety.md#original-effects-and-composed-work)

A resource envelope limits quantities such as bytes, nesting, members or
outstanding loans. Within it, qualify the advertised semantic domain and
every permitted response/control branch. A supported decoder and a single
small sample establish different facts. For a bounded JSON mapping a
codec can supply a sound fitting representation or establish a bound by
construction. The Binding must also check native framing, URI expansion,
escaping and destination rules. Use witnesses consistent with the actual
codec and resolved schema, including presentation to the application.
A fixed valid body, a bounded encoder or a checked typed constructor can
discharge the applicable condition directly.
An assessment that exhausts its search, or has only an oversized witness,
may be inconclusive. An oversized witness alone proves no lower bound.
Decline an unqualified assignment with that reason. Validate actual
caller values and reply-derived operands at their own handoffs.
[Admission](../docs/spec/planning.md#the-contract-of-ordinary-consumption) ·
[Data and URI roles](../docs/spec/interaction-core.md#data-and-security)

## Give capacity and progress to their real owners

| Owner | Smallest responsibility that establishes the guarantee |
| --- | --- |
| Core and Foundation | Define operations, directional meaning, identity, time, evidence and ownership transitions. Give effect, settlement and release distinct points. Shared semantics can use a slot, loan or owned object without inspecting how its supplier budgets it. |
| TD, Preparation and Discovery | Own source traversal, expansion, bounded search, compiler coordination, intermediate storage and diagnostics. Discovery also owns retrieval limits. Own executable output or hand it to its actual backing owner. Hold a cumulative job limit where repeated or delegated work can exceed a turn or input bound. |
| Servient | Own candidate and Thing records, admitted calls and continuing work, logical recipients, outstanding handoffs and retained results it supplies. Capture behavior and context, arbitrate current effects, and drive or arrange retirement. A Thing's idle mappings need durable backing. Concurrent calls can share a pool sized independently of idle Things. |
| Binding and codec | The Binding owns native configuration, exchanges, listener/session membership, correlation, buffers, delivery limits and last-user release, including SDK loans. The codec owns supported representations and bounds for decoding, encoding, intermediate storage and output it creates. Each qualifies the actual shapes it will handle. |
| Application and deployment | The application supplies bounded behavior where promised and owns business state, delegation and extra result copies. Deployment selects drivers, storage, SDK/OS limits, sharing policy and any quotas sold across participants. Process or hardware ceilings include the other owners and need target-specific evidence. |

**Host.** Use fallible, demand-sized construction and bounded containers
with checked growth. Use a move-only permit where independent contenders
share a specific ceiling. Where an explicit byte cap matters, the owner
can enforce actual allocation requests or an arena's committed bytes,
including required overlap. Name which quantity is measured. A flat debit
changes a counter. A buffer, fixed slot or exclusive loan supplies storage.
For example, a single eight-call service can enforce eight outstanding
calls across Bindings itself. A hard allocation-request cap for a particular
arena can be enforced there. Process RSS, allocator overhead and SDK/OS
storage are different quantities.

**Caller-owned.** Provision typed exchange and outcome slots, buffers and
immutable views from caller-owned storage. Check capacities through types or
construction, drive bounded steps with supplied time, and retain a slot or
loan until its actual last use. A static registration table can support the
same scoped management. A cooperative Host task and a manual driver enforce
the same effect, deadline, outcome and retirement rules with different
wake or stepping mechanisms. Qualify the inclusive cost of synchronous
callbacks and supported reentry. Use a forward cursor or bounded native
poll for one turn, and a cumulative limit only where job repetition needs
it. Local close has its own viable progress path.
[Profile contract](../docs/spec/runtime-safety.md#concurrency-and-execution-environments) ·
[Caller-owned Read evidence](../docs/evidence/constrained-finite-execution.md)

**Accepted work.** Acquire what is needed at each reversible step and keep
rollback available in the candidate itself. Before native custody transfer
or application entry, hold the real inputs, execution and settlement
backing. A promised value needs storage or a guaranteed loan for its
qualified envelope and a handoff path under pressure. An inline record
can carry both outcome and cleanup state. A separate owned outcome can
let an exchange release its socket earlier. A zero-copy result can keep
a native loan until disposal. The native right
retires only at its local quiescence or acknowledged transfer. The result
releases its immutable value and any retained quota on its final disposal,
even if an application has taken it and closed the Servient. Where a
release needs a scheduler turn or retry, keep the obligation runnable under
fresh-admission pressure. A bounded quarantine can retain unsafe-to-reuse
storage while the affected owner fences new work and finishes release.

| Interaction | Required custody and progress |
| --- | --- |
| Finite Consumer and Producer | Own the accepted exchange separately from reusable definition and Thing. On Producer ingress retain the exact reply and approved behavior before dispatch. A suspended parent releases its turn, keeps its reply and settles a refused child locally. Both accepted legs have their own authority, deadline and late evidence. Reuse a physical slot when its last obligation ends, even if a separately backed outcome is held. |
| Continuing Actions | Retain the original job correlation, grant, receipt and any promised terminal result outside the initiating exchange. Before entry or Invoke, arrange a serviceable later control schedule. Use serialized preemption/release, a control lane or a start bound where needed. Each accepted Query or Cancel retains its own native exchange and settlement. Terminal evidence changes job state independently of exchange retirement. Disclosure of a retained outcome follows its original identity and current permission. |
| Notifications | Ready required callback ingress before sending setup. The Binding retains unread native data. Demand plus actual backing allows transfer of one occurrence and its original reply right. An attributable item or reply failure retires individually while continuity and authority hold. Stop and local release remain drivable without receive demand. Producer emission preserves the evidence of each actual delivery path, including a qualified broker send with zero local subscribers. Bound recipients, overflow and outstanding replies where they occur. |
| Root operations and shared infrastructure | Preserve described member sets, direction, partial outcomes and actual atomicity or attribution. Bound variable member work. Share only compatible immutable definitions and native facilities. Each Thing and actual recipient has independent authority and custody. Removing a participant keeps the facility usable by siblings and the original accepted work. The Binding releases shared infrastructure at actual last use. |

Reuse an immutable definition over its qualified operand domain and
dependencies. Check changes at the affected owner. Bindings and Things can
share that definition while holding independent behavior, access context,
participation and work. Its backing survives through the last reference
from a preparer, instance or accepted obligation. [Checked reuse](../docs/spec/planning.md#reuse-and-final-producer-coverage)

Finite Producer paths exercise these lifetimes with real sockets and
caller-owned UDP. Continuing Action and Notification evidence covers
narrower capabilities. The proposed representations need their own
evidence. [Finite Producer publication and retirement](../docs/evidence/finite-producer-publication.md) ·
[Shared HTTP listener](../docs/evidence/producer-shared-http-listener.md) ·
[Action composition](../docs/evidence/consumer-action-composition.md) ·
[Notification composition](../docs/evidence/consumer-notification-composition.md)

## Let the actual deployment inform Form selection

1. Independent Preparation uses TD-resolved obligations and a specified
   target's stable capabilities and policy. It can use a determined
   compiler directly. Its intact, source-independent output carries
   coverage for its chosen assignment and the remaining conditions. A
   static author can supply that coverage by construction. A prepared
   operation alone qualifies only that operation.
2. Where the actual deployment is already known, let the façade's
   preparation and selection coordinator use effect-free, bounded
   qualification from the supplying owners *before* finalizing a choice.
   Provide stable worker envelopes as target facts where possible. Where
   compatibility requires a concrete entry, construct the candidate and
   check it against the assigned worker while the coordinator still has
   the source. Discard refused candidates at their original owners.
   Evaluate a coupled Action or Notification assignment as a unit.
3. A deterministically infeasible or incompatible candidate can give way to
   a legal fallback under the existing policy. Keep strict pins, wire
   interpretation and same-convention preference rules. Refuse a material
   ambiguity. Distinguish an exhausted search when it could change the
   answer. Current load, temporary outages and per-effect authorization do
   not select a different Form. A committed effect keeps its original
   mapping and evidence.
4. The source-free worker qualifies and installs the intact assignment, or
   refuses with the original bundle intact. If late facts invalidate a choice,
   the application or façade can return to Preparation with the original
   inputs and updated target facts. For Producer exposure, the equivalent
   coordinator uses late public facts from closed native setup to establish
   every final advertised branch and to reconsider affected choices before
   opening ingress.

Check mutable qualification facts in the same validity interval as local
commit. A stable owned assignment, a pin or owner-serialized invalidation
can order change against publication. A versioned check needs a sound
publication boundary as well as revisions. Complete linked callbacks
before the short commit and revalidate affected assumptions. Treat loss
of an assigned capability before commit as refusal or restaging. An
installed service's temporary unavailability follows its phase and
contract. Producer ingress readiness and any explicitly promised local
readiness need actual support at publication. Effects and disclosures
check their own current authority. [Selection and isolation](../docs/spec/planning.md) ·
[Publication and concurrency](../docs/spec/runtime-safety.md)

## What the PR #343 findings establish

These are reported observations at the review revisions linked below. Later
repairs narrow some findings. The underlying resource questions survive
those repairs.

| Reported finding | Architectural significance |
| --- | --- |
| A one-Property Read retained 128 cleanup units and a 65,536-byte allowance for report rows. At 129 Forms, unused fallback rows could block coverage. A stage reserved the entire 8 MiB scratch allowance before requesting more from the same pool. | Waste and false refusal from coupling inspection and capacity estimates to ordinary coverage. Bound actual selected output, live stage overlap and inspection separately. These cases were present in the base path and became prerequisites for the ordinary façade. [Initial resource review](https://github.com/yushun1990/clinkz-wot/pull/343#pullrequestreview-6186648767) · [Verified sizing repair](https://github.com/yushun1990/clinkz-wot/pull/343#pullrequestreview-6200342566) |
| Identical advertised capacity could be enforced by different configurations. Form vectors, call tables and key snapshots exceeded advertised contiguous limits. Delegated scratch escaped a per-operation total. A cloned static definition outlived its debit. | Real violations of the specific limits offered. Generic charging makes enforcement depend on every allocation and last reference being discovered by an outside ledger. An owner can enforce a narrower real limit directly. Shared limits that deployments still offer must hold across clones, callbacks and migration. [Capacity ownership](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4798010620) · [Allocation and scratch](https://github.com/yushun1990/clinkz-wot/pull/343#pullrequestreview-6190080147) · [Definition lifetime](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4808930830) |
| A zero association call quota, two cleanup units held by the admitted Thing, and later a Host retaining an unused UDP worker could each make the first Read impossible. At the last head the two-worker case needed 117,361 bytes under a 100,000-byte limit. | Idle feasibility is a product guarantee. The missed concurrent owners were defects under the offered cap. The repeated enumeration of retained allocations is a consequence of coupling deployment storage, prepared content and calls through the same broad pool. Provision real call capacity independently, or enforce relevant coexistence directly at an owner offering a shared ceiling. [Zero worker quota](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624864) · [Cleanup coexistence](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4808930816) · [Installed workers](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890306) |
| A required operand changed call backing. A `minLength` Write could never fit. A URI prefix plus its shortest legal value exceeded the native target cap. A legal JSON integer beyond `i64` and an exponent encoding were rejected by the minimum-size calculation. | The first three cases expose missing applied shape qualification. The last exposes a sizing calculation that rejected values the codec could handle. The earlier UDP failure on the same integer exposed a genuinely narrower codec domain. Use the actual codec and native fit check for these distinct obligations. [Variable backing](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624871) · [Mandatory body](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4808930821) · [URI expansion](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890311) · [JSON encodings](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890313) · [UDP codec](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4797122896) |
| The first HTTP Form had a permitted successful body beyond the actual limit. A pinned fallback performed a real Read. Separately, sequential checks of alternating worker availability let a replacement fence its incumbent. | Select on actual eligibility while alternatives remain available. Qualify a stable local assignment and preserve the incumbent on refusal. The alternating test demonstrates invalid composition of the predicate being checked. It leaves open which live facts ordinary admission needs to promise. [Form fallback](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890308) · [Dependency race](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4808930825) |
| Late allocation failure lost installed entries, then reentrant close could panic when recovery needed another allocation. Public reconstruction could splice a partial interface under another identity. | These are independent custody and coverage defects. Keep the complete declaration and original backing intact until commit. Return it directly under refusal, including when allocation fails and a callback closes the destination. [Lost input](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4797122916) · [Rollback allocation](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624879) · [Coverage](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624858) |
| Preference ranking and reentrant listing exceeded the intended work bound. A sibling's arena limit was reported as absence or unsupported meaning. Public work vectors and bank queries exposed irrelevant dimensions, including a static-entry cutoff derived from all resource kinds. | Bound the actual traversal, preference input and relevant delegates, and report limits where they occur. A global vector or array-shaped public accounting API couples callers to unrelated work and still misses uncharged callbacks or iteration. [Preference work](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624942) · [Reentrant listing](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624932) · [Sibling limit](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4808930837) · [Public accounting](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890316) |

## Evaluate the proposed Planning requirements

| Addition at the PR head | Disposition for this discussion |
| --- | --- |
| Actual codec and native worker support a legal representation of each used finite body role. | Retain the guarantee of realizable directional roles, legal branches and usable results. Master already requires it. Cover mandatory operands, continuations and controls too. A codec can establish its part by construction or with a sound fitting witness. A new protocol-neutral minimum-body method is unnecessary. |
| The smallest qualified request plus backing fits alongside unavoidable retained backing at every supplying pool. Independently releasable work may contend. | Retain feasibility with unavoidable overlap and the distinction from occupancy. Withdraw "smallest" as an architectural requirement, and make the guarantee about the complete local path, including output and retirement. A pre-backed lane or typed assignment can establish it directly. Enforce any real shared ceiling at its supplier. A cross-owner sum of backing declarations is only one possible implementation for a particular quota. |
| Publication coherently observes the complete assigned dependency set, including transient service availability. An inconsistent candidate cannot displace a live incumbent. | Retain coherent qualification of the actual assignment through commit and intact refusal for a coexisting replacement. Scope the validity requirement to capabilities, operands and required readiness. Drop the blanket snapshot of transient health. Two collects of non-reusable revisions can establish a common observation interval under their assumptions. Commit validity still needs an ordering against relevant change. Short-lived occupancy, peer reachability and live permission have their own outcomes. |

The `WP-200` addition couples a usable seal and separate inspection to a
finite Preparation bank covering scratch and work. Keep the complete
source-free handoff and independent inspection capacity. Bound live
simultaneous scratch and cumulative delegated work at their owner. Remove
the commitment to a bank. [PR Planning diff](https://github.com/yushun1990/clinkz-wot/pull/343/files#diff-aa5204451c45d38aa9af222a8197ce9f8ecf51deeb3bb94f820db0c8fc685e6f) ·
[Pinned Planning text](https://github.com/yushun1990/clinkz-wot/blob/d731898f291954633e0cd2e4e619a6e01ef8ecaf/docs/spec/planning.md) ·
[Dependency check](https://github.com/yushun1990/clinkz-wot/blob/d731898f291954633e0cd2e4e619a6e01ef8ecaf/core/src/consumer/finite.rs#L507-L526) ·
[Pinned work package](https://github.com/yushun1990/clinkz-wot/blob/d731898f291954633e0cd2e4e619a6e01ef8ecaf/docs/work-packages/WP-200-planning.md)

## Alternatives and direction

| Alternative | Benefit and cost |
| --- | --- |
| Repair and retain a shared generic ledger, possibly behind owner-specific façades | Can enforce a real, explicitly participating aggregate limit under concurrency. Retaining a broad flat schema repeats cross-owner estimates, overlap reconstruction and lifetime matching whenever a storage or execution mechanism changes. A successful debit still needs a fallible allocation or usable loan. |
| Prepay all paths at Thing admission or require fixed static partitions everywhere | Gives strong local availability when the supplier can hold actual capacity for every promised branch. It partitions idle Things and unknown final Producer members against worst cases. Fixed pools suit firmware with known shapes and an explicit availability commitment. |
| Use ordinary allocator and runtime behavior alone | Reduces machinery for reversible scratch and short-lived owned objects. Unbounded populations, an occupied reply queue after an effect and asynchronous native retirement still need concrete owners, bounds and progress. |
| Remove generic accounting and use owner-enforced limits with backed handoffs | Keep bounded storage and work at each real growth point. Attach ownership to structures or loans and use a quota only for a concrete shared limit. This makes local paths simpler and requires explicit deployment design where there is a shared bottleneck or a promised concurrency floor. Ordinary setup can encounter later contention and unwind. |

Recommend the last alternative. Eliminate the generic Engine accounting
system as an architectural mechanism, including the public flat resource
schema, cross-layer reservations, cleanup quotas, work vectors, footprint
projections and generic byte observers. Preserve an actual cap in the
pool, arena, queue or tenant owner that supplies it. A cleanup slot may be
necessary where a distinct backlog can build, and a byte cap may be
necessary for a named device arena or quota. Existing accepted work must
retain its actual backing either way. Preparers can use limits for the
operations they drive, and Bindings can meter native resources internally.
[Current Host accounting](../core/src/host_accounts.rs) ·
[Current work vector](../foundation/src/budget.rs) ·
[Resource migration #335](https://github.com/yushun1990/clinkz-wot/issues/335)

The remaining product choices concern what deployments promise. Which
deployment needs aggregate tenant isolation or advance availability, in
what units, over which owners and for which operations? Which supported
constrained target needs a hard RAM, allocation or turn deadline, and what
does its SDK or hardware actually supply? Would an application require
Consumer replacement to depend on the candidate's transient local
readiness? Is an exclusive-route replacement gap acceptable for the v1
Host profile? These requirements could justify specific reserved lanes,
arenas, scheduling or topology changes.
[Delivery scope and replacement](../PLAN.md#production-delivery)

## Implications for PR #343 and migration

Keep #343 paused for architectural challenge. The public HTTP/UDP case,
scoped management and intact source-free interface establish the right
vertical slice to pursue. Preserve the semantic TD and related-Form work,
located refusal and lossless rollback where they serve that slice. Revisit
the proposed bank, generic feasibility projection and minimum-size
interfaces before they become public architecture. The feasibility check
and Form selection belong to one upstream qualification decision in the
integrated path. A separately prepared assignment has the same worker
qualification and atomic publication boundary.

If the direction survives challenge, converge the affected Planning,
Foundation, SPI, runtime and evidence owners through existing architecture
change control. Migrate the finite public path and its callers together,
then follow the remaining live consumers through Action, Notification,
Producer, TD and Discovery paths. Replace obsolete APIs, projections,
generators and checks as their last supported callers migrate. Preserve
any retained aggregate promise across cutover by sharing the actual
remaining capacity, draining old holders or transferring each claim once.
Reassess historic evidence tied to legacy accounting at its original scope.
[Replacement-oriented migration](../AGENTS.md#implementation-judgment) ·
[Capacity work package](../docs/work-packages/WP-000-foundation.md) ·
[Architecture change control](../ARCHITECTURE_GOVERNANCE.md#architecture-change-control)

For independent challenge, try to defeat the proposed owner boundaries
with an actual deployment constraint. In particular, test whether a legal
fallback can win with effect-free qualification, whether a schema and URI
operand can be feasible only in combination, and whether a pinned
assignment survives a callback that withdraws capacity or authority.
Challenge the retirement path with an occupied shared service, a held
result across replacement and two contenders for its released unit. For
continuing work, exercise a deferred Cancel on the original job and a
required Notification reply while a sibling progresses. Check the same
semantic outcomes with Host and caller-owned storage. These cases can
disprove the design without using a ledger reading as the oracle.
