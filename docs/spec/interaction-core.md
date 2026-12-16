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
reply and delayed completion to its original logical registration, applicable
restrictions and work owner. Distinguish concurrent uses of the same operation.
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
aggregation and delegation. Preserve applicable deadlines and pin or recheck
changing restrictions across callbacks.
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
direction or a subsequently reused SDK buffer is insufficient. A loan must
expose the same stable bytes that passed validation through its promised
lifetime. A function able to return different slices on successive calls
cannot establish that property by itself.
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
Resolve a new native branch safely against the prepared alternatives. Use
its established classification through body, decoding or presentation
failure. Bind stable media and schema facts to the checked value. Validate
negotiated or independently varying representations when known.

`EXEC-SECURITY-001`: Establish support for effective Form security during
Preparation, including scopes and every conjunct of the selected alternative.
Enforce those requirements at use. The application owns business decisions
about users, tenancy, delegation and redistribution. Servient enforces
applicable decisions at its handoffs. A fixed grant can suffice without
a principal, live callback or credential lookup.

For each protected effect establish the permitted original instance, caller
where relevant, operation, members, purpose, transport trust, actual
destination, next hop and credential audience. Confine secrets and private-key
operations to their authorized owner. A challenge, redirect, callback or
reply-derived control can introduce a new audience. Establish permission for
the actual effect or decline it. Enforce any restriction that must survive
queueing at the [actual submitter](binding-spi.md#native-execution).

On external Producer ingress the Binding supplies native peer evidence.
Verify the selected security branch in full. Refuse invalid, incomplete
or conflicting evidence before dispatch even when another branch permits
anonymous access. Require the application's authorization for the actual
caller, original exposure, operation and affected members before entering
behavior. Even a valid
`nosec` branch confers no business permission. Reuse verification only
while it covers the same evidence, verifier, time and relevant dependencies.

Apply disclosure restrictions to the actual recipient at each Engine
handoff, including a Producer reply, queued or cached value, late receipt,
status or TD. Behavior entry and delivery are distinct decisions. Pin or
recheck mutable dependencies through each. Loss of permission to send
does not itself forbid disclosure. Withhold an ineligible disclosure while
settling and retiring accepted work. An authorized application copy remains
under application control. Later retrieval from the Engine is a new handoff.
[Gateway examples](../architecture/10-primary-data-flows.md#a-locally-exposed-intermediary)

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

Keep the original registration, applicable restrictions, invocation receipt,
continuation and authoritative job evidence associated with that job. An
immediate final result needs no continuing job. An acknowledgement-only
Invoke can finish with the receipt its mapping supplies. Each accepted Query
or Cancel settles once with its own deadline, evidence and disposition,
whether it uses zero, one or several exchanges. Before each reversible
native effect check the original job's correlation, authority and state
under the selected mapping, including after callbacks and queueing. Apply
the [security rules](#data-and-security) independently to sends and handoffs.

A local retained Query decides registration validity, job state, deadline
and disclosure together. A ready snapshot uses no live exchange capacity
or send credential. A live Query's Pending answer can likewise detach.
Neither a retained answer nor an independent control failure prevents
further eligible controls. Keep any acquired native work until physical
release or acknowledged transfer. A serial worker can then reuse its slot.
A control-only timeout, failure, preemption or abandoned wait leaves a
still-valid job and its other controls usable.

Local close or loss of required job authority or correlation fences new
and already accepted dependent controls before their next reversible
effect. Settle each accepted control once. Preserve evidence of anything
already sent, even if a replacement reuses a wire token. A job and any
promised late evidence can outlive an exchange. An Invoke that times out
may receive its only usable receipt during retirement. Preserve original
correlation, the receipt and remaining control rights with a bounded owner.
For promised recovery, define the eligible recipient, retrieval path,
retention window and release on expiry or abandonment. Preserve that access
under applicable restrictions independently of any [detached failure](foundation.md#detached-outcomes).
Recovery never replays Invoke.

The selected Binding realization and actual facilities determine whether
controls can overlap, must serialize, or can preempt a pending control.
Temporary contention can refuse a new control. A realization promising both
Query and Cancel must qualify a schedule that preserves each promised choice,
including dispatching Cancel if an admitted Query can finish only through that
Cancel or if both controls would otherwise compete for one exclusive
continuation. The facility may release the Query independently while retaining
the job. Refuse a deterministically unserviceable or incompatible promise
before admitting the Thing. Check reply-supplied continuations and
destinations when the reply supplies them. A cancellation latency bound requires a
deployment-specific guarantee.

Keep a Cancel request, acknowledgement, confirmed remote cancellation
and a winning local timeout distinguishable. Apply authoritative job
evidence when known, independently of control cleanup. Use the mapping's
ordering or authoritative evidence to resolve competing outcomes. Preserve
uncertainty when it cannot decide. Late Pending cannot reopen a terminal
job. A duplicate Cancel can be refused or share an acknowledgement where
the mapping establishes it covers both requests.

Order authoritative evidence against each last reversible handoff. When
a terminal outcome wins and the mapping disallows Cancel, refuse a new
Cancel or settle a queued one without sending and retire its acquired work.
A Cancel that already escaped keeps its own disposition. A mapping can
still permit a terminal control or a retained status lookup without
reopening the job. Non-terminal evidence leaves eligible controls available
even while a Query's cleanup remains held. Preserve late evidence and
retire acquired work through closure, withdrawal and saturation.

### Producer job access and retirement

Claim continuing work and the initiating reply before entering behavior.
Secure correlation for the promised identifier, later controls and root
status before the effect can escape. Losing the first reply preserves
promised lookup and cleanup. During the live retention window, an authorized
mapped Query or promised root lookup can observe retained terminal evidence
under original correlation and current disclosure permission.

Give the application enough original invocation and caller context to
decide Query, Cancel and visibility of **each** `QueryAllActions` entry.
Enforce the decision before access and applicable disclosure. Neither a
matching principal string, an anonymous request nor possession of a job ID
establishes permission. Different callers can have legitimate delegated
access. Deny access or withhold the entry if the required decision cannot
be established. Listing grants no control right.

Closing local work, abandonment, loss of exposure, removal or shutdown
requires local disposal, never an implicit business Cancel. The application
decides whether it can enact an authorized Cancel on this invocation.
A policy to cancel on retirement needs a separately authorized effect.
If dispatch becomes ineligible, suppress the reversible effect and preserve
the accepted request's disposition. Retain evidence of refusal, failure
or possible effect separately from cleanup. A local callback proves no
upstream submission or termination. Any business work continuing beyond
retirement needs its own owner. [Local stops and drain](runtime-safety.md#cancellation-and-late-results)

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
deliver or answer a particular occurrence. Pin or recheck relevant mutable
dependencies across linked callbacks, delayed disclosure, response and
refusal. When the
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
mapping's delivery order. A cumulative native count alone cannot locate a
gap on the wire. Count each loss once and only as far as the dropping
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
may await outstanding publication outcomes. For exclusive input, establish
a viable schedule or supply independent backing before commitment. Refuse
a promise the input cannot support. Check the original exposure and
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
their own status, visibility and applicable outputs. Apply
[per-job access](#producer-job-access-and-retirement) as well as root
authorization. [TD Thing-level Forms](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#form-top-level)

## Error and retry contract

`EXEC-OUTCOME-001`: Distinguish invalid input, unsupported or ambiguous
admission, resource exhaustion, current denial, stale identity, failed
communication or validation, cancellation, timeout and retirement failure.
Keep the first terminal cause, native evidence (including late evidence),
known or uncertain effect and the authorized application disposition.
Settlement fixes the snapshot of what was known then. Later observations
can update the original job or receipt without rewriting that snapshot.
A [detached outcome](foundation.md#detached-outcomes) carries no live right.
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
