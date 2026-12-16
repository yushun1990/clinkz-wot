# WP-300 — Binding Compiler and Binding Execution

Supply the third-party boundary for native construction, actual execution
compatibility, ingress, delivery and physical retirement. The shared Core
contract supports partial implementations of Binding roles. Ordinary Thing
admission brings the selected roles together. [Binding SPI](../spec/binding-spi.md)

Qualify the SPI through the public boundary with an independently authored
Binding. A fixture can supply just the role, operation and failure path under
study. Use a representative native peer when the result depends on wire
correlation, readiness or physical release. A missing semantic direction or
ownership handoff is an Engine defect. Broader protocol support and qualification
of a shipped Binding belong to [WP-600](WP-600-protocol-bindings.md).

## Qualify the Binding at its boundary

Use independently linked implementations to test conformance. Remove
repeated immutable shape, media and support probes and duplicate receipt
checks where a typed construction or trusted SPI handoff establishes the
fact. Keep safe matching for heterogeneous author and worker inputs. Feed
malformed replies, invalid branch selectors, stale tokens and delayed
callbacks. Exercise an independently changing representation and a loan
whose backing would change on a subsequent access. Preserve the exact
validated bytes and classified disposition or refuse the unsafe handoff.
Check the same cases on [borrowed execution](../../servient/finite/src/borrowed_consumer.rs).
[Trusted SPI](../spec/binding-spi.md#composing-a-third-party-binding)

With independent providers require no pair predicates. Share a Read cell
with a Cancel frame **across registrations**. Remove the Read registration
while holding the loan. Without an overlap promise, allow pre-send refusal
and verify successful control on the original job after release. Refuse an
unsupported overlap promise. With a shared pool across scopes exercise
aggregate starts and prove progress for promised controls. Where the
composition spans pools, try a cycle of three retained resources in which
every pair alone can finish. Prevent the cycle without blocking on an
obligation held by the waiting work.
[Composed dependencies](../spec/runtime-safety.md#original-effects-and-composed-work)

## Native execution and original work

Qualify the actual receive/decoder pairing. Use the same exclusive cell for
an input loan and overlapping scratch and observe refusal before traffic.
Use disjoint scratch or decode from the loan and deliver both legal values,
holding the loan until disposal. Carry this case into the first complete
Consumer registration through WP-200. [Per-operation UDP evidence](../evidence/independent-finite-preparation.md)

Migrate the Host and caller-driven Binding signatures with their live callers.
Retain cancellation, native evidence and final release on the actual owner.
Keep `FiniteCallState` and its driver for the Host and borrowed finite callers
that already poll. A direct return or SDK completion needs only its actual
result, loan or receipt. Remove compulsory footprint and layout reports,
synthetic pending states and public work-vector arguments with their callers.
Caller-owned storage can check the size and alignment of the state it holds.
Preserve producer compilation and final readiness checks when removing
cross-owner definition and temporary byte projections.
[Compiler migration](WP-200-planning.md#consumer-operation-composition) · [Owner-enforced work](../spec/foundation.md)

- Exercise a directly supplied Binding Compiler with its native execution
  function, and a genuine choice between independent Bindings. Use a real
  worker after dropping Preparation. For split controls prove transfer to the
  agreed receiver, including operand, issuer, peer, lifetime and release. Bind
  a newly learned destination to the current decision on its original job.
  [Compiler and worker separation](https://github.com/yushun1990/clinkz-wot/issues/314) · [Dynamic controls](https://github.com/yushun1990/clinkz-wot/issues/331)
- Exercise a shared native route with zero, one and multiple original
  candidates. Reject exclusive ambiguity before behavior and admit genuine
  multicast recipients independently. Race captured input with replacement.
  Return a refused offer intact and keep each accepted reply until last use.
  [Original ingress matching](https://github.com/yushun1990/clinkz-wot/issues/332) · [Independent settlement](https://github.com/yushun1990/clinkz-wot/issues/296)
- Migrate native receive, transfer, mapped command and local close together.
  A wake can be abandoned. A transferred item or original reply can outlive
  the turn while siblings progress. Convey a bounded, attributable item
  rejection from inside the Binding before occurrence transfer while retaining
  any untransferred exclusive reply at its ingress owner through mapped refusal
  or retirement. Preserve late command evidence, physical release and the
  distinction between an isolated single-occurrence reply failure and lost
  continuing reception, reply correlation or shared-service continuity.
  [Demand-driven Notification](https://github.com/yushun1990/clinkz-wot/issues/320)

## Explicit Action controls

Replace `ActionProgress::can_control` as the common gate in the Host and
borrowed owners. Keep the grant and mapped job outcome on the invocation.
Keep each accepted control's authority check, settlement, native exchange
and release with that control. Restrict single-flight state to a facility
whose qualified schedule serves every promised control. [Current gate](../../core/src/execution/action.rs) · [Host](../../servient/finite/src/consumer_action.rs) · [Borrowed owner](../../servient/finite/src/borrowed_action.rs)

Use the mixed registration with a real peer. On a facility offering overlap,
hold Query pending and obtain an acknowledgement for Cancel on that job.
Exercise three orderings while the Query socket is still held.

- A non-terminal `WAIT` leaves Cancel available.
- When a terminal reply wins first, apply the mapping's terminal rules to
  new controls and to an accepted Cancel paused before its first send. If
  disallowed, observe zero Cancel datagrams, one disposition for the accepted
  request and release of its socket. A permitted terminal control can proceed.
- When Cancel has already escaped, retain its own outcome and effect evidence.

Fail a Query poll, settle once, retire the acquired work and successfully
Query or Cancel the same job without a second Invoke. On a serial facility,
exercise independent Query progress or safe preemption, slot reuse at
release and refusal of an assignment that would strand a promised Cancel.
Compare Host and caller-owned outcomes under the schedules each offers.
[Public and native UDP probes](https://github.com/yushun1990/clinkz-wot/pull/339#discussion_r4786382459) · [Whole-Thing admission](https://github.com/yushun1990/clinkz-wot/issues/293)

Race terminal completion with Cancel in both orders. Also exercise inline
completion before the submission call returns. Secure callback custody before entry.
Exercise would-block followed by retry, a duplicate Cancel, late Pending
after abandonment, and close or registration withdrawal before queued
dispatch. Suppress reversible sends once ineligible. Retire the original
work and preserve any escaped effect, even through token reuse. Enforce
a submission deadline at dispatch when the timer is late.
Use a real deployment restriction for each authority case. Expire the send
credential after a result is buffered and permit local disclosure with no
new send. Separately deny a restricted disclosure at delivery and settle
the accepted control without revealing the result. Query a retained
terminal invocation under original correlation and current disclosure
permission within its retention window. Check each original disposition once and preserve
conflicting evidence where the mapping cannot decide. For split Bindings, use
two issuers with equal tokens and an exclusive token with competing controls.
Refuse a deterministically incompatible control assignment — including Query
and Cancel competing for a one-shot token when no selected schedule preserves
a promised Cancel after a Pending Query — before publishing the Thing (leaving
lookup and listing empty, peers quiet and the key reusable), while still
qualifying a serviceable serial pairing. Keep requests and credentials away
from a foreign peer. Retire erased tokens and tuple search where a qualified
direct pairing covers their last callers. In #331, extend these cases to
reply-derived targets, checking the actual issued continuation and destination
when the reply supplies them under fresh destination authority. [Control evidence](https://github.com/yushun1990/clinkz-wot/pull/339#discussion_r4786382471) · [Transfer qualification](https://github.com/yushun1990/clinkz-wot/pull/339#discussion_r4786382501) · [Response-derived controls](https://github.com/yushun1990/clinkz-wot/issues/331)

## Two-ended callback evidence

An independent reply-capable Binding can exercise both ends of the semantic
handoff. To qualify a webhook mapping itself, use an independent HTTP peer.
The callback needs the actual setup and control targets, an available receiver,
Producer authority for that destination, original occurrence/reply custody and
isolated item or reply retirement while the same callback subscription
continues. Pass an application-defined setup filter and cancellation operand
to the original Producer behavior when their meaning requires it. Exercise
early delivery, a lost or malformed setup ID, a refused
mapped stop and delayed predecessor control on the successor's route. Where
expiry or lasting cutoff is offered, exercise the renewal/removal race. Broker
distribution has a separate qualification path. [Two-ended callback](https://github.com/yushun1990/clinkz-wot/issues/297) · [SDK broker cases](WP-600-protocol-bindings.md#mqtt-withdrawal-and-sdk-qualification)

For a TD and mapping that promise an application-defined interval at setup,
have Producer behavior grant 5 and 60 seconds on otherwise identical
requests. With zero occurrences, use the ordinary Consumer API to read each
checked grant on its original setup and unsubscribe that same subscription.
Cause local presentation to fail after remote creation. Check that the
original owner retains creation evidence and any mapped control through cleanup.
[Promised data roles](../spec/interaction-core.md#data-and-security) · [Mapped setup outcomes](../spec/binding-spi.md#data-and-control-at-an-interaction-boundary)

Use the public Producer API and one independently authored reply-capable
Binding. Emit identical data twice to one subscriber with application
revisions 41 and 42. Hold both replies until both local publication results
have been observed and dropped. Leave the Host application waiting only on
its handler's signal. Release `5` for 42, then `60` for 41. The configured
Host driver must deliver both to the behavior for that subscription. Reverse
the exchanges with the same arriving values and check that the recorded
pairs change. A test watchdog may detect a stall without advancing the
Engine. On a caller-driven deployment, use its documented drive call.
Keep different subscribers' feedback separate. Where group publication is
offered, exercise a responder identified only on return. For feedback about
a particular subscription, give one peer two subscriptions. Verify that an
attributable reply updates only its record and an ambiguous reply updates neither.
[Overlapping replies](https://github.com/yushun1990/clinkz-wot/pull/348#discussion_r4868290958) · [Driver counterexample](https://github.com/yushun1990/clinkz-wot/pull/348#discussion_r4869393750)

Exercise the same public path on a bounded facility with **no automatic
response expiry**. Share two exchange slots, each with bounded backing,
across two exposures. One peer stays silent, the other holds a partial
response. Both publications settle locally. Repeated emissions encounter
pre-effect refusal at either exposure while an independent one-way Event
reaches its peer with response storage unavailable and no handler. Withdraw
only the silent peer's exposure under this pressure. With that peer still
silent, observe actual local release (for a TCP fixture, peer-observed EOF
and reuse of the slot). Complete the partial response on the surviving
scope and check its original handler and final release.

Hold a decoded offer before handler entry, then withdraw permission or
replace the exposure under the same key and application revision. Check
zero stale entries, release of the original callback backing at last use,
and delivery of the successor's own reply. Exercise malformed or wrong-member
data, a permitted empty acknowledgement and a required value missing when
the exchange ends. Only promised dispositions reach the original recipient.
Preserve established publication evidence in each case. Where the API offers
a publication deadline, settle in time and deliver a still-eligible reply
later. Where it promises an entry cutoff, delay a ready value to the cutoff
and check zero handler entries. An affirmative timeout promise also needs
a wake or documented drive under peer silence.
[Binding return direction](../spec/binding-spi.md#producer-event-responses) · [Scoped release under silence](https://github.com/yushun1990/clinkz-wot/pull/348#pullrequestreview-6281045128) · [Deadline contract](../amendments/WP-100-time-domain-v1.md#deadline)

The downstream datagram, explicit Action transfer, shared HTTP listener and
retained occurrence tests establish particular native boundaries. Their old
registration, queue and credit interfaces are migration inputs.
[Independent Consumer fixture](../../tools/architecture-fixtures/open-consumer/tests/action.rs) · [Listener evidence](../evidence/producer-shared-http-listener.md) · [Notification evidence](../evidence/consumer-notification-composition.md) · [Earlier package record](https://github.com/yushun1990/clinkz-wot/blob/5435168bb8dc02b6382ff865a0474a9cf1356156/docs/work-packages/WP-300-bindings.md)
