# Engine Resource Ownership, Capacity and Admission Semantics

**Status** DISCUSSING. The product contract of ordinary Thing admission remains an Owner decision.

I recommend admitting a Thing when its complete described interface has a
compatible implementation on the assigned facilities, with serviceable
controls, settlement and retirement. Reject known deterministic
incompatibilities. An otherwise qualified Thing can be admitted even when
the deployment cannot establish that its first interaction will fit. The
owners of an actual interaction must secure what they owe before accepting
it. A deployment can separately promise an idle capacity envelope or
capacity available to a caller under contention.

The comparison uses master `605edd57eca307684e0ff73248acb1bba2a03d06` and
PR #343 head `d731898f291954633e0cd2e4e619a6e01ef8ecaf`. Master supplies
the accepted architecture. The first version of this topic proposed removing
generic accounting while retaining positive end-to-end feasibility at every
ordinary admission. This revision reopens that premise. The implementation
PR and its reviews supply counterexamples at their respective revisions.
[Original proposal](https://github.com/yushun1990/clinkz-wot/blob/cd764e1dee1dd261740f72e6390a5a218f77d2be/workspace/0135-engine-resource-ownership-capacity-admission.md) ·
[Master authority](https://github.com/yushun1990/clinkz-wot/blob/605edd57eca307684e0ff73248acb1bba2a03d06/docs/spec/authority.toml) ·
[PR #343](https://github.com/yushun1990/clinkz-wot/pull/343) ·
[Review of the pinned head](https://github.com/yushun1990/clinkz-wot/pull/343#pullrequestreview-6202893204)

## Start with the work the product owes

A gateway consumes a pump, exposes pressure from it, observes changes and
handles an alarm. A client can Invoke a described Action and later choose
among its offered controls on the same job. A pending gateway Read may hold
an inbound reply while an independent outbound Read uses the pump. The
parent must settle even if the child is refused. Each accepted leg keeps
its own settlement and release obligations. Other Things on the listener
must be able to advance, and a late reply must still belong to its original
registration after replacement. Small devices need these same properties.
The W3C Recommendations describe the operations an application can choose
and how Forms express their communication requirements. ClinkZ chooses
what returning a local Thing means for capacity and retirement.
[Product goals](../docs/architecture/00-system-goals-and-context.md) ·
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

| Boundary | Proposed guarantee visible to the caller |
| --- | --- |
| Interpret, prepare or inspect | Bound input work, delegated search, scratch, output and diagnostics. Keep a resumable cursor and its owners when yielding. Return a located refusal or inconclusive limit when the assessment stops. Selected definitions survive loss of the TD and compiler. Inspection has its own storage and output bound. |
| Admit or replace a Thing | Establish complete coverage, actual worker and facility compatibility, and the ownership and ordering needed for every lifecycle. Back the registration itself. A failed coexisting candidate returns protected inputs and preserves the incumbent. On Producer exposure secure rollback before each reversible acquisition, keep ingress closed, and commit the final members, public facts, behavior and readiness together. |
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

ADR-0026 gives a concrete reason for complete coverage. A monitor that
can read pressure but lacks the described alarm cannot consume that pump
as a whole. The Owner accepted the cost of refusing such a TD. The product
goals also require bounded growth, dependable teardown, replaceable Bindings
and equivalent interaction semantics on Host and constrained deployments.
Each calls for checks at an identifiable boundary. None identifies an
application entitlement to execution headroom merely from registering a
name. Master goes further in `PREP-ADMIT-001`, `RES-OWNER-001` and the idle
success requirement for an advertised forwarding proxy. These provisions
require a feasible local path within documented limits. They leave open how
long that conclusion holds as other Things take up durable storage.
[Product goals](../docs/architecture/00-system-goals-and-context.md#goals) ·
[Complete-interface decision](../docs/ADRs/0026-complete-interface-admission.org) ·
[Ordinary consumption](../docs/spec/planning.md#the-contract-of-ordinary-consumption) ·
[Foundation](../docs/spec/foundation.md) · [Forwarding](../docs/spec/runtime-safety.md#original-effects-and-composed-work)

| Guarantee | What the application or deployment can rely on under the proposal |
| --- | --- |
| Complete semantic capability | Required at admission. Cover every effective named and root operation, data direction, security requirement, permitted response, application result and applicable later choice. A Consumer may choose a usable Form per independent effect and must qualify related choices together. A Producer must serve every alternative it advertises. |
| Compatibility with the assigned implementation and facilities | Required at admission. The actual worker understands the definition and supports its instance operands, codecs, security mechanisms and native facilities. An installed, compatible on-demand client factory can satisfy this condition. A protocol name or a hope that someone will install a driver cannot. Live permission is checked at use. |
| Structural lifecycle feasibility | Required at admission. Identify who can hold, transfer, settle and retire each right, what drives local release, and a legal ordering for coupled work. A Pending Query that consumes the only token needed for a subsequent Cancel contradicts the promised choice. The issue is the ownership and release rule even if all memory is free. |
| Quantitative resource feasibility | A stronger claim that, for each promised branch, at least one consistent combination of legal operands, encoding, native envelope, simultaneous backing and control schedule fits a specified deployment envelope. A profile can establish this. Ordinary admission rejects contradictions established by the assigned owners and their documented limits. It need not construct a fitting witness for each branch. |
| Current resource availability | Acquire what this boundary actually needs. Registration can fail for lack of durable storage, or exposure for lack of a ready route. Each later start, control or handoff acquires its own backing. A positive observation of free capacity expires as soon as a competitor can take it. |
| Explicit advance availability | A supplier promises usable capacity for specified callers, operations and sizes over a stated interval and workload. The deployment protects that capacity, including overlap, at every participating owner through the agreed release point. One tenant entitled to one call during saturation is a stronger promise than one call fitting on an idle system. |

Complete support still needs positive evidence. If bounded qualification
runs out of work before establishing the wire convention, the decoder for
a permitted success, or the owner of a consumed reply, return an inconclusive
limit and decline admission. Check caller values and reply-supplied
destinations when known, using the qualified rule. An unknown byte peak
alone leaves the ordinary assignment eligible. Its caller can choose an
operation later and receive a specific limit outcome if that use cannot
be backed. Inspection can report partial coverage separately.
[Preparation and selection](../docs/spec/planning.md) ·
[Data, security and outcomes](../docs/spec/interaction-core.md)

### What a growing fleet would have to preserve

Consider millions of idle Things and one shared allocator. Use 100 units
for a small, illustrative slice of that system. Durable registrations and
installed workers hold 95. An incumbent Read needs four more units at its
peak. A new Thing retains two units and its own smallest call needs one.
Its registration and its own feasibility check can both succeed. Three
units remain. The incumbent Read can no longer start even after every
active exchange drains. If other durable owners take those last three
units, even the one-unit call is blocked. Repeated retries cannot free
durable storage. The repository's separate fleet measurement varied idle
instances and native lanes independently up to 10,000 instances. The
million-Thing scenario is an analytical counterexample.
[Fleet workload and measurement scope](../docs/evidence/consumer-multi-instance-scaling.md)

A **point-in-time** proof can truthfully say that a branch fit the
deployment at admission. It expires on a relevant change and supplies no
right at first use. A **maintained** idle-feasibility promise must protect
incumbents against later admissions, persistent SDK growth, and reductions
or transfers of capacity. The deployment can exclude a competing allocation,
grow the supply, reclaim other storage, or withdraw affected promises under
their terms before the change takes effect. It must keep the assumptions
valid or requalify the affected assignments. A common protected pool can
cover one idle start for many Things. When owners enforce stable envelopes,
one qualification can cover many registrations through later changes in
occupancy. Sharing this protection avoids per-Thing reservations or rescans.

The invariant nevertheless needs an owner with authority over every
competing use of each bottleneck. Independent suppliers can enforce
composable limits or give enforceable commitments to a deployment owner.
A Binding Compiler cannot stop another tenant's SDK from retaining memory.
Checking several free-space counters in succession cannot preserve a joint
promise. Maintaining an idle floor therefore commits real capacity policy
even without an Engine ledger. It still permits two simultaneous callers to
contend for the last unit and implies neither fairness nor bounded latency.

Under the proposed ordinary contract, the fleet may keep registrations and
refuse starts until capacity returns, even indefinitely if nobody releases
storage or expands the deployment. Report the enforcing owner, phase, limit
and retry conditions as far as known. Sustained pressure alone establishes
no expiry time. A change to an assigned codec, route or continuation contract
does require qualification for affected new uses or fencing that assignment.
Routine heap occupancy creates no corresponding duty to revisit every Thing.
Work already accepted retains its original authority checks, backing and
retirement owner across either change. [Scoped registration and replacement](../docs/spec/runtime-safety.md#scoped-thing-addressing)

### A hard contradiction and a missing size proof

A Binding with a fixed 64-byte target and a 23-byte literal prefix can rule
out a required URI component whose every legal expansion adds at least
42 bytes. A hard quota of zero on the only required exchange path also
rules out the assignment. A compatible service with zero *currently running*
workers and a configured means to start one on demand remains eligible.
Use the TD facts, actual implementation and documented restrictions at
qualification. A Binding must report a hard incompatibility it can already
establish from those facts while a legal fallback can still be selected.
A strict pin or an uncovered required branch then yields a located refusal.
[URI counterexample](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890311) ·
[Fixed zero call quota](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624864)

A codec that only delivers signed 64-bit integers cannot claim the TD's
unrestricted integer role, even if a sample Read returns `7`. In another case,
a sizing routine rejected a valid 4,096-byte JSON object because it counted
the decimal digits for a member the codec accepted as `1e18`. One oversized
candidate cannot establish that every legal encoding exceeds the cap. Schema
alternatives, URI escaping, content coding and header framing can couple
constraints on the *same* value. Separate fitting examples at the codec
and Binding can also give a false positive. A universal positive test would
require these owners to convey enough information to compose their witnesses,
recheck their shared dependencies, or construct the whole path. Moving that
duty out of the Engine redistributes it across the extension boundary.
[Narrow UDP decoder](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4797122896) ·
[Valid encoding refused by sizing](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890313)

A third-party SDK might accept bounded inputs, return intact offers on
refusal and provide original reply custody and a bounded local close, yet
expose no reliable peak allocation for a negotiated encoding. Those
behavioral facts can qualify ordinary use. An SDK that can consume an
exclusive reply without any accountable disposition fails structural
qualification. A deployment promising a hard memory ceiling needs evidence
covering the SDK too. If actual use reveals a previously unknown fixed
limit that rules out a whole required branch, report it and fence the
affected assignment for new use pending correction or requalification.
A refusal of one value or repeated allocation failures give insufficient
evidence to withdraw the capability.
[Native delivery and retirement](../docs/spec/binding-spi.md) · [Environment failure scope](../docs/spec/foundation.md#host-allocation-and-environment-failure-scope)

## Alternative admission contracts

| Contract | What the caller gains | Cost, limit or counterexample |
| --- | --- | --- |
| Require positive end-to-end feasibility at admission | Within stated idle conditions at commit, each branch has at least one locally fitting execution. Useful when commissioning firmware with stable memory and native facilities. | Even a correct existential witness says little about the caller's particular value or tomorrow's fleet. Independent Bindings must establish joint fit or decline workloads they could serve. One oversize example can falsely exclude a usable Form. |
| Maintain that feasibility for every registered Thing | While the registration and conditions hold, draining independent work leaves a possible start for each promised branch. | Later Thing admissions, SDK allocations and configuration changes must respect the incumbent floor. A pool sized for a single idle call still allows a competing caller to take it first. |
| **Require complete semantic, implementation and structural qualification. Reject known deterministic incompatibilities.** | Every described choice has an assigned implementation, including later controls. A third-party Binding can supply a behavioral contract for refusal, custody and release while keeping its allocator private. | An unrecognized fit problem may first appear at execution. An otherwise qualified Thing may never serve a call under sustained pressure. A device whose commissioning contract requires evidence that its command fits needs the stronger qualification. |
| Add an explicit deployment feasibility or availability commitment | A fixed image can certify a request envelope at idle. A deployed service can separately promise one eligible tenant Read up to a stated size even while other tenants saturate it. Both use the ordinary semantic and lifecycle checks. | Name the operations, sizes, concurrency, workload, suppliers, validity and release or requalification conditions. Protected capacity can sit idle. Reserving a Servient record cannot secure the last exchange in a shared SDK. Decline the stronger promise when any required supplier cannot honor it. |
| Register a TD and discover support on first use | Cheap registration, even before any execution implementation is assigned. | A pressure Read can work while an alarm lacks a receiver, a permitted reply lacks a decoder, or Query consumes the only continuation for Cancel. Inspection can serve cataloguing. Exposing this as an ordinary Thing would undo the complete-interface decision. |

Both an ordinary application and a tenant with reserved capacity can
supply a TD and deployment once and choose an operation later. The party
offering the extra commitment supplies the resource model. A third-party
Binding can keep wire encoding and allocation policy private.

## Give capacity and progress to their real owners

| Owner | Smallest responsibility that establishes the guarantee |
| --- | --- |
| Core and Foundation | Define operations, directional meaning, identity, time, evidence and ownership transitions. Give effect, settlement and release distinct points. Shared semantics can use a slot, loan or owned object without inspecting how its supplier budgets it. |
| TD, Preparation and Discovery | Own source traversal, expansion, bounded search, compiler coordination, intermediate storage and diagnostics. Discovery also owns retrieval limits. Own executable output or hand it to its actual backing owner. Hold a cumulative job limit where repeated or delegated work can exceed a turn or input bound. |
| Servient | Own candidate and Thing records, admitted calls and continuing work, logical recipients, outstanding handoffs and retained results it supplies. Capture behavior and context, arbitrate current effects, and drive or arrange retirement. A Thing's idle mappings need durable backing. Concurrent calls can share a pool sized independently of idle Things. |
| Binding and codec | The Binding owns native configuration, exchanges, listener/session membership, correlation, buffers, delivery limits and last-user release, including SDK loans. The codec owns its supported representations and limits on decoding, encoding, intermediate storage and output. Each reports relevant fixed restrictions and enforces its limits on actual data. |
| Application and deployment | The application supplies bounded behavior where promised and owns business state, delegation and extra result copies. Deployment selects drivers, storage, SDK/OS limits, sharing policy and any quotas sold across participants. Process or hardware ceilings include the other owners and need target-specific evidence. |

On a Host, a service limited to eight outstanding calls can acquire storage
on demand and enforce that ceiling across Bindings. The application can
keep many idle Things and pay for execution when it uses them. On a board,
the application can lend storage and drive bounded steps with supplied
time. A fixed buffer can make a quantitative fit check cheap, or the board
can supply a buffer of known size only at the call. A borrowed result
occupies that buffer until disposal. Both profiles bound what they own,
including synchronous callbacks, and keep local close runnable. A hard
process or device RAM claim additionally covers allocator, stack and native
storage on the named target.
[Profile contract](../docs/spec/runtime-safety.md#concurrency-and-execution-environments) ·
[Caller-owned Read evidence](../docs/evidence/constrained-finite-execution.md)

**Accepted work.** Acquire what is needed at each reversible step and keep
rollback available in the candidate itself. Before native custody transfer
or application entry, hold the real inputs, execution and settlement
backing. A promised value needs storage or a guaranteed loan for its
qualified envelope and a handoff path under pressure. An inline record
can carry both outcome and cleanup state. A separate owned outcome can
let an exchange release its socket earlier. A zero-copy result can keep
a native loan until disposal. The native right retires only at its local
quiescence or acknowledged transfer. The result
releases its immutable value and any retained quota on its final disposal,
even if an application has taken it and closed the Servient. Where a
release needs a scheduler turn or retry, keep the obligation runnable under
fresh-admission pressure. A bounded quarantine can retain unsafe-to-reuse
storage while the affected owner fences new work and finishes release.

### Where each interaction acquires its obligations

| Case | What has to work when the Thing is admitted | What can be refused, and what is owed after acceptance |
| --- | --- | --- |
| Finite Consumer | The selected Form has the required request, security, response branches and application presentations. Missing support for a permitted success disqualifies that Form. | A start may refuse before consuming the caller's input. An oversized reply discovered after a Write is a failure of the original call with its actual effect evidence. Its owner must settle and retire it and avoid replay after a possible effect. |
| Finite Producer | Stage actual route membership with ingress closed and cover every final outward Form. An unsupported advertised alternative or exclusive route collision prevents publication. A coexisting incumbent survives a failed replacement. | A busy route can decline new ingress under its mapping. Before behavior entry, capture original authority, behavior, request and exclusive reply, and back its outcome and release. A later arrival or route replacement cannot take that reply. |
| Continuing Action | Invoke and all offered Query and Cancel branches can refer to the same job. A serial worker qualifies if it can release or preempt a pending Query independently when only Cancel could finish it. | Two Servients sharing a worker can together fill every slot with jobs waiting for Cancel. The supplier must preserve a control path or refuse the start that would strand it. Independent contention may still refuse a new control. Keep each job's correlation, grant, receipts and outcome. Each accepted control settles once and retains its native work through release. A time bound on Cancel needs an additional scheduling and capacity commitment. |
| Notification | Setup, occurrence, any obligatory reciprocal reply and stop belong to the original subscription. A webhook needs a compatible callback facility and attempt-specific readiness before sending setup. | The Binding retains unread data until demand and usable backing meet. After transfer, the occurrence owner owes its original reply or mapped refusal and retirement. Isolate a failed item while correlation and continuity hold. Local stop and release progress with zero receive demand. Lossless buffering or bounded delivery latency require separate backing. |
| Composed gateway Read | A specifically advertised forwarding service needs compatible inbound and outbound implementations and a legal way to hold the parent reply while driving the child. A parent that holds the only slot the mandatory child can use until the child succeeds is a known contradiction even on an idle gateway. | The parent can yield and settle the original reply with the mapped failure if the child refuses. Each accepted leg has its own authority, deadline and retirement even if the parent times out. Reserving enough capacity for a successful forward under a stated load costs capacity on both legs. An arbitrary application's optional child is admitted when it actually asks. |
| Root operations and shared facilities | Cover described member sets, direction and native group effects. A loop over leaf calls cannot establish a root operation's atomicity. Each committed participant can be withdrawn independently. | Preserve member attribution, actual partial effects and the disposition of each delivery path. Retrying a refused path cannot duplicate a completed Event. Withdrawal keeps original work and independent siblings serviceable. A promised fan-out or concurrency floor must cover its actual recipients and shared bottlenecks. |

Reuse an immutable definition over its qualified operand domain and
dependencies. Check changes at the affected owner. Bindings and Things can
share that definition while holding independent behavior, access context,
participation and work. Its backing survives through the last reference
from a preparer, instance or accepted obligation. [Checked reuse](../docs/spec/planning.md#reuse-and-final-producer-coverage)

Four existing cases on the master product tree exercise these distinctions.
A UDP Action rejects an incompatible control receiver before sending and
then uses a compatible receiver on the original token. A Producer sharing
an HTTP listener rejects an unsupported advertised Form and rolls back a
colliding route while its sibling still replies. A caller-owned UDP Producer
returns a refused offer intact with its deadline and later reuses the output
buffer only after its holder releases it. A Notification fixture retires a refused
required reply and delivers another occurrence on the same subscription.
These observations establish duties at specific handoffs. None measures an
idle fleet floor or qualifies an opaque SDK.
[UDP control pairing](../tools/architecture-fixtures/open-consumer/tests/action.rs#L1326) ·
[Shared HTTP publication](../protocol-bindings/protocols/http/tests/composed_thing/shared_listener.rs#L341) ·
[Caller-owned reply](../servient/finite/tests/borrowed_producer.rs#L227) ·
[Notification refusal and retirement](../servient/finite/tests/notification.rs#L2437)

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
   Use relevant declared worker restrictions as target facts. Where
   compatibility requires a concrete entry, construct the candidate and
   check it against the assigned worker while the coordinator still has
   the source. Discard refused candidates at their original owners.
   Evaluate a coupled Action or Notification assignment as a unit.
3. A candidate with an established deterministic incompatibility can give
   way to a legal fallback under the existing policy. An otherwise qualified
   Form with an unknown quantitative fit remains eligible under ordinary
   policy. A separately requested capacity commitment can narrow that set.
   Keep strict pins, wire interpretation and same-convention preference
   rules. Refuse a material ambiguity. Distinguish an exhausted search when
   it could change the answer. Current load, temporary outages and per-effect
   authorization do not select a different Form. A committed effect keeps
   its original mapping and evidence.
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
| A zero association call quota, two cleanup units held by the admitted Thing, and later a Host retaining an unused UDP worker could each make the first Read impossible. At the pinned head the two-worker case needed 117,361 accounted bytes under a 100,000-byte limit. | The idle-fit conclusion was wrong under the contract being tested. The zero quota directly disqualifies a path that requires a unit. Extending a positive certificate to cover an installed sibling worker requires knowledge of shared backing and its lifetime. The proposed ordinary contract enforces the actual cap and acts on known contradictions. A deployment claiming idle fit still owes the combined qualification. [Zero worker quota](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624864) · [Cleanup coexistence](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4808930816) · [Installed workers](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890306) |
| A required operand changed call backing. A `minLength` Write and a required URI expansion exceeded their fixed limits. A legal JSON integer beyond `i64` and an exponent encoding were rejected by the minimum-size calculation. | Honor an established lower bound that exceeds the actual native cap. Distinguish it from a size estimate that excludes a valid encoding, and from the earlier UDP decoder that genuinely lost part of the integer domain. The last case still requires rejection for incomplete semantic support. [Variable backing](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624871) · [Mandatory body](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4808930821) · [URI expansion](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890311) · [JSON encodings](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890313) · [UDP codec](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4797122896) |
| The first HTTP Form had a permitted success whose smallest body exceeded the actual limit. A pinned fallback performed a real Read. Separately, sequential checks of alternating worker availability let a replacement fence its incumbent. | Apply a known hard limit while alternatives remain available. Order changes to required capabilities against the replacement commit and preserve the incumbent on refusal. Sampling transient availability on several workers cannot establish a common interval of readiness. [Form fallback](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890308) · [Dependency race](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4808930825) |
| Late allocation failure lost installed entries, then reentrant close could panic when recovery needed another allocation. Public reconstruction could splice a partial interface under another identity. | These are independent custody and coverage defects. Keep the complete declaration and original backing intact until commit. Return it directly under refusal, including when allocation fails and a callback closes the destination. [Lost input](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4797122916) · [Rollback allocation](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624879) · [Coverage](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624858) |
| Preference ranking and reentrant listing exceeded the intended work bound. A sibling's arena limit was reported as absence or unsupported meaning. Public work vectors and bank queries exposed irrelevant dimensions, including a static-entry cutoff derived from all resource kinds. | Bound the actual traversal, preference input and relevant delegates, and report limits where they occur. A global vector or array-shaped public accounting API couples callers to unrelated work and still misses uncharged callbacks or iteration. [Preference work](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624942) · [Reentrant listing](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624932) · [Sibling limit](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4808930837) · [Public accounting](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890316) |

## Evaluate the proposed Planning requirements

| Addition proposed in PR #343 | Disposition under the recommended contract |
| --- | --- |
| Actual codec and native worker support a legal representation of each used finite body role. | Require positive directional support and application presentation for every permitted branch. Apply any established contradiction between schema, codec and mandatory envelope. An owner may use a fitting witness or a native constructor where it helps. Only the stronger capacity claim requires evidence of joint fit. |
| The smallest qualified request plus backing fits alongside unavoidable retained backing at every supplying pool. Independently releasable work may contend. | Withdraw the whole-Thing proof obligation from ordinary admission. Enforce concrete caps at the owners that grow. Secure rollback for registration and the actual overlap needed for accepted work. A deployment promising a floor must cover its participating pools and changes in retained backing. |
| Publication coherently observes the complete assigned dependency set, including transient service availability. An inconsistent candidate cannot displace a live incumbent. | Hold the checked capabilities, operands and required local readiness valid through commit. Preserve a coexisting incumbent if the candidate fails. Short-lived occupancy, peer reachability and live permission have their own outcomes at use. |

The `WP-200` addition couples a usable seal and separate inspection to a
finite Preparation bank covering scratch and work. Keep the complete
source-free handoff and independent inspection capacity. Bound live
simultaneous scratch and cumulative delegated work at their owner. Remove
the commitment to a bank. [PR Planning diff](https://github.com/yushun1990/clinkz-wot/pull/343/files#diff-aa5204451c45d38aa9af222a8197ce9f8ecf51deeb3bb94f820db0c8fc685e6f) ·
[Pinned Planning text](https://github.com/yushun1990/clinkz-wot/blob/d731898f291954633e0cd2e4e619a6e01ef8ecaf/docs/spec/planning.md) ·
[Dependency check](https://github.com/yushun1990/clinkz-wot/blob/d731898f291954633e0cd2e4e619a6e01ef8ecaf/core/src/consumer/finite.rs#L507-L526) ·
[Pinned work package](https://github.com/yushun1990/clinkz-wot/blob/d731898f291954633e0cd2e4e619a6e01ef8ecaf/docs/work-packages/WP-200-planning.md)

## Decision for the Owner

The strongest argument for positive qualification is discovering a permanent
mismatch at commissioning. A Write may already have taken effect when its
caller learns that the published success response exceeds a fixed limit.
Even an idle proof for one legal response leaves larger responses exposed.
A device that must handle every response in a specified range needs that
range qualified end to end. A tenant entitled to start such a call under
load additionally needs enforceable supply through the promised interval.
Peer success still depends on the peer.

For ordinary admission I recommend accepting the cost of discovering an
unknown quantitative limit at use, including on the first idle attempt.
Requiring every extensible Host to prove joint fit buys earlier detection
at the cost of rejecting capable assignments whose suppliers cannot
produce that evidence. For an already accepted obligation, protecting the
promised outcome, its original rights and its local release is universal,
even on a Host that offers zero advance capacity.

Removing the flat resource schema, work vectors and generic reservations
addresses one implementation cost. Keeping the ordinary end-to-end proof
would still require someone to establish joint fit across all supplying
owners and to coordinate changes for any maintained floor. Those costs follow
from the product promise. A deployment with a real shared quota can enforce
it at the supplier. An allocator alone cannot keep a reply serviceable once
its owner has allowed an effect. The universal resource duties are bounded
growth, intact pre-acceptance refusal, and backed handoff and local retirement
for work that has crossed that boundary.
[Current Host accounting](../core/src/host_accounts.rs) ·
[Current work vector](../foundation/src/budget.rs) ·
[Resource migration #335](https://github.com/yushun1990/clinkz-wot/issues/335)

One comparison would distinguish the alternatives on the same Binding.
Provide an SDK with trustworthy handoff and close semantics and no size
estimator. Ordinary admission should succeed. Exhaust fresh call capacity
after registration, recover the intact refused input, release capacity and
complete a call on the same registration. Exhaust it again after an
exclusive reply has been accepted and observe that original reply settle
once and retire. With an explicitly backed one-call entitlement, exhaust
only the unreserved supply and require the entitled call to start. Supply
a fixed envelope that demonstrably rules out a required branch and verify
that ordinary selection finds a legal fallback or refuses the Thing.

If the Owner adopts this direction, the change belongs in
`PREP-ADMIT-001`, `RES-OWNER-001` and the idle forwarding requirement.
The actual-worker, Form selection and deferred-construction rules would
apply the revised eligibility criterion. Discovering missing semantic
support at first use would still be a defect. Preserve `PREP-COVER-001` final Producer coverage,
`EXEC-ACTION-001` joint controls, `EXEC-NOTIFY-001` original replies,
`RES-HANDOFF-001` backing and `SAFE-CLEANUP-001` retirement. The work
packages and evidence would then distinguish tests for deployment capacity
claims from tests for capability and safe refusal. Master still owns the
current contracts. PR #343 stays paused while this choice is open.
[Active requirements](../docs/spec/authority.toml) ·
[Capacity work package](../docs/work-packages/WP-000-foundation.md) ·
[Architecture change control](../ARCHITECTURE_GOVERNANCE.md#architecture-change-control)
