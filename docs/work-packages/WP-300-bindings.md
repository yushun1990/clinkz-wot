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

The [mixed Host assignment](WP-400-servient.md#one-host-registration-for-a-read-and-a-continuing-action)
uses independent control custody. The compiler (or trusted static author)
and actual worker must both qualify `ExplicitControls`. This Host convention
uses fixed explicit targets, overlap and a single irreversible submission per
exchange. An acknowledged Cancel bars another Cancel and leaves Query
available. Terminal evidence fences further sends. Only a locally open job
with a known terminal result can serve a cached Query under current disclosure
authority. Pending cannot reopen the job. Distinct authoritative terminal
outcomes have equal standing and invalidate the cache. Decline other mappings
before publication. These restrictions describe this deployment, beyond
the operation names supplied by the TD.

The [UDP fixture](../../tools/architecture-fixtures/open-consumer/src/async_action.rs)
requires a connected peer, the echoed exchange and job, and an operation-specific
response. Within a process the non-wrapping Read and Action echoes have
opposite parity. The fixture has one live and at most one deferred observation
per exchange. Identical mapped replies are duplicates. A different valid reply
is additional evidence with no sequence precedence. Query's `DONE ` prefix
establishes completion before decimal conversion and output validation.
Malformed or unrepresentable output supplies no integer.

Migrate the remaining manual and borrowed
users of `ActionProgress::can_control` with their supported schedules.
Keep the grant and mapped job outcome on the invocation.
Keep each accepted control's authority check, settlement, native exchange
and release with that control. Restrict single-flight state to a facility
whose qualified schedule serves every promised control. [Current gate](../../core/src/execution/action.rs) · [Host](../../servient/finite/src/consumer_action.rs) · [Borrowed owner](../../servient/finite/src/borrowed_action.rs)

With WP-200's first Read plus Action registration, hold an explicit Query
at an independent peer. On a realization qualified for overlap, obtain a
Cancel acknowledgement for that job while Query is outstanding. Under held
Query cleanup, exercise three outcomes: a non-terminal reply (`WAIT`) permits
the offered Cancel; a qualified terminal reply makes newly requested controls
follow the mapping's terminal rules even while Query still owns its socket;
and an already accepted Cancel whose first send is still reversible (for
example, holding its socket before first send) also follows the selected
mapping's current job-state rules at the last reversible handoff — for a
mapping disallowing Cancel after completion, verify zero Cancel datagrams, one
disposition for the accepted Cancel and release of its acquired socket (while
a mapping permitting a terminal control can still service it, and any Cancel
that already escaped keeps its own disposition). Also exercise a failed Query
poll while the registration stays current: settle that failed Query once and
retire its native work, then successfully Query or Cancel the same original
job through the same handle with no second Invoke. On a serial facility,
exercise independent Query progress or safe preemption, slot reuse once a
control's obligations end, and refusal of an assignment that would strand a
promised Cancel. Settle each accepted control once and retain whatever native
work it actually acquired through physical release or acknowledged transfer.
Compare Host and caller-owned outcomes under the schedules each offers. [Public and native UDP probes](https://github.com/yushun1990/clinkz-wot/pull/339#discussion_r4786382459) · [Whole-Thing admission](https://github.com/yushun1990/clinkz-wot/issues/293)

Race terminal completion with Cancel in both orders. Exercise a duplicate
Cancel, late Pending after local abandonment, revocation during dispatch and
revocation or local close after a dependent Cancel has been accepted (for
example, queued or holding its socket) but before its first send — verifying
zero send to the peer and clean retirement while work already sent keeps its
original evidence and cleanup owner even when a replacement reuses the token.
Distinguish native-effect send authority from local disclosure permission:
withdraw send permission or expire send credentials after a Cancel
acknowledgement or result is buffered while disclosure permission holds, and
verify the authorized caller reads the retained receipt with zero further
sends; separately withdraw disclosure permission and verify disclosure is
withheld while the accepted control still settles and retires. Preserve
authorized mapped status Query observation on a retained terminal invocation
within its live retention window under original correlation and current
disclosure permission. Check each original disposition once and preserve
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
