# Reassess Notification execution architecture and Binding SPI

**Status** MIGRATED. The Owner approved the reviewed architecture and the
temporary MQTT availability gap. The proposal below records the investigation
at its reviewed revision. [Decision](../docs/ADRs/0025-semantic-engine-and-binding-runtimes.org) ·
[Notification contract](../docs/spec/interaction-core.md#notification-conversations) ·
[Cutover sequence](../PLAN.md#notification-migration)

## Recommendation

Use independent WoT subscriptions over Binding-owned reception. The Engine
handles an occurrence on application demand, checks its meaning and authority,
and keeps accepted work through its actual last use. Bindings and SDKs own unread
ingress, compatible sharing, ordering and native delivery policy. Lifecycle
progress remains available without data demand.

Make local stop, mapped cancellation, remote effect evidence and local
retirement independent. Reuse finite exchange ownership for described controls
where it fits. Preserve stronger termination, gap handling and late evidence as
qualified capabilities. Peer-enforced expiry is optional. Retire both handwritten
MQTT runtimes and qualify future SDK support with its actual guarantees.

## Basis for the choice

WoT Architecture 1.1 describes Property state and asynchronous Events. TD 1.1
gives Forms and distinct Event roles for setup, data, reciprocal response and
cancellation. The webhook example returns a Thing-issued ID and shows its use
in a separate control Form with URI variables. These semantics work with a
local pull, stream or callback API over native push. Queue depth, demand timing
and loss observability are deployment and mapping choices. The WoT Scripting
API illustrates callback delivery and a subscription handle as a Group Note.
[WoT Architecture 1.1 §6.5](https://www.w3.org/TR/2023/REC-wot-architecture11-20231205/#sec-interaction-model) ·
[TD 1.1 Event roles](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#eventaffordance) ·
[TD webhook example](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#webhook-example-serialization) ·
[Scripting API §8.11](https://www.w3.org/TR/2023/NOTE-wot-scripting-api-20231003/#the-subscribeevent-method)

The independent review compared master `8a7f21bc` with #316 at `c0534c36`.
With four Events backed by the Binding and one Host queue item, eager
prefetch exposed one one-way Event and counted three drops. With required
replies it fenced the subscription before the first exposure. Demand-led
driving delivered all four in order. The separate direct-pull probe retained
the one reply transferred during revocation and left the other three with the
Binding. Its old reply retired after a successor answered its own Event. The
review also reproduced two open defects. A rejected duplicate stop changes
the original settlement, and a same-filter successor can acquire its
predecessor's data or loss. These are results at the reviewed revision and
SDK versions.
[Independent review](https://github.com/yushun1990/clinkz-wot/pull/316#pullrequestreview-6097782438) ·
[Duplicate stop](https://github.com/yushun1990/clinkz-wot/pull/316#discussion_r4725858727) ·
[Successor ingress](https://github.com/yushun1990/clinkz-wot/pull/316#discussion_r4725858725)

The goal remains controllable and secure observation, subscription and
unsubscription in both WoT roles. Preserve the distinct setup, data, response
and cancellation roles and described root collections with their member schemas.
Preserve bounded cleanup, truthful outcomes and independent service under load.
An application can require a stronger guarantee and receive an explicit refusal
when the selected mapping cannot supply it. The review distinguishes these
promises from eager FIFO behavior and handwritten transport.
[Enduring product goals](../docs/architecture/00-system-goals-and-context.md#goals) ·
[Architectural assessment](https://github.com/yushun1990/clinkz-wot/pull/319#issuecomment-7240848553)

## Responsibilities and lifetimes

| Owner | Holds and enforces |
| --- | --- |
| TD, Planning and Core | Shared affordance and directional schema meaning, selected Forms and their qualified guarantees, semantic handoff, original identity, evidence and retirement contracts. |
| Servient | Original Thing/Consumer incarnation, independent logical subscriptions, current authority, accepted semantic work and its evidence. Producer publication qualifies every advertised Form. |
| Binding | Native reception, delivery eligibility and source evidence, compatible sharing, callback fencing, observed native status, original command handoff and retirement. |
| SDK and peer | Native transport, framing, correlation, session mechanisms and actual wire effects. The Binding qualifies their use. |
| Application and deployment | Required guarantees, receive demand, reaction to gaps, any explicit buffering above the handoff, and progress for actual runnable owners. |

Keep prepared meaning, the logical subscription, native participation, accepted
delivery/reply, mapped exchange and promised result independently owned.
Consume identities before exposure, including on refused admission. Back
accepted work, its promised outcomes and cleanup at the owners that can enforce
them. Retire original local work or transfer it to a qualified owner that
acknowledges the backing and obligation. A collected report keeps its original
evidence, identity, coordinate and report capacity. A Thing-root subscription
uses its selected root Form and original member schemas.
[ADR-0025](../docs/ADRs/0025-semantic-engine-and-binding-runtimes.org) ·
[Current semantic contract](../docs/spec/interaction-core.md) ·
[Sharing cases](0082-logical-physical-subscription-decoupling.md)

### Shared sources and assigned occurrences

An occurrence can acquire its original recipient inside the SDK or Binding.
Data already assigned to a subscription, its attributable loss, exclusive
reply right and original command result stay with that owner across
replacement. Unassigned data from an intentionally shared source can go to
recipients eligible at the mapping's declared admission point. Check source,
Thing, member, filters, compatible security and current authority. A live-only
join excludes known pre-join backlog. Replay, freshness, ordering,
deduplication and authenticated source proof require their own evidence
when promised.

A shared callback address may serve compatible one-way recipients. The review's
indistinguishable POSTs show that a route alone cannot identify a remote
registration. When per-registration identity determines security, filters,
eligibility or who may answer, qualify a discriminator, separate receiver or
quiescence barrier. Decline reuse if that attribution cannot be established.
A reciprocal reply follows its original native exchange and retains an
exclusive owner. WebSub illustrates a mapping in which a topic and callback
identify a registration.
[Callback reassessment](https://github.com/yushun1990/clinkz-wot/pull/319#discussion_r4727469674) ·
[WebSub registration identity](https://www.w3.org/TR/2018/REC-websub-20180123/#subscriber-sends-subscription-request)

### Demand and ownership transfer

Establishment secures the original identity, native participation and rollback,
and any described setup work or promised result before acceptance. Activate on
qualified setup evidence and a current continuing grant. Offer an occurrence for
semantic handoff against explicit demand and actual backing. Check the original
recipient or shared-source eligibility, target/member, representation and schema.
Recheck current authority around linked callbacks and before disclosure.
A rejected or late occurrence retains its original reply through disposition.

Before acceptance, dropping or timing out a receive withdraws demand, even
after a wake. An unclaimed occurrence remains with its ingress owner under
that owner's policy. A Binding that may write asynchronously to lent storage
must acknowledge the end of the loan before reuse. After acceptance, exactly
one owner holds the occurrence and original reply through use or disposal.
Abandonment follows that owner's retirement path. Keep a deferred loan scoped
to its own item or backing and release the exclusive execution turn before
application code can hold it across a wait. Independent subscriptions can
progress while the item is held.
[Abandoned receive and loan findings](https://github.com/yushun1990/clinkz-wot/pull/319#discussion_r4727181289)

A reciprocal response uses the original exclusive opportunity, its member's
response schema and fresh dispatch authority. Keep accepted input through its
actual last use. Optional decline retires the opportunity. Required responses
need actual native reply capacity and a qualified refusal/failure boundary.
A protocol ACK conveys its native meaning. An application reply requires its
own data and effect. Concurrent accepted replies require backed admission.
Application copies and optional Host prefetch have their own owners. Local
demand confers no wire backpressure.

### Independent progress and native health

Observe local stop, revocation, deadlines, known native failures and gaps,
and retirement without data demand. Passive stop can fence inside a callback.
A pending receive, reply, control or held result must leave other runnable
owners able to progress. A Host driver makes the affected owner or service
runnable on local lifecycle change or observed native status. Keep changes
observable through readiness registration and recheck before parking.
Ordinary data readiness wakes a receiver with outstanding demand. A manual
deployment observes changes on its next supplied turn. A wake enables progress
and grants no authority.
[Parked lifecycle finding](https://github.com/yushun1990/clinkz-wot/pull/319#discussion_r4727181282)

Bindings and SDKs detect native faults and expose their actual scope. Distinguish
interruption, terminal failure and uncertain continuity. An in-band end can
remain behind unread data, as the review's two HTTP streams demonstrate.
A pull-only mapping can discover it on the next native read. Prompt idle
detection requires a qualified native mechanism and stated scheduling
assumptions. Forward observed status without drawing another payload into
the Engine. If policy forbids crossing a withdrawal and regrant, qualify an
observable invalidation or grant generation. Fence or invalidate affected
backlog under the original grant so later permission cannot revive it.
[Native health finding](https://github.com/yushun1990/clinkz-wot/pull/319#discussion_r4727181285) ·
[HTTP/1.1 chunked coding](https://www.rfc-editor.org/rfc/rfc9112.html#section-7.1)

### Ordered gaps

Report a known attributable gap before the next affected handoff in the
mapping's delivery order. Count a drop once, and only when its owner can
attribute it. Distinguish a gap with a known count from uncertain continuity.
An item refused by disclosure policy remains a policy decision. The application
can react to the ordered signal or select automatic stop-on-gap for that
subscription. Siblings can choose differently while sharing native ingress.
If missing information prevents an authorized handoff or safe reply correlation,
fence or resynchronize before the affected work. Property coalescing requires
its declared policy. Events retain their occurrence semantics. A required loss
guarantee must be qualified at the dropping boundary.
[Gap reassessment](https://github.com/yushun1990/clinkz-wot/pull/319#discussion_r4727469768)

### Local stop, mapped control and retirement

Local stop fences disclosure immediately, including after authority withdrawal.
Drive local retirement of each original owner to acknowledged disposal or
transfer. A native receiver can release while its accepted reply or mapped
work remains independently owned. A local cause or cleanup fault keeps its
own meaning alongside the peer outcome.

Mapped cancellation is a separate authorized effect. If policy or capacity
refuses it before dispatch, return the original input and leave the
otherwise-authorized subscription and its original control usable for a
fresh explicit attempt. Where native reception remains live, the application
can keep receiving while the mapped effect is pending. An explicit combined
request fences locally and reports both outcomes. If later remote cleanup is
promised, retain a bounded control capability with the original registration,
selected Form and validated operand. Retaining it grants no authority to dispatch. Every new
submission requires current authority for that original operation and actual
destination. An accepted command owns or explicitly borrows its operand
through actual use. Release an operand that was never lent on definitive
withdrawal. Observe accepted work independently of dispatch authority.
Returning evidence to an application follows its disclosure contract.
An overlapping or later request leaves previously accepted work and
settlement evidence intact.
[Refused cancellation reassessment](https://github.com/yushun1990/clinkz-wot/pull/319#discussion_r4727469532)

Distinguish no submission, accepted work with pending evidence, a peer
acceptance pending enactment, confirmed removal or authoritative absence
of the original registration, definite peer refusal, and unknown effect.
Report any established cutoff for new peer deliveries separately from work
already committed and any proven quiescence. A qualified HTTP DELETE can
return 202 before enactment or 204 after enactment. A definite 403 can coexist
with successful local release. Retain an immutable snapshot at settlement. Back an independent original
receipt if later evidence is promised. A retry needs fresh authority, a time
or attempt bound and the same original registration. An endpoint meaning
“current” can resolve to a successor even when the method is idempotent.
[HTTP DELETE](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.3.5) ·
[HTTP idempotency](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2) ·
[Retry and refusal evidence](https://github.com/yushun1990/clinkz-wot/pull/319#issuecomment-7240848553)

Confirmed removal records that the peer removed the original registration.
For a renewable mapping, a lasting remote cutoff also requires proof that
previously accepted renewal work cannot re-create the registration after
termination or modify a successor. The qualified peer, Producer mapping,
Binding or native SDK must ensure this through an original-registration
precondition at effect, ordering proven at the peer, or an equivalent
native guarantee. When the cutoff cannot be proven, report confirmed
removal and outstanding renewal evidence separately and refuse a caller
requirement for the lasting cutoff. Local retirement proceeds independently.
[Renewal/removal finding](https://github.com/yushun1990/clinkz-wot/pull/319#discussion_r4727683543)

### Optional peer-enforced expiry

Ordinary Bindings and Producers qualify local participation and whichever
remote capabilities their mapping offers. Local ownership follows actual
last use and needs no clock. Native session lifetime follows the protocol or
SDK. A session cleanup trigger and scope, such as MQTT 5 expiry after
disconnection, can qualify for the obligations it actually ends. Shared
session cleanup also needs authority over its affected participants. A local
operation timeout bounds waiting and leaves the peer effect to its own evidence.
[MQTT 5 session expiry](https://docs.oasis-open.org/mqtt/mqtt/v5.0/os/mqtt-v5.0-os.html#_Toc3901230)

Peer-enforced expiry is an optional offer, absent by default. A grant identifies
the original registration, its time origin, effective term and any accepted
renewal. At the cutoff the peer stops admitting new deliveries for that
registration. Work already committed has its own evidence. Qualify the actual
peer, Form, protocol version, effective configuration and negotiated grant
against the requested bound. A one-shot grant needs no renewal path. A Producer
that offers expiry honors the cutoff across restart. An accepted renewal
can change the cutoff under the mapping's rules. A late renewal cannot revive
an expired original registration. Remote lease state, renewal, timers and any
expiry polling belong only to the mapping that offers them. The common
contract needs no lease manager.
[Final reviewer clarification](https://github.com/yushun1990/clinkz-wot/pull/319#issuecomment-7241028602) ·
[WebSub §5.3](https://www.w3.org/TR/2018/REC-websub-20180123/#hub-verifies-intent)

If the bound must cover a registration whose setup reply is lost, qualify
peer enforcement before creation or arrange agreement before creation.
Rejecting an overlong grant after possible peer creation protects local
activation only. Qualify explicit cancellation, session cleanup, expiry
or bounded retry to the guarantee the application actually requires.
A mapping that falls short refuses that requirement explicitly.

### Reuse at the SPI boundary

Keep native participation, demand-led handoff, observed status and actual
release as capabilities. Keep protocol-specific fault detection, expiry,
session and retry mechanics at the Binding, SDK or peer that supplies them.
Use a native receive handle, quiescence or attributable command token where
it fits. Let concrete mappings determine method shape, wake representation
and backing layout.

Reuse Finite Interaction's refusal with original input, accepted exchange,
normal/late outcome and acknowledged retirement for described bounded
requests. Continuing Action shows how to retain the original operand and
resolve and authorize the exact control destination and credential audience.
Apply that pattern to notification meaning. The receive fence governs the
original reception. A fresh DELETE has its own authority and exchange
lifecycle. Reuse only mechanics the concrete callers share.
[Finite owned start](https://github.com/yushun1990/clinkz-wot/blob/c0534c3647c128204a13d11d84cd78bf3c03081d/core/src/binding.rs#L3278-L3300) ·
[Finite progression](../core/src/execution.rs) ·
[Action control dispatch](https://github.com/yushun1990/clinkz-wot/blob/c0534c3647c128204a13d11d84cd78bf3c03081d/servient/finite/src/consumer_action.rs#L881-L905)

For the webhook, acquire the callback endpoint and its rollback before
advertising its address. Qualify early callbacks, validate the Thing-issued
setup ID and retain the original operand even if the application reads a
copy. Resolve and authorize the separately selected control Form from that
operand. Apply actual-destination policy to the Producer's callback dispatch
too. A missing or malformed ID after possible creation fences activation and
preserves the possible remote effect. Local release remains available. The
review's private IDs reached the right DELETE paths while policy saw only
the setup path. The selected TD path also refused Event URI variables before
Binding qualification. Admit the demonstrated Form pair through Planning
with explicit operand provenance.
[HTTP counterexample](https://github.com/yushun1990/clinkz-wot/pull/316#pullrequestreview-6097782438) ·
[Destination authority](0120-uri-variable-execution.md) ·
[Security scope #294](https://github.com/yushun1990/clinkz-wot/issues/294)

### Producer and constrained deployments

Keep Producer publication's exact source/route, target and data roles, fresh
effect authority, native emission and independent settlement. Broker-managed
fan-out can have zero Engine subscriber records. An application-admitted
callback subscription has an original logical owner and an owner-scoped,
non-reused registration identity. Its Binding owns native matching, delivery,
callback exchange and retirement. Qualify idempotent removal and any peer
cutoff the mapping advertises. An advertised removal defines when the Producer
stops admitting callbacks for that registration and how it handles accepted work. An isolated failure stays with its work.
Required-member or shared-service loss fences its actual dependents. A healthy
publication can continue while a prior result is held.
[Producer publication](../core/src/publication.rs) ·
[Independent work #296](https://github.com/yushun1990/clinkz-wot/issues/296)

Host and constrained deployments share the semantic and retirement guarantees.
A caller-owned profile can lend backing for the handoff, reply, control and
settlement it actually uses, with manual progress and supplied time for the
operations that need it. Host can adapt readiness to its executor. Existing
caller-owned Read and Action demonstrate ownership and progress patterns.
Notification qualification needs its own evidence.
[Read](../servient/finite/src/borrowed_consumer.rs) ·
[Action](../servient/finite/src/borrowed_action.rs) ·
[Constrained fixture](../tools/architecture-fixtures/constrained-consumer/src/lib.rs)

## MQTT cutover

Withdraw and delete both handwritten roles before or with the first incompatible
SPI change. Include framing, packet IDs, writers and session machinery,
registrations, examples, workspace and downstream dependencies, CI entry
points and active capability claims. Move portable lifecycle evidence into
neutral or downstream tests and keep broker-facing acceptance cases for #317.
A temporary MQTT availability gap is a release trade-off. Host HTTP/HTTPS
remains the v1 target. A demonstrated deployment continuity requirement can
justify one atomic withdrawal and SDK replacement.
[Roadmap](../PLAN.md) · [SDK cutover #317](https://github.com/yushun1990/clinkz-wot/issues/317)

Use real broker and independent standard-client evidence to qualify the
replacement. Review compared SDK operation tokens, queue admission and
attributable send completion, native streaming ownership, and convenience
buffering that hid overflow. Evaluate the actual bounds and evidence in #317.
A shared-source PUBLISH can be valid for an eligible recipient. A replacement
that needs its own SUBSCRIBE cannot acquire data or loss while the predecessor
is being removed and the replacement is still ineligible. MQTT 3.1.1 permits
PUBLISH before SUBACK and buffered deliveries after filter removal. Where
per-registration attribution matters, ACK or filter equality alone is
insufficient. Qualify a boundary, isolate the receiver or refuse that reuse.
[SDK evidence](https://github.com/yushun1990/clinkz-wot/pull/316#pullrequestreview-6097782438) ·
[Replacement finding](https://github.com/yushun1990/clinkz-wot/pull/316#discussion_r4725858725) ·
[MQTT 3.1.1 §§3.8.4 and 3.10.4](https://docs.oasis-open.org/mqtt/mqtt/v3.1.1/os/mqtt-v3.1.1-os.html)

For Producer QoS 0, queue acceptance proves handoff to the SDK. Preserve
`LocallyPublished` for attributable completion at the declared local send
boundary. Interrupted or uncorrelatable work can remain uncertain. Local
completion is compatible with zero deliveries. Qualify broker loss, replay
and reconnect against the original authority and generation. Physical writer
release remains independent of collected results.
[Publication effect](../core/src/publication.rs) ·
[MQTT 3.1.1 §4.3.1](https://docs.oasis-open.org/mqtt/mqtt/v3.1.1/os/mqtt-v3.1.1-os.html)

## Disposition of existing mechanisms

| Disposition | Mechanisms |
| --- | --- |
| Retain | Original identities, selected associations and member schemas, application execution authority, exclusive reply rights, bounded retirement and backed settlement. Preserve Producer qualification, native sharing, described root operations and independent Preparation. |
| Simplify | Keep only the admitted participation, actual handoff/reply, mapped work and promised evidence. Scope deferred loans to their own backing. Drive runnable owners independently. |
| Reuse selectively | Finite exchange refusal, accepted work, owned normal/late outcomes and retirement. Continuing Action's original operand and actual-destination checks. Caller-owned storage and progress patterns. |
| Replace | Eager receive and queue-driven cursor behavior with demand and explicit handoff. Separate mapped dispatch, observed effect and local retirement. Preserve per-subscription gap reactions, including automatic stop-on-gap, over ordered evidence. |
| Delete | Mandatory Engine FIFO, its queue-size/byte controls and staged overflow lane, and the whole-root delivery loan. Retire legacy execution prepayment with its last users. Delete both handwritten MQTT runtimes and their active integration paths. |

Shrinking the mandatory FIFO would still duplicate ingress admission. Raw SDK
callbacks would make applications reconstruct semantic validation, authority and
reply cleanup. A universal finite or continuing runtime would conflate native
reception with a short exchange. Universal remote leases would impose expiry
obligations on otherwise usable mappings. Independent native participation,
optional described effects and qualified guarantees cover the demonstrated
cases with the existing ownership model.

## Proposed migration and review boundary

1. **Decide in #318.** Independently review the contract and the MQTT withdrawal
   against the documented cases, then record Owner approval. Project the
   accepted changes into the existing authorities. Keep #316 held during the
   decision and retain its protocol-neutral identity, first-cause, local
   ownership and bounded-progress evidence. Preserve the separate #314
   Preparation objective.
2. **Preserve evidence and retire the handwritten fixture.** Move reusable
   regressions into neutral and downstream tests and delete both MQTT
   implementations before or with the first incompatible SPI change.
3. **Cut over the retained paths.** Falsify the handoff with an abandoned wait
   after wake, an accepted reply across replacement, an application-held
   result concurrent with sibling progress, and a gap before the next
   affected handoff. Test per-subscription stop and continue on shared
   ingress. Exercise Host lifecycle wake/recheck and the next supplied
   constrained turn, with native terminal status both observed out of band
   and still behind unread data. Preserve first cause and keep duplicate
   stop admission errors out of the original settlement.
4. **Qualify the mappings.** In #297 test refused mapped cancellation while
   reception and the original control remain usable, a definite peer refusal
   alongside local release, and delayed POST and DELETE across replacement.
   Exercise both eligible shared-source delivery and a mapping requiring
   per-registration attribution. Where expiry is offered, verify the
   granted cutoff, accepted renewal if supported, and a lost setup reply
   against any promised orphan bound. For a renewable mapping that promises
   a lasting cutoff, exercise the accepted-renewal/removal race in
   [#297](https://github.com/yushun1990/clinkz-wot/issues/297).
   Also qualify an ordinary mapping without expiry. In #317 carry forward
   original MQTT eligibility, loss, SDK evidence and independent retirement
   in both roles. Use #299 for
   caller-owned backing, supplied progress and a representative no-std
   build. #296 retains cross-family work isolation.

Review should be able to falsify the proposal with a required WoT capability
that needs different handoff ownership, an accepted native effect whose
evidence cannot survive local release, or a supported profile that cannot
supply bounded progress and backing. Use the resulting integration evidence
to settle the precise interface.
