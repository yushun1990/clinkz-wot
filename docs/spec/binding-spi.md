# Binding Compiler and Binding Execution

## Composing a third-party Binding

`SPI-COMPOSE-001`: Deployment can link an independent Binding for just the
roles and operations it supplies. The Compiler receives the effective semantic
scope and target configuration, interprets its protocol, payload or platform
convention and establishes what its native output realizes. It may lower a
single effect, a whole continuing interaction, or several related scopes.
Success for an exact request can convey coverage by construction. When a
condition remains open, make its effect on coverage and instantiation known
to Preparation. The Binding can keep its native compatibility check private.

Trust linked implementations to meet their SPI, including native
interpretation, correlation, custody, reported evidence and release.
Eliminate runtime supervision, mirrored state and repeated qualification
whose sole purpose is to police the same established SPI fact. Test conformance
at the boundary. Keep Rust interfaces safe for independent inputs and
fallible when those inputs can disagree. Untrusted descriptions, wire data,
new branch selectors, erased worker matches and live restrictions still
need checks by the participant that can establish them.

Qualification covers the exact dependencies used. Reuse it while those
facts hold. A revision is useful only for the facts its owner guarantees
it covers. A security service's unchanged support for `nosec` says nothing
about a codec's support for Event response media and schema. Cover each
required service and role, including continuity across waits and callbacks.
Check live availability separately. On relevant change, requalify before
new use or fence affected work. Restoration cannot revive a conversation
that lost required continuity. Retire its original replies.

Introduce a callable extension interface where independently supplied code or
an actual substitution needs it. Specify the inputs, coverage or refusal,
remaining conditions, ownership and failure handoff for that integration. A
Host provider may return a completed entry directly. A resumable compiler
owns real partial lowering and an abandonment path. A static pairing may
establish the same coverage without invoking a compiler. A cursor belongs
to a real unfinished job. Type erasure can serve a registry that actually
stores heterogeneous providers or results.

For an ordinary Property Read, the compiler receives the effective schema
and media of each branch, including named schema overrides. Its entry
retains whatever executable checks the Binding needs to yield a valid value.
The Servient retains the original branch, success and presentation facts for
settlement. A Binding may use a shared evaluator for its data checks.

Binding Execution implements semantic entries with its own instructions and
compatible actual facilities. A direct typed function and operands suffice
for a fixed deployment. Dynamic startup registration, code generation,
serialized artifacts, adapter lookup, codec libraries and shared rule
interpreters are optional. A mapping names the communication relationship.
A separate Mapping component, identifier, constructor registry, offer list or
common instruction format is unnecessary. The number of compilers, wire
conventions, native formats, clients and logical Things can differ.

Execution qualifies the actual facilities and their shared handoffs under the
assignment rules in Preparation. It can use an SDK queue, buffer or receipt
directly when its ownership and bounds match. The allocator and footprint can
stay private. [Assignment qualification](planning.md#independent-preparation-and-execution)

For a Producer Event, the Binding establishes which advertised Forms one
native submission satisfies for this member. It can compile two alias Forms
to one publication entry when the destination, representation, security and
reply obligations of both are met. Preserve coverage of each Form through
installation and check any conditions that depend on the actual facility.
Sharing a client alone establishes no such equivalence. A Binding that
publishes to one topic per send needs two sends for two distinct topics.
Servient can call the committed entries directly. No global route identifier
or comparison of protocol addresses in Core is needed.

## Native execution

`SPI-NATIVE-001`: Bindings own wire addressing and vocabulary, native
envelopes, status and response discrimination, matching, correlation, flow
control, distribution, delivery confirmation, protocol retransmission, I/O and
SDK progress. Keep retransmission within the original authorized submission.
Bindings may use existing stacks and codecs. One semantic call may require zero exchanges (a qualified cache
hit), one exchange or several. The application-facing result must satisfy its
selected role, representation, disclosure and lifetime contract. A Binding
cannot grant authority, select application behavior or dispatch to an arbitrary
other Binding.

A receipt can be the sole record of an accepted operation. Establish
callback custody before entering a facility that can complete inline.
Order a competing stop, terminal job evidence and any applicable dispatch
cutoff with submission at the owner that can still prevent it. Queue entry
counts as submission only if it irrevocably transfers that right. Otherwise
enforce the restrictions at actual dispatch and before remaining reversible
writes. Would-block consumes no unsent right. Recheck relevant conditions
on retry and preserve every earlier possible effect. A pre-queue check
or dropping a waiter cannot enforce a restriction through an independent
queue. Decline that path if the required restriction cannot be enforced.
[Original effects](runtime-safety.md#original-effects-and-composed-work)

Before reusing a native endpoint, session or correlation value, the Binding
and its facility must preserve established assignments and prevent a successor
from receiving its predecessor's data, replies or loss evidence as its own.
This includes finite replies delayed past local cleanup and a
successor's first send. Use a discriminator the peer or transport actually
preserves, isolate the successor, or establish quiescence under the protocol's
delivery rules. Decline reuse if a predecessor's reply could satisfy the new
call. A local release, new Engine identity or service gap alone cannot
distinguish those replies.

The Binding may distribute a genuinely unassigned item on a qualified shared
source to eligible recipients at the mapping's declared handoff. A fresh MQTT
publication can match overlapping interests on one session without identifying
an originating subscription exchange. [Notification handoff](#notification-reception-and-control) · [MQTT 3.1.1 §3.3.5](https://docs.oasis-open.org/mqtt/mqtt/v3.1.1/os/mqtt-v3.1.1-os.html#_Toc398718042)

A direct entry can return a checked value and release its call immediately.
A pending SDK exchange retains its actual receipt through settlement and
physical release. A polled driver keeps the state its native exchange needs.
Do not manufacture a pending result, second queue or wake solely to conform
to another deployment's calling convention. If a loan or send survives the
call, retain that obligation even when the application result is ready.
Release native lanes, backing and callbacks at their respective last uses.
A [detached outcome](foundation.md#detached-outcomes) owns no native work.

A single Binding can keep its continuation representation private. For a
split interaction, an agreed convention must tie the transferred operand to
the original job, issuer, namespace, peer/principal and permitted successor.
Qualify the sending and receiving implementations, the actual facilities,
transfer lifetime and release owner. Qualify their joint use across offered
overlap and sequential control schedules before admitting the Thing. Check
reply-supplied continuations and destinations when the reply supplies them.
Two controls that can each consume a one-shot or exclusive continuation
separately are still incompatible on the same job if no selected schedule
preserves the caller's remaining legal choices (such as a promised Cancel
after a Pending Query). A serviceable serial pairing still qualifies. The
original Servient dispatches to the selected receiver under applicable authority.
Transfer the original evidence and remaining choices along with the
operand and custody. Equal operation names, token values, Rust types or
convention identifiers cannot establish this relationship.

### Data and control at an interaction boundary

Each deployed role qualifies the incoming and outgoing handoffs it promises
on its own assignment. Preparation can run in the other peer's absence.
The columns describe WoT roles independently of which peer opens a
connection. Bind call-supplied URI variables to the
selected target. On Producer ingress pass checked captures to behavior when
it needs them. Honor the effective Form's primary and additional response
branches wherever applicable.

| Interaction | Consumer to Thing | Thing to Consumer |
| --- | --- | --- |
| Named and root Property Read / Write | Read target and, for a multiple Read, the requested names. Write supplies checked value(s) for the actual writable member set. | Read yields the checked value or member map. Write yields the mapped disposition, including a described response body and per-member or partial effects where offered. |
| Observe / Unobserve Property | Establish or terminate the exact named or root observation. | Mapped setup and stop evidence. Subsequent state values or root updates retain their actual members, schemas and any attributable loss. |
| Invoke Action | Named operation, variables and any input to the captured behavior. | Final output or no data, acceptance only, or original invocation with its offered controls. A failed initial reply can coexist with a started job. |
| Query / Cancel Action | The selected control on the same job, including an operand learned from Invoke when applicable. Root Query requests the visible status set. | Query returns mapped state and any eligible output. Cancel returns its own disposition. Root status preserves each visible invocation, including concurrent jobs of one Action. |
| Subscribe / Unsubscribe Event | Establish or end the original subscription with the described `subscription` or `cancellation` data, when applicable. | Mapped setup and control outcomes, including any original reference required for later use. |
| Event occurrence, including a root subscription | On a reply-capable exchange, the Consumer can return checked `dataResponse` for the actual member and occurrence. | The Producer supplies the member and `data`, or a data-less occurrence when described. Each offered exclusive reply accompanies its own occurrence. |

A Binding can implement setup filters, callback addresses or cancellation
operands itself. When their meaning depends on Producer behavior, pass the
checked application input to that behavior on the original setup or control
and carry its decision back on the same exchange. An observation that
promises to start a sensor on first interest needs a qualified signal at
the owner that starts sampling. A broker that supplies no such signal can
still distribute independently produced state changes. Native subscriber
records and acknowledgement packets stay at the Binding. Similarly, a finite
Producer can return a mapped application success or failure and its declared
data to the original reply. A native protocol status alone cannot stand for
a promised application result. Preserve absence, present null, empty bytes
and the actual member on both sides of each handoff. A direct call, an owned
value or an existing bounded loan can implement the applicable direction.
[Data and result branches](interaction-core.md#data-and-security) · [TD Event roles](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#eventaffordance)

## Dynamic native destinations

The Binding can expand a prepared template or interpret a negotiated or
response-derived operand without recompilation. The original owner must be
able to authorize the exact new effect before it escapes. A confined facility
can enforce that scope directly. Alternatively resolve the new target, suspend
with its original work, and resume that resolution once on permission. Pin
or recheck mutable facts after callbacks at the last reversible handoff. The
actual method, resources, members, route and credential audience used must
be the ones authorized. Ordinary protocol progress inside that scope stays
native. Neither a universal request object nor a generic permit callback is
part of this SPI.

For example, a selected Action convention may use a status URL returned by
Invoke for Query. A URL alone does not establish optional Cancel. If Query to
that origin is denied, send no request or credential there and preserve the
original invocation. A malformed or conflicting control reference is evidence
on an already attempted Invoke. [Illustrative HTTP Profiles Working Draft](https://www.w3.org/TR/2025/WD-wot-profile-20251104/#http-basic-profile-protocol-binding-queryaction)

## Producer matching and custody

`SPI-INGRESS-001`: Native reception and matching may precede knowing the
recipient. Under its own authority the listener supplies zero, one or several
original candidates, captures, input backing, peer evidence and the actual
reply topology. A fixed route can hand off directly. A fleet wildcard can
resolve committed membership and the matched operation. Matching cannot
provision a Thing. Capture the original eligible registration at native
acceptance or retain a stable view that establishes its identity. Looking up
a reusable route against the latest publication can misdeliver an old request.

Resolve exclusive reply ownership before behavior runs. Reject known exclusive
collisions at exposure. If the native discriminator or a bounded traversal
cannot establish uniqueness, refuse the ambiguous ingress. Authorization
cannot choose a winner. For genuine multicast, independently admit each
original recipient with its own policy, behavior, capacity and actual rights.
Servient checks current publication, captures, member, data and authority
before dispatch. Application callbacks run outside registry locks. Closed or
draining routes use their declared refusal or bounded retention policy.

`SPI-DELIVERY-001`: Before acceptance a refusal returns the intact offer,
deadline, input and original reply without effects or residual obligations at
the refusing participant. Consuming a one-pass input, retaining a right or
allowing an effect to escape requires an accountable owner through disposition,
even if later communication fails. An adapter can consume an input and then
fail before sending any bytes. Report that pre-wire failure on the original
work. A synchronous return, a loan or a native
work handle may achieve this. Each promised terminal disposition has one
owner and can settle at most once. A wake alone transfers no custody. A native
callback can make the owner runnable but cannot choose its application recipient.

## Notification reception and control

Unread occurrences, native buffering, loss policy and reciprocal rights
belong to the Binding or SDK. Transfer only against actual demand with usable
backing. A requested callback with bounded standing demand is one possible
recipient. A wake transfers no item. Cancelling demand after a wake can still
leave the next occurrence with its native owner. Observed faults, gaps,
local stop, control completion and retirement progress without a pending
receive. An in-band end behind unread data may first be known on the next
native read.
Use an item-scoped loan or move and retain backing until the SDK can no longer
access it. Where necessary, secure custody and refusal before a native read
that transfers the item. [Demand and occurrence handoff](interaction-core.md#occurrence-handoff)

Preserve assignment for already addressed data, replies, command results and
loss evidence. Only a genuinely unassigned item on a qualified shared source
can use eligibility at the mapping's declared handoff point. Check the source,
member, filters and security context. Exclude known pre-join backlog for a
live-only subscriber. Where attribution cannot survive reuse, isolate the
receiver, establish quiescence first or decline that sharing capability.
Native sharing requires backing and authority valid for each continuing
participant, including after the first one withdraws. Failure specific to one
recipient must leave independent siblings usable.

The Binding establishes native framing, trustworthy attribution and whether
later items and replies can still be interpreted safely. It can discard
provably unrelated traffic. When native framing, trustworthy attribution and
continuing reception hold, the native handoff must be able to convey a bounded,
attributable item rejection — including when native decoding rejects an intact
item before occurrence transfer — so subsequent demand can receive later valid
items on the same subscription. Any untransferred exclusive reply stays with
its ingress owner through mapped refusal or bounded retirement; a fixed Binding
can report that disposition directly. Distinguish an isolated failure on one
occurrence's reply or retirement from a lost native dependency. An intact frame
can still depend on lost decoder state. Report the scope of any lost framing,
attribution, decoder state or continuing reply correlation so Servient can
fence only the subscriptions whose future safe delivery or replies depend on
the lost state while retaining each original reply. [Occurrence handoff](interaction-core.md#occurrence-handoff)

### Producer Event responses

Native response waits are private to the Binding. It can use its own
correlation keys, timers and resource limits. Before a send that offers
application replies, the Binding secures ownership of the original exchange,
a bounded handoff to the captured Producer behavior for that exposure,
emission and member, and paths for refusal and release. The send must stay
within its authorized audience. A directed send can already identify
its subscription. A publication to an authorized group can proceed while
the actual responder is unknown. A bound callback can offer each value with
opaque application context for the emission or subscription as needed. Any
failure disposition promised by the mapping goes to its original semantic owner.
A one-way publication needs no response handler, storage or wait.
[Interaction outcomes](interaction-core.md#producer-sources-and-subscriptions)

The retaining facility enforces RES-OWNER-001 across emissions and
registrations, including displaced registrations. Bound both count and bytes
where they can grow through native fan-out, partial bodies, queued callbacks
or outstanding loans. At capacity, refuse before the affected send or use
a queue whose owner also bounds admissions and backing. Preserve evidence
of any earlier effects. Release outgoing payload and send capacity at their
last use. A socket can be released while a received value still awaits
handler entry. Servient or the application owns an accepted value or loan
through disposal. The backing owner protects lent bytes until last use.
[Owner limits and custody](foundation.md)

On return, the Binding ties the value to the original exchange and supplies
the peer or subscription evidence that the handoff and its authority require.
When a peer holds two subscriptions, updating one requires trustworthy
attribution to that subscription. Before handler entry, Servient checks that
attribution, the response role, actual member, schema and media. The original
handoff must still be open, the exposure current, entry and disclosure
authorized, and any promised entry cutoff satisfied. Pin or recheck these facts across queueing and
reentry. Enter the captured behavior outside registry locks. A refused,
malformed, revoked or unattributable offer stays with its owner for disposal.
Once accepted, an owned value or bounded loan remains backed through last use,
including handler failure. Late offers and cleanup use the deployment's
qualified driver even after the emitter drops its publication result.
[Deployment progress](runtime-safety.md#concurrency-and-execution-environments)

An authorized local stop or withdrawal must end response eligibility for
its scope. With the documented driver running, the Binding must release the
scope's native work or transfer the complete obligation to a bounded owner
that acknowledges it and can finish locally. This must work at capacity
with a silent peer or a partial body while preserving sibling scopes. Closing
entry can precede the last callback or loan release. Attribute delayed
responses, isolate the successor or defer native key reuse until quiescence.
A Binding can wait without automatic response expiry. Silent peers may
keep it full until explicit local withdrawal.
Automatic recovery during continued service or reserved capacity for a
competing Thing requires a separate deployment guarantee.
[Physical retirement](#physical-retirement) · [Native correlation and reuse](#native-execution)

### Optional remote termination guarantees

Qualify removal, authoritative absence, session cleanup, quiescence, expiry
or bounded idempotent retry only for the original registration and the
guarantee each mechanism supplies. Record a session cleanup trigger and its
scope, including authority over affected users of a shared session. A deadline
on a local control bounds that wait. Peer-enforced subscription expiry is
optional and absent by default for both Bindings and Producers. Local ownership
follows actual last use.

An expiry offer identifies the original registration, actual peer, selected
Form, protocol version, effective configuration, time origin, granted term and
accepted renewals. At the cutoff the peer stops admitting new deliveries.
Previously committed deliveries have separate evidence. A Producer offering
expiry enforces it across restart. An accepted renewal can change the cutoff
under the mapping's rules. Late renewal cannot revive an expired registration.
Only a mapping offering expiry owns its lease state, timers,
polling and any renewal. A one-shot grant needs no renewal. For a bound that
must cover a lost setup response, the peer must enforce the bound at creation
or agree to it beforehand. Rejecting an excessive grant after creation can
fence local activation only.

Confirmed removal is evidence about the original registration at the peer.
A renewable mapping promising a **lasting cutoff** must also establish that
previously accepted renewal cannot recreate the removed registration or
modify a successor. Require an original-registration precondition at effect,
ordering proven at the peer or an equivalent native guarantee. Where proof
ends at removal, report that fact and outstanding renewal evidence separately,
refuse a lasting-cutoff requirement and allow local retirement. A mapping
without expiry remains eligible for interactions whose requirements it meets.

## Physical retirement

`SPI-RETIRE-001`: The physical facility owns its actual resources through last
use by participants, work, callbacks and outstanding loans. Logical withdrawal
releases only the original participation. A shared listener can remain active
after one Thing leaves. Idle retention, reconnect, last-user release and
authorized whole-facility shutdown are distinct policies. Only the authorized
infrastructure owner can initiate shutdown. On terminal infrastructure failure,
fence the affected dependents and preserve local cleanup and remote uncertainty.

A bounded local release or acknowledged transfer of the whole live obligation
establishes when backing can be reused. A timed-out result or dropped handle
alone cannot establish native quiescence. Qualify sharing under the outages
and continued local drive the deployment supports. With one participant
withdrawn, a late callback keeps its original identity and backing. Reuse
callback storage only after last possible access. A facility acknowledging
transfer takes the backing, attribution and any promised receipt through
last use. If the SDK requires a reconnect or tearing down a live sibling
for local retirement, select a different configuration, isolate clients or
decline that sharing arrangement. Remote delivery may remain uncertain.
[Cancellation and retirement](runtime-safety.md#cancellation-and-late-results)
