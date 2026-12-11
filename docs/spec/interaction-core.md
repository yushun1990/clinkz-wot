# Interaction Core

The semantic entry for a call is the Thing root and operation, or the
affordance kind, name and operation. Core defines the meaning and outcomes
of that interaction across Bindings. A named Property can have Read and
Observe entries implemented by different facilities.

The common Core is the meaning of the entry, its data and security roles,
the association to original work, and its observable effects, continuing
rights and settlement. A deployment may encode these rules in typed calls,
a value validator, a native completion handler or reusable transition code.
Identity layout, a registry, a schema tree, a payload carrier and a polling
kernel are implementation choices. A rule has the same force when the native
facility completes synchronously or supplies its own receipt.

## Original work

`EXEC-ID-001`: Bind every accepted call, invocation, subscription, occurrence,
reply and delayed completion to its original logical registration, access
context and work owner. Distinguish concurrent uses of the same operation.
A borrow or an issuer-scoped identity that survives slot reuse can establish
this. Polling, diagnostics, TD IDs, native tokens and matching numeric slots
confer no permission. A late result, wake or reply cannot reach a replacement.
Format diagnostics, including errors and settlements, within bounded work and
output space independent of payload and credential size. Omit payload contents,
private payload metadata and credential material.
[Scoped Thing addressing](runtime-safety.md#scoped-thing-addressing)

`EXEC-HANDLER-001`: Servient admits a request and captures the selected
behavior and instance context before dispatch. The environment may implement
that behavior with a synchronous function, a future or resumable caller-owned
work. A finite wire exchange can await an independently admitted Consumer call.
Retain the original inbound reply across that wait and release the driving
turn so other work can progress. The application owns domain state, completion,
aggregation and delegation. Recheck deadline and authority after callbacks.
Cooperative code must return or yield for any promised progress bound.

## Data and security

`EXEC-DATA-001`: Every promised data role needs an application-usable input
or result and a qualified representation path in the required direction.
Distinguish absent data, a present null value and a zero-length byte body.
Preserve exact values, schema constraints, applicable member sets, media
parameters, content coding and the selected response branch. An ordinary
checked behavior receives a complete directionally valid structured input.

A Consumer accepts permissible additional returned object members or tuple
items. When generating data, including an Event response, it must generate
only the described members and items. A proxy that received an extra
diagnostic field cannot forward those bytes as a checked Write under the
same schema. A closed constructor or fused decoder can establish the needed
constraints on the exact immutable value sent or handed off. Otherwise
perform the missing checks. Syntax, media type, a check in the opposite
direction or a subsequently reused SDK buffer is insufficient.
[TD data processing](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#behavior-data)

An operation may accept JSON settings and return a JPEG body. Byte ownership
and media information can satisfy that result without a pixel decoder.
An explicitly incremental interface specifies ownership of chunks, bounds
on outstanding loans, completion at EOF, error, abandonment and release.
Disclose partial work or an escaped prefix on late failure. One-pass input
cannot establish a whole-value constraint until the relevant data has been
checked. Stage within documented limits, use a replayable checked source or
refuse the ordinary guarantee. A documented size limit can fail an individual
call. Streaming, a universal value tree, and transactional application effects
are separate capabilities. [Owner-enforced limits](foundation.md)

### TD-described finite response alternatives

Binding Execution classifies the native response against the selected Form's
primary and additional branches. Preserve declared success, declared failure,
body presence and the applicable data contract. A permitted success within
limits cannot be reported as a decoding error because its implementation is
missing. A malformed reply, an unrecognized outcome, and failure to disclose
a valid result retain distinct evidence. A convention with enforceable
negotiation can limit the set of responses that its selected path must handle.

`EXEC-SECURITY-001`: Establish support for the effective security requirements
during Preparation. At each protected use, enforce the current instance,
principal, operation and purpose, affected members, transport trust, actual
destination, next hop and credential audience as applicable. Keep credentials
and private-key operations at their authorized owner. A challenge, redirect
or linked callback cannot silently widen the scope. Check authority separately
on ingress, on newly requested effects and on disclosure, including cached
data, queued data, retained results and TDs. The Binding supplies native peer
evidence. Servient decides whether the actual requested operation may proceed.

On Producer ingress, verify every component of the selected security branch.
Invalid, incomplete or conflicting evidence for that branch requires refusal
of the request before handler dispatch, even when another branch would allow
anonymous access. A request made anonymously can proceed only under an
applicable anonymous branch and current application authorization.

### URI-variable execution

Validate call values against the effective scope and declared variable schemas.
Distinguish an instance operand, a caller-supplied variable and an operand
issued by a particular invocation, even if their names coincide. A changed
target or audience must pass a decision for the exact native effect that will
use it. [Dynamic native destinations](binding-spi.md#dynamic-native-destinations)

## Actions

`EXEC-ACTION-001`: An invocation may complete with its initiating exchange,
yield acceptance alone, or continue with controls defined by its selected
realization. Preserve the receipt, state and possible outcomes of that
particular invocation. Support each unconditional or reply-conditioned
control on the branches where it applies. Query and Cancel can use explicit
Forms, a mapped operand from the original reply, or a specifically qualified
cross-Binding transfer. An arbitrary returned URL supplies no control rights.
A missing or denied status target after Invoke leaves the possible remote
effect with the original invocation.

The original registration, continuing grant, and whatever invocation receipt,
continuation and authoritative job outcome the Invoke mapping supplies stay
together on that invocation. An acknowledgement-only Invoke can finish with
the receipt its mapping supplies. Admit each Query or Cancel independently for
that job. Before any reversible native effect — whether on a newly requested
control or on an already accepted control before its first send or next
reversible exchange, including queued submissions and after reentrant
callbacks — check current original-job authority and correlation, current
job-state eligibility under the selected mapping's rules, and current authority
for the control's operation, actual destination and credential audience.
Separately check current disclosure authority for the original work and
recipient (applying any audience or policy restriction relevant to that
disclosure) before disclosing a retained result, cached value or control
receipt; with disclosure authority intact, an authorized caller can read
buffered evidence with zero further native sends even if send permission or
send credentials have been withdrawn or expired. If disclosure permission is
withdrawn, withhold disclosure while the accepted control still settles and
retires. Each accepted control settles once and keeps its own evidence,
applicable deadline and disposition, whether it uses zero native exchanges
(such as a qualified cache hit or local retained lookup), one, or several
(such as an authorized redirect). Retain whatever native work that control
actually acquired through physical release or acknowledged transfer. Once a
control's obligations end, a serial worker can reuse its borrowed slot. Refusal
before effect leaves a still-authorized job usable. A control-only timeout,
failure or preemption settles that control and retires its acquired native work
while the job remains established and usable for subsequent controls. Unused or
retired controls cannot invalidate a sibling. Dropping a waiter withdraws local
interest. Local close or loss of job authority or correlation fences new
controls and any already accepted dependent control before its next reversible
native effect, settling that accepted control once and retiring its acquired
native work without sending it. Work already sent keeps its original evidence
and cleanup owner through physical release or acknowledged transfer, including
when a replacement reuses the wire token; any disclosure of retained evidence
follows current disclosure authority.

The selected Binding realization and actual facilities determine whether
controls can overlap, must serialize, or can preempt a pending control.
Temporary contention can refuse a new control. A realization promising both
Query and Cancel must qualify a schedule that preserves each promised choice,
including dispatching Cancel if an admitted Query can finish only through that
Cancel or if both controls would otherwise compete for one exclusive
continuation. The facility may release the Query independently while retaining
the job. Refuse a deterministically unserviceable or incompatible promise
before admitting the Thing; check reply-supplied continuations and destinations
when the reply supplies them. A cancellation latency bound requires a
deployment-specific guarantee.

Settle each promised disposition once. Keep a Cancel request, acknowledgement,
confirmed remote cancellation and a winning local timeout distinguishable.
Apply authoritative job evidence when it becomes known to the mapping,
independently of physical release of any control's acquired native work.
Cleanup order cannot decide the job. Apply the mapping's ordering or
authoritative evidence to competing job outcomes and preserve uncertainty where
it cannot resolve them. Once a qualified terminal outcome is known, late
Pending cannot reopen the job. Both newly requested controls and already
accepted controls whose next native effect is still reversible (such as a
queued Cancel holding an acquired socket before its first send) follow the
selected mapping's terminal rules at the last reversible handoff, even while
an earlier control still owns native work awaiting physical retirement: when
the mapping disallows that control after completion, send no further request,
refuse a new control or settle an already accepted control once and retire any
acquired native work; when the mapping permits a terminal control or status
lookup, it may still service it without reopening the job. A control whose native effect already escaped keeps
its own disposition. Conversely, non-terminal evidence leaves a
still-authorized job open to offered controls even while a Query's cleanup
remains held. Keep late evidence on its original control and drive any acquired
native work through physical release or acknowledged transfer, including after
job closure, revocation or saturation. A duplicate Cancel can be refused or
share an acknowledgement where the mapping establishes it covers both requests.

On the Producer, claim continuing work and the initiating reply before entering
behavior. When promising a public job identifier, later control or root status
lookup, secure correlation for that same invocation before the effect can
escape. If the first reply fails, retain its promised lookup and cleanup. While
a terminal invocation remains within its live retention window, an authorized
mapped status Query or promised root status lookup can observe its retained
outcome under original correlation and current disclosure permission without
reopening the job. The behavior determines whether it can enact cancellation
and which outcome actually occurred.

## Notification conversations

`EXEC-NOTIFY-001`: Each admitted observation or subscription has its own
authority, demand, stop and settlement. A Property reports readable state.
An Event preserves distinct setup, occurrence, `dataResponse` and cancellation
roles. Equal Event payloads can be distinct occurrences. Any required
reciprocal reply belongs exclusively to the original occurrence and recipient.
A transport acknowledgement establishes only its mapped meaning.

Establish a subscription on positive mapped evidence. A decodable initial
value need not establish observation. A promised fallback, such as polling,
needs its own qualified facilities and stop path. For a webhook, ready the
callback receiver and its refusal or reply path before the registration
request escapes. An arrival preceding the setup reply belongs to the original
provisional subscription under its qualified retention or refusal policy.
Confirmation can use a returned identifier. Losing the reply can leave the
remote registration uncertain.

### Occurrence handoff

Service application demand over Binding-owned reception. Before transfer,
withdrawing a receive, including a timeout after a wake, withdraws demand.
An unclaimed item stays with its ingress owner under the mapping's policy.
For a Host receive that hands off in the poll returning `Ready(Ok(Some(item)))`,
a wake followed by a dropped future leaves the next demand eligible for the
same retained item, or its attributable rejection or gap under the native
policy. If ingress already acquired an exclusive reply, its original owner
must answer, refuse or retire it once even if the receiver disappears.
After transfer, exactly one owner holds the occurrence and any original
exclusive reply through disclosure, response, decline or disposal. This also
applies to late, invalid and abandoned handoffs. A deferred loan covers its
own item and backing. The exclusive execution turn ends before application
code can hold that loan across a wait. An independent subscription can
continue. Application copies and optional prefetch need their own backing.
Local demand alone gives no wire backpressure guarantee.

Check the original recipient or qualified shared-source eligibility, Thing,
kind, member, media and schema for the actual data role and direction.
Check authority to maintain the interest independently of permission to
deliver or answer a particular occurrence. Recheck currentness after linked
callbacks, including delayed disclosure, response and refusal. When the
Binding can safely attribute an occurrence and continue native reception,
and the continuing grant and required dependencies hold, withhold invalid
data and report a bounded rejection for that occurrence whether rejection
happens during native decoding before transfer or during semantic, schema or
policy checks after transfer. An item-specific refusal is final for that item.
The same subscription can receive the next valid item. Report native loss or a
remote effect only on separate evidence.

Honor the mapped refusal or reply on the original transaction. An untransferred
exclusive reply stays with its ingress owner through mapped refusal or bounded
retirement. After transfer, the payload, exclusive reply and any submitted
response stay with their owner through bounded retirement, including a failed
or uncertain required reply. Before transfer a short work allowance can leave
demand retryable. A failed or uncertain single-occurrence reply or retirement
retains its cleanup owner and reports its transaction disposition; while
continuing authority, required dependencies and continuing native reception
and reply capability hold, it does not close the subscription and the same
subscription can receive subsequent valid items. Fence the subscriptions whose
future safe delivery, attribution, required framing or decoder state, or
continuing exclusive reply correlation depends on lost state. An observed loss
of continuing authority or a required dependency fences the original
subscription even during item refusal and through later restoration.
Independent subscriptions continue.

Validate a response against the original member and captured service. Refusal
before acceptance returns the caller's original input and leaves the unused
opportunity with its owner under current authority. Accepted responses keep
their input through actual use. Declining an unused optional response retires
the right without sending application data. Required and already submitted
responses retain their obligations. Preserve any sent or uncertain effect
through failure and retirement.

Report a known attributable gap **before the next affected handoff** in the
mapping's delivery order. Count each loss once and only as far as the dropping
owner can attribute it. Distinguish a known count from uncertain continuity. Applications can continue after the signal or select automatic
stop-on-gap separately for each logical subscription. Fence or resynchronize
when missing information prevents authorized delivery or exclusive reply
correlation. Property coalescing requires a declared policy. Events retain
their occurrence semantics. Ordering, initial values, replay and loss bounds
require qualification at the owner that can establish them.

### Stop and remote evidence

Local stop immediately fences disclosure, including after permission
withdrawal. Mapped cancellation is a separate effect. A pre-dispatch policy
or capacity refusal returns the original input and leaves the otherwise
authorized subscription and its original control usable. While an accepted
command awaits its result, the caller can keep receiving if native reception
remains live, or stop locally and leave the command with its original owner.
An explicitly combined request fences locally and reports each outcome. Where
later remote cleanup is promised, retain a bounded control for the same
registration, validated operand and selected Form. Each new submission,
including retry, needs fresh authority at its actual destination. Qualify a
retry against that original registration with a time or attempt bound.

Distinguish no submission, accepted work awaiting evidence, peer acceptance
pending enactment, confirmed removal or authoritative absence of the original,
definite peer refusal and unknown effect. Report a proven cutoff for new peer
deliveries separately from previously committed work and proven quiescence.
A definite refusal can coexist with successful local release. An accepted
command whose native effect has already been dispatched can settle after
dispatch authority is withdrawn; a queued submission before its last reversible
handoff remains subject to current dispatch authority. The local settlement
is an immutable snapshot of the original evidence observed at settlement.
A promised later result requires a separately backed original receipt through
disposal. A duplicate or competing submission of the same control returns its
own admission error to its caller and leaves earlier evidence intact.
Disclosure of either result requires its applicable permission.

### Producer sources and subscriptions

Application behavior can report a Property change independently of a Write.
It names the exposed Thing and member. Servient supplies the checked state
to the applicable committed observation facilities under their distribution
contracts. The application need not select a Binding.

An Event source names a particular exposure and member. A new call on a
removed or displaced view fails as stale before any native submission. A
caller can obtain the replacement and emit there. While the original view
is current, emitting identical data again starts a new occurrence on it.

Property changes and Events must preserve the source distinctions promised
by the effective TD and selected realization. Apply the scoped URI-variable
and authority checks to the interaction. A Binding can associate an authorized
observation or subscription with its source stream at setup. If only the
application knows which source produced a value, its handoff must preserve
that distinction for the realization to cover the Form. Native matching and
distribution belong to the Binding. [URI-variable execution](#uri-variable-execution)

For each emission, submit once to each distinct applicable committed outward
facility for that source. Use the Binding's qualified coverage to count Forms
satisfied by the same native publication once. Two routes on one client can
require separate submissions. A Binding or SDK owns native distribution,
delivery confirmation and retransmission within its original authority. One
broker publish can serve zero or many subscribers.

Under the deployment's normal driver, an eligible facility with independent
send capacity and usable input must progress even while another facility's
submission or retirement is pending. A facility-local refusal also leaves
the others eligible. The deployment chooses the order and the aggregate result
may await outstanding publication outcomes. Check the original exposure and
permission at each last reversible handoff.
If withdrawal prevents submission to a facility, report it as never
submitted. If a facility already accepted a queued submission, preserve its
acceptance, the actual send evidence and its original retirement owner.
Report the actual dispositions, including mixed outcomes, without redispatch.
SDK acceptance, local publication and confirmed peer effect are distinct.
Callback subscriptions authorize the subscriber and actual target and retain
already admitted replies through removal.

Local publication settles on the evidence the mapping promises for the send,
independently of a Consumer supplying application data. A one-way Event
uses only its publication outcome and retirement. On a reply-capable Event,
zero, one or several recipients may reply independently. Each eligible
`dataResponse` goes to the original Producer behavior for that occurrence,
with the recipient context its handoff requires. The application can bind
its own context to an emission to distinguish overlapping replies from one
subscriber.

The TD describes the response value. The mapping determines when a value
is optional or required. An optional exchange can end with zero value
callbacks. Silence supplies no acknowledgement. A permitted empty reply or
protocol confirmation carries only its mapped evidence. If a required value
is missing when the exchange ends, retain the applicable timeout, cancellation
or mapped failure and deliver any disposition promised to its original recipient.
The publication keeps its established effect. Closing response eligibility
fences new handler entry. A value or loan already handed off stays with its
original recipient through disposal.
[EventAffordance](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#eventaffordance) · [Producer handoff](binding-spi.md#producer-event-responses)

An application-facing deadline, where offered, names the commitment it
bounds. A publication deadline governs publication settlement. After a
timely publication, a later reply can remain eligible. If the API promises
a cutoff for response behavior, check it at actual handler entry, including
after queueing. That check suffices to suppress late entry. Promising an
affirmative timeout notification also requires an owner that can wake or be
driven while the peer stays silent. Apply TIME-001 at the named commitment,
including its original limit across waits and retries, expiry at equality
and clock-failure disposition. A handoff that wins before timeout keeps its
outcome. A native I/O timeout can end an exchange while an application
deadline is still live.
[Deadline contract](../amendments/WP-100-time-domain-v1.md#deadline)

## Described collections

`EXEC-COLLECTION-001`: Preserve the root operation as a described interaction.
All-member and caller-selected Reads and Writes use the applicable readable
or writable member sets and each member's actual directional data contract.
Validate and authorize the requested set. Preserve whole-group, per-member,
partial effect and atomicity evidence when the mapping supplies them. A loop
over leaf operations, an atomic snapshot and an all-or-nothing transaction
have different observable semantics.

Root observation and Event subscription retain root demand and stop. Attribute
each received value or occurrence and reciprocal reply to its actual member.
A root Action status query can report several invocations of one Action with
their own status, visibility and applicable outputs. Listing a job confers
no control authority. [TD Thing-level Forms](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#form-top-level)

## Error and retry contract

`EXEC-OUTCOME-001`: Distinguish invalid input, unsupported or ambiguous
admission, resource exhaustion, current denial, stale identity, failed
communication or validation, cancellation, timeout and retirement failure.
Keep the first terminal cause, native evidence (including late evidence),
known or uncertain effect and the authorized application disposition.
A failure to allocate, decode or present the payload must preserve the
original mapped response branch already established, any known effects,
member or delivery dispositions, and continuing rights. Retain them on
the original work and disclose them under current authority. A branch that
requires missing body data stays unknown. Receipt of a declared success
does not complete a checked value handoff. Raw statuses, headers and private
SDK diagnostics can stay native unless the mapping promises them. For an
Event locally published on one facility and refused before effect on another,
preserve both facts on their original work even if constructing the final
report fails. The caller can observe that evidence within its authority and
the original owners retire accepted work. Report failure initiates zero new
submissions. Unconfirmed recipient delivery remains uncertain.
A completed Write, receipt of bytes, and successful application of a value
are different claims. Report only what the mapping or behavior establishes.
No implicit replay after a possible effect. Neither `safe` nor `idempotent`
proves the disposition of an earlier attempt.
