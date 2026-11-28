# Reassess Notification execution architecture and Binding SPI

**Status** Discussing. This proposal asks for independent architectural review and
Owner approval. [Decision issue #318](https://github.com/yushun1990/clinkz-wot/issues/318)

## Recommendation

Use independent WoT subscriptions over a Binding-owned receive capability. A
Consumer requests one semantic handoff when it has somewhere to put it. Servient
validates and authorizes that occurrence and keeps the actual accepted delivery
or reply through retirement. Unread occurrences stay with the Binding or SDK.
A separate maintenance turn observes authority, native health and retirement
even when the application never asks for data.

Execute described, finite setup or stop operations with the existing exchange
ownership model where it fits. A broker filter or native subscriber uses its
own participation. The default settlement snapshots observed evidence and
releases the execution context. A mapping that promises a later result supplies
a separate bounded receipt. Delete both handwritten MQTT paths after preserving
their reusable lifecycle evidence. A maintained SDK can provide MQTT again
after the contract has been decided and the mapping qualified.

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
predecessor's data or loss. The probes establish these behaviors at the reviewed revision and SDK
versions.
[Independent review](https://github.com/yushun1990/clinkz-wot/pull/316#pullrequestreview-6097782438) ·
[Duplicate stop](https://github.com/yushun1990/clinkz-wot/pull/316#discussion_r4725858727) ·
[Successor ingress](https://github.com/yushun1990/clinkz-wot/pull/316#discussion_r4725858725)

## Responsibilities and lifetimes

| Owner | Holds and enforces |
| --- | --- |
| TD, Planning and Core | Shared affordance and directional schema semantics. Select a usable Form and compatible concrete services. Prepare a setup and control pair where the mapping requires it. Core defines the semantic handoff, original identity, effect evidence and retirement contracts. |
| Servient | Current Thing/Consumer generation, independent logical subscriptions, admission and local cancellation, data and response authorization, any accepted handoff and its reply, and final evidence. Producer publication qualifies every advertised Form. |
| Binding | Native compiled mapping, receive capability, exact native attribution and source evidence, compatible sharing, bounded unread ingress and callback fencing, command handoff and native retirement. A service owns accepted native work through completion, quiescence or acknowledged transfer. |
| SDK and peer | Protocol transport, framing, native IDs, ACKs, session/worker and wire delivery behavior. The adapter uses their actual bounds and evidence. |
| Application or optional adapter | When to receive, process or copy delivered values, and any explicit prefetch, batching, filtering, channel, callback dispatch or application queue. A deployment supplies bounded turns or an executor for actual readiness. |

Keep the immutable definition, logical subscription, physical receive lease,
accepted occurrence/reply, optional control exchange and collected report as
distinct lifetimes. A consumed or refused identity is never reused. Attach a
late callback, command result, loss or reply to its original identity through
replacement. A report retains only its promised evidence, own slot, identity
and actual coordinate backing. Sharing a compatible native filter gains no
WoT authority. A Thing-root conversation uses its selected root Form and
original member schemas. It remains one logical subscription with member
attribution. [ADR-0025](../docs/ADRs/0025-semantic-engine-and-binding-runtimes.org) ·
[Current semantic contract](../docs/spec/interaction-core.md) ·
[Sharing cases](0082-logical-physical-subscription-decoupling.md)

### Consumer execution

1. **Establish.** Back the logical identity, native receive lease/rollback,
   promised result and any selected setup work before accepting the obligation.
   Commit activation only on qualified setup evidence and a current continuing
   grant. Bind native ingress to this lease's generation at admission.
2. **Receive on demand.** Make a bounded offer into an empty, exclusive handoff
   position. One-way data can be lent for immediate use. A deferred handoff,
   rejected/late candidate or reply keeps only its required backing. Verify the
   original recipient, target or member, source proof when required, media and
   schema. Check current authority around linked callbacks and before exposing a
   deferred value. A denied item is disposed with its original reply. Stop,
   replacement and continuing-grant loss fence further disclosure. An
   application copy is a separate owner.
3. **Respond.** The accepted occurrence carries its exclusive native reply right
   where qualified. Use that member's exact response schema and fresh authority
   at dispatch. Retain the accepted input and backing actually borrowed by
   the reply until its last use. Optional decline releases the opportunity.
   Required responses need actual native capacity and a defined refusal/failure
   boundary when the application cannot accept. A protocol ACK supplies no
   reciprocal application data.
4. **Maintain and release.** Visit original owners in bounded turns. Passive
   stop is available inside a callback. Reentry into a native drive remains an
   application-turn decision. A pending reply yields to lifecycle checks and
   healthy siblings. A Binding exposes readiness, terminal failures and loss
   without requiring a new payload handoff. Closing alternates among existing
   pending owners when necessary. The receiver can release while an accepted
   reply still retires. At settlement, original local work is disposed or
   explicitly transferred to an owner with actual backing. The remote effect
   remains independently reportable.

One accepted handoff at a time per subscription is the baseline. An idle
subscription holds control state and its native lease. Unread data lives
with the native owner. If a mapping requires concurrent
accepted replies, it needs actual slots for those exchanges and a tested
admission boundary. A Binding may use a ready SDK receiver directly, a bounded
handoff at a callback/thread boundary, or a qualified native backlog. A slow
application gets the selected mapping's retention, ordering and overflow
policy. Count only attributable observed drops, once. A counted-loss guarantee
requires evidence at the dropping boundary. Local demand confers no wire-flow
guarantee. Property coalescing requires a declared policy. Events keep their
occurrence semantics. If ingress policy forbids retaining data across grant
withdrawal, fence or invalidate the native backlog under its original grant
before it can be handed off under a later grant. Refuse the mapping if that
boundary cannot be enforced.

### Setup, cancellation and the smallest SPI change

Keep a bounded native participation with establishment/health observation,
a demand-only candidate offer, and acknowledged local release or qualified
whole-owner abort. A passive native status/wake can provide health where the
SDK already has it. Share the service driver across compatible leases. Changes
to lease readiness or progress convey no application execution authority.
Reuse the original candidate and reply contract where it expresses the right
ownership. Tighten the contract that reports health independently of data
demand. These are required capabilities. Let the representative mappings
determine whether status needs its own method or an existing readiness path.

For a separately described control, use an explicit bounded dispatch with
pre-effect refusal returning the original operand, or acceptance returning an
original work owner. The subscription is fenced as soon as stop is requested.
The authorized stop turn can offer the exact control before native detachment
can consume its eligibility as housekeeping. An unavailable admission slot
returns the refusal to that caller. It implies no automatic retry. Upon
acceptance, the exchange or SDK owns a copy, a moved operand or an explicit loan
through its actual last use. The caller can release a never-lent operand on
definitive refusal or withdrawal. Observe the accepted command independently
of its original dispatch permission. New submissions get fresh authority and
backing. A repeated or late stop reports its own refusal
and leaves the original command and settlement intact.

Reuse the Finite Interaction start/refusal, result and local retirement
mechanics for an actual bounded request/response. Reuse Continuing Action's
pattern of retaining an original continuation, resolving its selected control
destination, and authorizing the exact destination before dispatch. Apply that
pattern to notification-specific meaning. The current finite operation
inventory and Action replies are family-specific. Extract only the small
exchange or destination code the second caller can actually share. A native
SDK token can implement original command ownership without manufacturing
a request/response carrier. A local detach with no described remote command
has no such exchange.
[Finite owned start](https://github.com/yushun1990/clinkz-wot/blob/c0534c3647c128204a13d11d84cd78bf3c03081d/core/src/binding.rs#L3278-L3300) ·
[Finite progression](../core/src/execution.rs) ·
[Action control dispatch](https://github.com/yushun1990/clinkz-wot/blob/c0534c3647c128204a13d11d84cd78bf3c03081d/servient/finite/src/consumer_action.rs#L881-L905)

In the webhook case, acquire the callback endpoint and retirement path before
advertising its address to the Thing. Qualify the selected mapping's behavior
for callbacks arriving before activation. Validate the returned ID and retain
it with the original subscription even if the application reads a copy.
Resolve the separately selected control Form from the original operand and
authorize that exact operation, destination and credential audience. Apply
the same rules to the Producer's actual callback destination. A malformed or
absent ID after possible remote creation fences activation and records the
possible effect. Local release is still possible. Require the original
validated operand for cancellation. The review's two IDs
reached the right private HTTP DELETE paths, while the existing composed policy
saw only the setup path. The selected TD path also rejects Event URI variables
before Binding qualification. Admit the demonstrated mapping deliberately
through Planning. A TD example alone cannot infer arbitrary control-operand
provenance or link every pair of Forms. [HTTP counterexample](https://github.com/yushun1990/clinkz-wot/pull/316#pullrequestreview-6097782438) ·
[Destination authority](0120-uri-variable-execution.md) ·
[Security scope #294](https://github.com/yushun1990/clinkz-wot/issues/294)

Record first local cause, local retirement faults and the evidence of the
mapped effect independently. A peer's definite HTTP 403 remains visible
alongside successful local release. A command whose effect may have escaped
can remain uncertain. A matching broker ACK describes the attributable broker
command. An explicit later-result promise requires its own receipt and actual
capacity, including disposal when the observer disappears. Otherwise report the
snapshot observed at local settlement and keep it immutable. A blocked local
release still holds its original owner independently of whatever the peer said.

### Producer and constrained deployments

Keep Producer publication's explicit source/route, exact target and data
shape, fresh effect authority, native emission and independent settlement.
Broker-managed fan-out uses one emission and can have zero local subscriber
records. For an application-admitted callback subscription, the Producer owns
acceptance, the returned ID and the logical obligation. Its Binding owns the
listener, native matching, delivery and callback exchange. A failing emission or
reply affects its original work. Only loss of a required member or shared
service fences the corresponding dependents. A result can stay held after
releasing a shared writer.
[Producer publication](../core/src/publication.rs) ·
[Independent work #296](https://github.com/yushun1990/clinkz-wot/issues/296)

Use the same semantic transitions with different backing on constrained
deployments. A caller can supply a typed subscription, one handoff or reply,
an optional exchange and a result slot, with manual progress and supplied time.
Only needed roles occupy storage. Host can own the equivalent slots and adapt
readiness to its executor. Demand-led handoff and locally enforced bounds apply to both. Existing
caller-owned finite Read and Action slots demonstrate
storage and progress patterns. Notification behavior at that boundary still
needs its own fixture and resource evidence.
[Read slot](../servient/finite/src/borrowed_consumer.rs) ·
[Action slot](../servient/finite/src/borrowed_action.rs) ·
[Constrained fixture](../tools/architecture-fixtures/constrained-consumer/src/lib.rs)

## MQTT cutover

Start qualification with the SDK closest to the actual mapping. Paho Rust's
operation tokens are a strong candidate for the current Host QoS 0 mapping.
Its C worker, allocations and callback quiescence need qualification. The
review's convenience stream hid overflow from the receiver. A counted
adapter can own the single bounded callback handoff instead. rumqttc offers a
Rust event loop and bounded request channel, with different submission and
completion evidence. The two reviewed QoS 0 outgoing events used ID zero.
Qualify original attribution rather than inferring it from that ID. The AWS
CRT streaming probe demonstrates SDK-level filter sharing and callback
retirement, with a QoS 1 subscription in the tested path. Zenoh subscriber
undeclaration is a source-reviewed example of independent lease teardown.
These are selection inputs for #317.
[Independent SDK probes](https://github.com/yushun1990/clinkz-wot/pull/316#pullrequestreview-6097782438) ·
[Paho callback/stream source](https://github.com/eclipse-paho/paho.mqtt.rust/blob/53d47faebc7070bef696d99b220eb1c5e0599c90/src/async_client.rs#L1260-L1294) ·
[rumqttc event loop](https://docs.rs/rumqttc/0.25.1/rumqttc/struct.EventLoop.html#method.poll) ·
[CRT stream ownership](https://github.com/awslabs/aws-c-mqtt/blob/770376de6a4a3255f14389828cd9092cecb63578/include/aws/mqtt/request-response/request_response_client.h#L128-L174) ·
[Zenoh subscriber](https://docs.rs/zenoh/1.10.1/zenoh/pubsub/struct.Subscriber.html#method.undeclare)

MQTT 3.1.1 permits PUBLISH before SUBACK and permits delivery of buffered data
after a filter is removed. UNSUBACK also acknowledges a request for an absent
filter. Packet or topic equality therefore gives no WoT generation proof.
Only admit setup-era data and loss that the adapter can attribute to the new
lease's eligible ingress. If the SDK and selected protocol provide no such
boundary on a reused session, isolate the successor with a fresh native
receiver/session or decline that sharing. This gives up some reuse to preserve
original attribution. It also avoids imposing a stronger wire guarantee than
the protocol supplies. [MQTT 3.1.1 §§3.8.4 and 3.10.4](https://docs.oasis-open.org/mqtt/mqtt/v3.1.1/os/mqtt-v3.1.1-os.html)

For Producer QoS 0, queue acceptance proves handoff to the SDK. Preserve
`LocallyPublished` only when the SDK provides an attributable completion at the
declared local send boundary. Interrupted or uncorrelatable work can be
`Uncertain`. Local send completion is compatible with zero deliveries, including
broker rejection under QoS 0. Test full queues, original token and callback
retirement, and terminal broker loss. Disable or qualify offline replay and
reconnect for the selected authority and generation. Keep framework policy and
native service configuration outside Core. [Publication effect contract](../core/src/publication.rs) ·
[SDK send probes](https://github.com/yushun1990/clinkz-wot/pull/316#pullrequestreview-6097782438) ·
[MQTT 3.1.1 §4.3.1](https://docs.oasis-open.org/mqtt/mqtt/v3.1.1/os/mqtt-v3.1.1-os.html)

## Disposition of existing mechanisms

| Disposition | Mechanisms |
| --- | --- |
| Retain | Independent `NotificationIdentity`, selected association, `NotificationKind` and `NotificationSchemas`, exclusive Consumer turn, original member and authority checks, `NotificationResponse` ownership and a separately backed `NotificationSettlement`. Retain native matching/sharing, publication qualification and the standalone Preparation objective. |
| Simplify | The `RawNotificationServient` / `ConsumerNotifications` lifecycle retains a live participation, actual handoff or reply, optional setup/control owner and original evidence. Keep a unique receive cursor, shallow rotation or direct driving, and service references through their actual last use. |
| Reuse selectively | Finite exchange admission, owned normal/late outcomes and retirement. Continuing Action's typed continuation and actual-destination authorization pattern. Reuse caller-owned storage patterns on constrained targets. |
| Replace | Unit-only establishment for selected setup results, combined mapped submission/observation/retirement in `poll_close(Some(input))`, and remote outcome cases unable to express known peer refusal. Use optional backed control exchanges with explicit acceptance and original evidence. Replace eager `step` prefetch and queue-based `front`/`advance` with explicit demand and any acknowledgement the accepted handoff needs. |
| Delete | The Engine delivery `VecDeque`, `RawNotificationLimits.queue_items` and `queue_payload_bytes`, Host `NotificationOverflow` and the staged overflow lane. Keep real late/handoff backing at its actual owner. Remove legacy execution prepayment and obsolete generic resource reservations as their last users migrate. Delete the handwritten MQTT Consumer and Producer protocol clients including framing, packet-ID management, writers, timing and session machinery, registrations and build/test paths that require them. Keep mapping and evidence logic only where it has an active caller. |

## Alternatives and limits

| Alternative | Consequence |
| --- | --- |
| Shrink the mandatory Engine FIFO to one | Keeps two admission points and the reproduced overflow. One exclusive *demanded* handoff with actual backing closes that gap. |
| Give applications raw SDK callbacks | Can avoid buffering, while making every application rebuild original-target validation, authority and reply cleanup. A Binding callback can wake an application turn or offer into explicitly backed storage. |
| Use Finite Interaction or Action as the universal notification driver | Reuses a state machine at the cost of assigning long-lived native reception and service ownership to a short exchange. The two lifetimes have different readiness and release points. |
| Add acceptance states to one universal close method | A small change for native-only leases, with setup results, separate destinations and peer outcomes still external to that method. Keep an optional exchange where the selected Form calls for it. |
| Delay deletion until an SDK is ready | Preserves fixture availability while coupling independent work. The roadmap targets Host HTTP/HTTPS for v1. Prefer a temporary MQTT gap after migration of evidence. An actual deployment continuity requirement would favor a single withdrawal-and-replacement cutover. |

## Proposed migration and review boundary

1. **Decide in #318.** Independently review the capability split with the neutral
   direct-pull and SDK evidence and the Thing-issued-ID counterexample. Seek
   Owner approval of the exposed behavior, including the end of mandatory
   prefetch and the fixture gap. Then project the accepted clauses into the
   existing Core, Binding SPI, Runtime Safety and Planning authority. Use the
   existing resource contracts.
2. **Recover the small semantic changes from #316.** Keep #316 held during the
   decision. In a successor based on the accepted contract, preserve its owner-
   backed slot, non-reused identity, first-cause and independent retirement
   regressions. Fix the refused duplicate stop. Replace queue-specific tests
   with demand, saturation, native failure and reply-retirement cases, including
   a refused candidate and same-route successor. Reuse the part of the
   migration that retires obsolete execution resources. #314 continues to own
   independent Preparation and remains a separate objective.
3. **Withdraw and delete the handwritten fixture.** Move generic evidence into
   protocol-neutral tests or an independently authored downstream Binding.
   Remove the old Consumer and Producer from workspace and downstream
   dependencies, examples, CI and current capability claims before the first
   incompatible SPI change. Git history preserves comparison evidence. Couple
   deletion to replacement only if there is a demonstrated availability
   requirement.
4. **Cut over the retained execution paths.** Drive the demand and maintenance
   boundary in the neutral and downstream fixtures. Prove independent release
   while a reply, control or application-held result waits. Add only the
   setup/control handoff needed by the selected webhook case and actual
   native receipt. Migrate callers directly to the resulting contract.
5. **Qualify the representative mappings after the decision.** #297 owns the
   two-ended callback slice after its mapping, destination and work-ownership
   prerequisites. Test actual-port setup, IDs crossing replacement, missing ID,
   separate authorization and a peer 403 concurrent with successful local release.
   #317 owns qualified SDK support in both MQTT roles, including root and leaf
   Forms, fresh/late samples, local QoS 0 evidence, independent lease release and
   loss under saturation. Each can progress once its own enablers land. #299
   supplies the caller-owned variant. Run the same refusal, replacement and
   retirement cases with fixed storage and supplied time, and compile the
   execution-only path for a representative no-std target. #296 retains
   independent reply and failure isolation across shared services.

Review should be able to falsify the choice with a mapping that needs a
second Engine queue for correctness, a legal native lifecycle that cannot
express bounded local release and original effect evidence with these owners,
or a supported constrained profile that cannot provide the actual handoff
storage. Evidence of a need for additional concurrency or a different outcome
would justify the corresponding small capability change.
