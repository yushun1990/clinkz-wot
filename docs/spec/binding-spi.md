# Binding capabilities and native runtimes — v6.0

These contracts define responsibility and acceptance boundaries. Exact trait/
enum/erasure layouts are implementation choices within them, not a universal
transport API. Finite Consumer conversations, notifications, Producer exposure
and Discovery have different controls. A Binding can implement several facets
through one private driver without dummy symmetric roles.

The caller-owned finite Read facet is defined in Core's `execution::read`, so a
native provider has no Servient dependency. `ReadBinding` qualifies its actual
program/configuration, selected value meaning and media, then creates one owned
`ReadNativeCall`. Its `ReadOutput` lends the shared Core output view from any
supported backing. These contracts have no Send/Sync, std, Arc, Pin/Box or executor
requirement. This particular native facet admits local cancellation settlement
or a retained racing value; it grants no external cleanup-transfer destination.
Implementations needing other controls must qualify a suitable facet rather than
discard native ownership evidence. Host call/registration machinery remains a
separate supported representation. Actual schemas, permission and result checks
remain mandatory in either representation.

The continuing caller-owned facet is Core's `execution::action::ActionBinding`.
It qualifies actual source-free program/configuration and continuation
compatibility, then creates concrete owned `ActionExchange` values for explicit
Invoke/Query/Cancel. `ActionInput`/`ActionOutput` lend original payload views;
tokens and inline/indirect backing retain their actual owners. Metadata and
support checks, native poll, local close and pure destination resolution are
bounded operations. A pending or failed close retains the original
work, and acknowledged close may return one original late observation. Start
refusal leaves no native effects or partially retained work. Local destruction
is finite and nonblocking. No logical dispatcher or revocation owner enters the
Binding. This native representation has no Send/Sync, std, atomics, Box/Any/Arc
or executor requirement. Host `ConsumerActionMapping` remains separately qualified;
neither native artifact is required to implement the other's storage contract.
Both Servient owners execute Core's common Action semantic transitions.

Typed `ActionOutput::view` is a bounded local adapter without native progress;
safe interior mutability can select different immutable bytes/metadata on later
calls. It supplies an untrusted view, not an immutable-output certificate. The
caller-owned [application loan](runtime-safety.md#caller-owned-continuing-action)
validates and returns a single captured view using the original data service.
The original native owner/backing stays retained. Host's concrete immutable
carrier can support different access mechanics without changing WoT meaning.

`SPI-COMPOSE-001`: Applications MUST be able to Cargo-link and startup-register
complete conforming third-party capability implementations without a built-in
compiler/protocol whitelist or workspace membership. A registration captures
actual identity/configuration, supported combinations, native progress/ingress
limits, visibility/delivery/retirement policies and required services. Runtime-only
registration MUST NOT retain a compiler or TD dependency. Preparation pairs the
actual executor/configuration/format/policy, not just a tag/type. A registration
receives no application-dispatch handle. One Servient's set is frozen after
construction; code loading/hot unloading is not selected.

`SPI-NATIVE-001`: Bindings MUST own protocol mapping/defaults, native matching/
captures, correlation, conversations, I/O, flow control, distribution and physical
infrastructure. Core/Planning/Servient MUST NOT add protocol cases or a universal
RPC/session/matcher. One logical Thing MUST NOT imply one native resource.
Native progress has its own bounded polls and may receive/match traffic without
any candidate Thing's serving authority. Concrete callbacks may enqueue bounded
observations/wake progress but cannot select/call application behavior.

`SPI-INGRESS-001`: Matching MAY yield zero/many original logical candidates plus
native captures and retained input backing. Each candidate MUST pass independent
Engine identity/publication/policy/data/capacity checks before semantic acceptance.
Exclusive request ownership ambiguity refuses; supported multicast can have
multiple recipients. Mapping support declares reply opportunities/cardinality
and enforces response-bearing topology before acceptance. Engine MUST NOT invent
a universal unique-replier, aggregation, arbitration or broadcast layer. For
deferred requests the Binding MUST match only recipient generations eligible
at native acceptance, even when an exclusive request has no known recipient yet.
Assigned input stays with its original generation. Unassigned occurrences on a
[qualified shared notification source](#notification-reception-and-control)
follow the mapping's declared admission rule.
Prepublication/draining input uses a declared bounded reject/buffer/control
policy, never early dispatch.
A capability unable to enforce that local boundary is unsupported.

`SPI-DELIVERY-001`: A Binding can move the exclusive reply right, lend an
exclusive native slot, or copy the input into admitted storage under the
mapping's delivery rules. Before acceptance, refusal returns the complete
offer, including the original reply right and deadline. A Binding retaining
the offer owns its redelivery. After acceptance an explicit owner MUST retain
pending work, original recipient/mapping, result/late value, effect certainty and
cleanup path. Byte views MUST retain actual physical backing across callbacks;
no borrow may outlive a native stack/buffer. Immutable backing MAY be shared
without body copy/fresh decode per recipient, with actual recipient costs paid.
Binding-native correlation, ACKs, retries inside an admitted mapping and wire
status conversion remain native responsibilities, bounded by declared policy.
They MUST NOT silently replay uncertain semantic effects.

`SPI-RETIRE-001`: Every native resource MUST have one physical owner and explicit
compatible participation/work leases. Logical close releases only its participation
and cannot stop siblings. Jobs, packets, replies, callbacks and SDK work retain
the actual retirement owner until terminal disposal. Final destruction waits for
final use. Idle retention/pools, reconnect, failure and explicit shutdown are
distinct bounded policies; last-route release need not trigger immediate close.
Only an authorized infrastructure owner may initiate whole-service shutdown,
revoking/draining affected dependents. Polling or a participation clone grants no
shutdown authority. Cross-Servient sharing requires an application-owned service
with distinct compatible trust/account leases, not an Engine session manager.
Terminal reconnect failure is a separate outcome: fence affected acceptance,
report the first cause and dependent availability/terminal outcomes, retain native
jobs and backing until bounded retirement or acknowledged whole-owner transfer,
and report remote effect uncertainty. It does not imply a shutdown request or
authorize implicit replay of semantic effects.

## Notification reception and control

A Binding owns native reception, unread ingress, compatible sharing, ordering,
distribution and the retirement of its native rights. Offer an occurrence for
semantic handoff only against demand and usable backing. Native push, streams,
callbacks and manual polling can all supply it. If native code can still write
to lent storage, the borrower must acknowledge the end of the loan before the
lender reuses it. A transferred occurrence and its exclusive reciprocal reply
stay together through disposition. A required reply needs real native capacity
and a qualified failure or refusal path.

For **assigned** data, loss, replies and command completions, preserve the
original recipient even when assignment took place inside the SDK. For
**unassigned** occurrences on a qualified shared notification source, select
eligible recipients at the mapping's declared admission point. At handoff
check source, Thing, member, filter, security compatibility and each
recipient's current grant. A live-only join excludes known pre-join backlog.
When registration identity matters for security, eligibility, filtering or
exclusive replies, qualify a discriminator, an isolated receiver or a
quiescence barrier. Decline sharing if attribution cannot be proven. A shared
route alone cannot distinguish registrations. Source authentication, freshness,
ordering, deduplication, replay, native backpressure and counted loss each
require evidence at the boundary that supplies the guarantee.

Expose already-observed native faults and gaps without waiting for receive
demand. Distinguish interruption, terminal loss and uncertain continuity, and
identify the dependents of a shared fault. Native end-of-stream behind unread
data can first be observed on the next native read. Prompt idle detection
requires a qualified native mechanism and scheduling assumptions. The Host
can drive the observed status without fetching another payload.

A described setup or cancellation can use finite exchange ownership for
pre-effect refusal with original input, accepted work, normal or late outcome
and acknowledged retirement. A native operation token can supply the same
evidence. At the effect boundary use the same resolved destination and
credential audience that policy authorized. At command acceptance move or
copy the required operand, or retain an explicit loan through its last use.
Subsequent observation of this accepted work can proceed under an independent
driver. Last-user housekeeping and sibling effects cannot supply the original
command's result. [Observable outcomes](interaction-core.md#stop-and-remote-evidence)

### Optional remote termination guarantees

Qualify removal, authoritative absence, session cleanup, quiescence, expiry
or bounded idempotent retry only for the original registration and the
guarantee each mechanism supplies. Record a session cleanup trigger and its
scope, including authority over affected users of a shared session. A local
deadline bounds waiting. Peer-enforced expiry is optional and absent by default
for both Bindings and Producers. Local ownership follows actual last use.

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

## Dynamic native destinations

SPI-NATIVE/DELIVERY-001 distinguish shared URI-variable/DataSchema meaning from
native address expansion, matching and physical ownership. A Binding may use the
shared bounded RFC utility, but qualifies supported address positions, performs
native parsing and checks its actual configuration after expansion. An IP, HTTP
authority, MQTT topic or connection is not a universal Engine target model.
RFC template expansion supplies no universal inverse matcher for Producer ingress.

The Host finite `ClientBinding::supports_uri_variables` is passive eligibility;
its compiler must qualify the actual mapping. `resolve_target` is pure and
bounded by the actual native resolver and available destination storage.
Resolution acquires no I/O, credentials or logical authority and
returns an opaque destination operand for fresh policy and credential checks.
Default implementations decline variables and support only their static operand.
Native invoke must verify/use the identical resolved destination before effects;
it cannot redirect, retarget or silently ignore operands after authorization.
Binding-specific incompatible values refuse without retry or implicit lowering.

This seam does not mandate a new artifact for each target, connection sharing,
one connection per Thing, a global target cache or a universal target program.
Logical close and original work/resource retention retain SPI-RETIRE-001 meaning.

## Explicit HTTP definition compilation

`HttpDefinitionCompiler::new` supplies optional owned HTTP preparation through
`ConsumerCompiler`. `HttpRequestDefinition::from_prepared` extracts one pure
compilation without retaining the first mapping's executor, endpoint or authority.
`with_definition` supplies it explicitly to later preparation. Ordinary
endpoint-specialized compilation remains supported; no cache, automatic matching
table or universal program is required.

There MUST be one authoritative HTTP Consumer input extraction for fresh
compilation and checked reuse. `HttpCompiler::extract` performs TD/native applicability checks
and produces `HttpRequestInput`: operation, secure mode, native authentication
placement, normalized method, bounded borrowed header name/value pairs, and
normalized response status/success/data/media facts. Response interpretation is
shared with Producer preparation. Method defaults, operation eligibility,
read/write flags, coding, unsupported instructions, response framing/uniqueness
and selected security qualification run for every source before reuse comparison.
Unsupported meaning cannot be hidden by equality to an older input.

Only `HttpRequestInput::lower` constructs Consumer instructions. It receives no
TD document, semantic node, endpoint, registration or independent dependency key.
Reuse compares the new input against its owned retained counterpart using the
same type's derived equality. Consequently any TD-dependent lowering extension
must enter that type; new fields participate in equality automatically and must
be supplied by its exhaustive extraction/ownership constructors. There is no
second traversal/projection that must independently remember compiler reads.
Changes to actual interpretation/configuration and owned backing still require
the normal private-policy version, resource-bound and executable review.

Successful fresh lowering validates header syntax/reserved placements and packs
headers and response discrimination tables. Equal normalized inputs under the
same complete HTTP configuration can reuse that success and its instructions
without repeating those operations. Extraction, method selection, response
interpretation/validation and security qualification are **not** skipped work.
Ignored metadata and equivalent explicit defaults do not become dependencies.
Header order/spelling remains an exact operand comparison. A changed relevant
input refuses the supplied definition; callers may explicitly compile another.

The endpoint/template is a separate checked instance operand. Each bind verifies
actual IP/scheme/authority/path/template syntax, capacity and operation eligibility.
Common TD admission, schema/response/URI-variable content, actual services and
fresh policy/credentials remain separately qualified. Different supported value
schemas may use identical native instructions only with their own qualified
semantic content. Full HTTP configuration, including private policy, format and
result/destination bounds, must agree. Registration identity/generation/ordinal
can differ; actual compiler/executor pairing and fresh artifact seals still apply.

One physical owner retains the inline instructions and exactly sized owned input
vectors/header strings at its original bank; no fixed dependency buffer or raw
extension tree is retained. Header input is bounded by eight pairs/1024 total
bytes, responses by 33 entries. Physical backing is reserved before owning that
data or lowering. Each mapping funds its own bound artifact, destination,
executor/services association and records. Cancelling or retiring one instance
cannot reclaim a sibling's data. Original backing survives normal/late results
and is destroyed before its original reservations release.

The existing owned cursor/output/temporary/cancellation/rollback contract and
Host deployment failure policy apply. Statistics distinguish actual lowering
attempts, input comparisons and successful destination bindings. Runtime calls
still materialize the existing inline instruction representation and retain
current I/O/occupancy/retirement guarantees; runtime-only HTTP acquires no
TD/compiler dependency. The [reuse evidence](../evidence/consumer-execution-reuse.md#explicit-http-definition-compilation)
measures setup-inclusive work, requested retained heap and capacity separately.
Sharing is optional and can cost more for a small or unique-definition workload;
no total preparation-time improvement or automatic profile choice is promised.

## Reusable HTTP Producer instructions

`HttpFiniteProducer::compiling` explicitly prepares reusable instructions for
the supported Host cleartext NoSec Property Read mapping. Preparation qualifies
all effective input before constructing one immutable native response table,
complete common response contract and value/response constraint trees.
`HttpProducerDefinition::from_program` extracts only this explicitly funded
compilation; ordinary specialized programs do not establish reuse eligibility.
`HttpFiniteProducer::reusing` supplies that definition to the existing actual
`ProducerCapability`, with fresh registration and listen operands. It never
falls back to compilation. Final qualification checks the actual supplied
definition as well as the original mapping, even under unchanged numeric
registration identity. This capability is not the older single-Property
`FiniteProducerCompiler` facade.

| Lifetime | Facts and obligations |
| --- | --- |
| Shared immutable instructions | Read operation, cleartext/NoSec framing, supported JSON response media, native status/success/data discrimination, complete response branches and prepared value/response schemas |
| Checked mapping | Fresh IP/loopback/nonzero address, scheme, exact authority/path/query and bounded URI, Property and Form coordinates, actual Binding identity/generation; every original eligibility/method/extension/schema/security check still runs |
| Native participation | Complete route inventory and method/path collisions, listener ownership, actual bound endpoint/readiness, request timeout, correlation, parser/connection and independent native retirement |
| Logical publication | Complete retained final TD and behavior coverage, exact current authority/generation, publication/retirement and independently funded instance records |
| Accepted interaction | Fresh permission, original recipient/behavior, validated selected response, effect/delivery, unread settlement and cleanup owners |

Property names, TD identifiers/titles, Form indices and native endpoints may
differ because they do not enter the shared instructions. Nested schema field
names/required sets, constraints, supported media, response order/status/success
and all facts observed by lowering remain dependencies. Unsupported operations,
methods, security, coding, templates and extension assertions still refuse.
The implementation is process-local under one concrete compiler/validator/native
policy; no persistence/version negotiation or cross-Binding compatibility is
inferred. Live TLS/key/verifier services are not moved into the definition.

Each lowering owns its provisional scratch and output while they overlap.
Every retained program reference keeps the original instruction, schema and
response backing alive through final disposal. Per-mapping operands and records
need their own space. Rechecking compatibility can still require scratch.

`native_compilations`, `dependency_checks` and `mapping_bindings` observe the
whole-Thing capability path: actual lowering attempts (including fresh support
probes), comparisons, and successfully prepared route bindings respectively.
They are not Thing counts, runtime throughput or a total preparation-time claim.
The [real HTTP evidence](../evidence/producer-preparation-reuse.md) scopes this
increment. Write/collection/Action/notification reuse, secure Producer reuse and
broader profiles remain unqualified; their specialized execution is retained.

## Independent HTTP listener participation

The finite HTTP implementation can use a caller-provisioned `HttpFiniteListener`
through `HttpFiniteConfig::with_listener`. This is a concrete native owner under
SPI-NATIVE/RETIRE-001, not another Engine SPI. `FiniteIngressBinding` already
supports shared infrastructure; its configuration, original candidates/replies
and exact closed mapping coverage are sufficient for separate participation.
Each complete description still selects actual providers, qualifies every retained
Form/effective operation, captures behavior/services and commits its own logical
publication. Sharing an HTTP address confers no shared permission or behavior.

This optional listener admits compatible cleartext loopback configurations with
the same nonzero address and request timeout, driven in one monotonic clock
domain. It atomically reserves each participant's entire route set at funded
start, with at most 32 mappings across the listener. Method/path collisions refuse
regardless of logical key, provider or Property name. Independent native coverage
and closed readiness remain mandatory; known listener failure cannot certify
final coverage. Existing exclusive HTTP/HTTPS participants retain their scope.

Native receive progress may be supplied by any receiving participant. Each turn
accepts at most one socket and inspects one unclassified head in round-robin order,
peeking at most 8192 bytes with 16 header slots. Up to 32 unclassified sockets and
one queued-or-active connection per participant are retained; the OS backlog is
requested at 128. A busy recipient or unknown/malformed route closes that socket
without dispatch. Header selection stays in HTTP; the existing native parser
still checks exact Host, version, framing, credentials and payload before offering
a candidate. Its existing 4096-byte read/write allowance remains additional to the
head peek. Native progress/SDK backing is separate from Engine work/accounts.

Native receive wakes are advisory retry hints, including on an idle listener;
they do not indicate socket readiness or notify a different recipient's driver.
The native handoff completes and the listener mutex is released before invoking
the supplied Waker. The caller still paces/coalesces turns and drives all relevant
participants with bounded operations and the supplied monotonic clock, including maintenance and cleanup.
There is no OS/timer registration or wake-only progress guarantee; a no-op Waker
is valid for a manually paced loop. Active connection polling and disposal also
occur outside the listener lock; queued drivers remain unpolled until handoff.

A staged recipient may retain one native connection while siblings serve; it
cannot dispatch before its publication gate opens. The original accept deadline
spans native queueing, input, dispatch and reply. Receiving turns expire staged
queues and unclassified heads without requiring their recipient to publish.
Each accepted socket records the latest original native lease: later route
registrations cannot receive that input, including after replacement. OS backlog
traffic has no assigned recipient until native acceptance; no arrival-time global
publication boundary is claimed.

Closing or dropping one participant disposes its queued/active connection and
route lease. Sibling routes and accepted work continue. Same-route replacement
requires closing the old native lease first; different routes may stage and
publish concurrently with retained old work. The Engine's original replacement,
late-result and acknowledgement rules remain unchanged. The last lease closes
the listener and unclassified sockets even while passive infrastructure handles
remain. Handles grant no whole-service shutdown API. A terminal shared native
failure fences new native acceptance/coverage as each participant observes it;
original results and cleanup still belong to their respective participants.

[Real HTTP evidence](../evidence/producer-shared-http-listener.md) qualifies
Host/manual NoSec Property Read with independent publication/replacement, policy,
native pressure and final release. Shared HTTPS, continuing Actions, mixed
interaction families, cross-Servient trust configurations and broader profiles
are not established by that fixture. No Engine router, universal service manager,
mandatory per-Thing Runtime or compatibility facade is introduced.

## Publication and security collaboration

Producer publication follows [PREP-COVER-001](planning.md) and SAFE-PUBLISH-001.
Native setup may be externally visible while semantic ingress remains closed.
Before opening ingress, Servient checks the required installed members, their
actual endpoints, native collision rules, mapping inventory and service owners.
Each eligible Binding exposes all shared mutable inputs to its support answers
and declared bounds. Each native member does the same for installed mappings,
services and readiness. Fixed operands can establish stability by construction.
Reloadable owners order changes against Servient's local decision. In Host
HTTP, each version of a Basic or API-key registration pairs the executable
verifier with its work bound. Replacing either pair or losing a shared listener
invalidates staged coverage. Per-request credential verification and authorization
stay live.
Network availability and cached TD visibility remain independently ordered.

Bounded authentication parsing/handshake may occur before final authorization;
only configured verification establishes a principal. Native source evidence,
captures and actual destinations feed Engine policy. Credential services may
use typed/opaque capabilities; no protocol security enum belongs in Core.

## Resource and progress representations

Each facet supplies its actual work, storage, native right and bounded poll or
slice. A publication facet assembles a closed participation. An outbound exchange
retains its native completion and retirement. The Binding bounds wire bytes,
queues, retries and last-user release at their actual owners. Decline a callback
whose inclusive cost exceeds the supported drive. An ordinary third-party
registration needs no transitive footprint catalogue, generic funding receipt,
budget factory or executor. A concrete typed slot proves its layout and
exclusivity. Enforce indirect storage and any separately promised quota where
they are controlled.

An advance availability promise uses slots from the real supplying pool or
partition. Move them into the same member, exchange and settlement operations.
A Binding unable to supply the guarantee can still serve ordinary admissions.
Refuse the requested promise before taking native resources.

Optional [Host Consumer turns](runtime-safety.md#host-consumer-execution-turns)
borrow existing Servient capacity owners. This adds no Binding callback, native
task inventory or Engine-owned transport loop. Bindings keep actual descriptor,
connection, topic, continuation, retry and physical-release ownership. The Host
supplies native wake integration and independent maintenance turns under that
contract; no native source gains Servient admission or dispatch authority.

## Removed general contracts and retained adapters

ADR-0025 supersedes ADR-0002/0003/0005/0008/0009/0010/0012 physical APIs and
ADR-0024's mandatory final-route retirement trigger. The prior route-stage,
route-scoped poll_accept permit, equality-key collision and common outbound
request inventories are no longer general SPI authority. The same single-owner,
closed semantic acceptance, cancellation-late-value and acknowledged transfer
invariants remain mandatory under the requirements above and Runtime Safety.

Existing Core route carriers, HostBindingCall, Consumer registrations and the
single synchronous Property Read Producer remain restricted working adapters.
Their actual safety checks MUST NOT be weakened while retained. The authority
migration itself introduced no new facade or interaction-family implementation;
later composed HTTP Action delivery uses the successor boundary below. Historical
contracts/evidence remain available at the pinned predecessor.

### Producer Action candidates and native participation

`ClosedProducerParticipation`, `ProducerOwnerToken` and
`ProducerParticipationId` identify the original participation. Readiness
and membership checks receive only passive issuer identity and instance keys.
Neither those checks nor native progress may receive Servient, application
handlers, or a trait forwarding logical dispatch/revocation. Issuer identity is
not permission. Publication remains a Servient-local commit over the complete
qualified original participation set.

`ProducerActionBinding` yields an owned matched `ProducerActionCandidate` while
retaining the original native input/reply opportunity. Servient decides invoke,
query and cancel admission using captured routes/services and fresh policy. It
retains logical handles, continuation progress, terminal retention and settlement.
If the mapping advertises an addressable invocation ID or promises a later
Query, Cancel or root status lookup, the Binding must secure the means to
resolve that invocation before handler entry. It can derive an ID from the
pinned invocation or claim an exclusive record. Competing callbacks cannot consume that claim, and installing
the association needs no further capacity. It remains usable for the advertised
lifetime even if the first reply fails. An invoke-only mapping that promises
only an acknowledgement can use its reply slot while the correlation table for
later requests is full. The Binding owns record attribution, matching,
encoding, ordering, delivery evidence and physical disposal. A wire ID resolves the original invocation. Local handle
recovery/progress/acknowledgement is confined to the original invoke participation.
Install any promised wire association before fallible acceptance encoding. Described
query/cancel and a qualified root inventory may use different participants: they
still require the original instance, captured operation route, principal and fresh
policy. HTTP's same-native-owner inventory restriction is not an Engine rule.

Borrowed `ProducerActionReply`/`RawActionView` observations confer no callback or
result ownership. Reply/collection encoding does no I/O. Only later bounded native
progress may send the original response. Root observations are authorized at
Servient and serialized/ordered at the Binding; partial encoding must be replaced
by refusal after any semantic failure. Collection support is optional and defaults
to refusal. Closing an initiating exchange does not dispose the Action; native
record removal follows Servient acknowledgement, whose transferred result owner
still retains its original capacity until disposal.

`ProducerActionBinding::poll_action` remains valid for native maintenance after
participation close while original logical work/results retire. Closing/closed
polls yield no new candidate; a closed gate is not by itself an unsupported
operation. This does not move application continuation progress into the Binding.
Optional [Host Producer turns](runtime-safety.md#host-producer-execution-turns)
retain typed Servient operations with existing native owners. Bindings receive
no logical registry, dispatch callback or new universal progress SPI.

Native failure is evidence, not a logical revocation decision. Servient's
`reconcile_participation` validates issuer/instance association and requires the
participant's exact identity in that incarnation's committed native set. Observed
loss of a required installed member fences its dependent publication. A failed
delivery with a healthy member retains its own retirement and result. A failed
uncommitted participant may
retire its own native work before or after another participant publishes the same
key; passive origin/key association cannot revoke that publication or its Actions.
`step_actions` and `step_notifications` apply that boundary for their distinct
facets. TD lookup and dispatch check the original ingress gates directly,
including after a caller polls a native participant independently. Native cleanup
still requires caller-driven progress.
MQTT readiness/health/close therefore receives no logical owner. Logical
notification metadata belongs to Servient. A native participant supplies its
bounded data storage and available publication slots. The manual Host evidence
applies to those facets.

The optional composed Host Producer handoff supplies a closed participation
lease for each independently installed native contribution. It checks the exact
owned definition/operation against one unambiguous participant, plus readiness,
and requires every participant to cover at least one operation of that same
qualified exposure. Finite readiness also checks the exact logical instance,
requires input/output validation to be enabled and verifies its captured service;
an explicitly raw runtime cannot qualify a published exposure. An unrelated
closed runtime cannot be opened as an extra participant. The
handoff installs a staged `ProducerIngressGate` for each participant and opens
the complete set inside the Servient publication boundary. The same commit
withdraws the original gates of any displaced incarnation. Withdrawal is terminal
for that gate. Reconciliation retires its own native participant even after
registry replacement. Third-party `open` callbacks
after logical commit are not permitted: reentrancy or partial opening would
leave a multi-participant publication observably half-open despite a non-fallible
contract. Gate loans and checks finish before commit; no linked callback,
allocation or fallible native operation occurs while flipping them. Revocation
closes all original gates without calling the native drivers. A lease is not a
permanent receive grant: a Serving participant checks its gate before every
new semantic ingress, including after an earlier exchange. Owned replies and
native cleanup can still finish after the gate closes. A lease is not a
native connection or per-Thing Binding runtime: one Binding owner
can retain many leases and Things, and closing one releases only that participation.

### Finite reply retirement

Finite Bindings with independently fallible ingress implement
`FiniteIngressBinding::check_ingress` as a bounded, passive read of their
native owner. A full result slot or waiting handler cannot prevent bounded
maintenance of ingress or retirement of an independent reply.
On withdrawal, Servient requests `ProducerRetirement::Drain`. A participant
with an accepted reply continues its original funded writes until completion,
delivery failure or deadline, subject to its delivery authorization. Explicit
close or rollback requests `ProducerRetirement::Close` and preserves evidence
of any partial write. Wrappers forward the retirement intent.

On expiry the Binding retires the original finite reply. It must distinguish
a retryable failure isolated to that reply from loss of isolation or installed
ingress. For an isolated failure, return the cleanup error to Servient with the
reply still owned. Servient records it against that exchange alongside its first
local cause and retries retirement with the same reply on the next eligible
turn. Pending also retains the reply. A healthy gate stays available and other
exchanges on the member can complete. Only confirmed retirement releases the
exchange's native slot. Report actual delivery, including `Unknown` for an
interrupted partial write.

If the Binding requires member close to retire the reply, it reports that scope
explicitly. Independent ingress loss remains observable through `check_ingress`
during retirement. Servient fences the affected participation and publication,
then drains the original outstanding rights. `poll_retire_reply` returns
`ReplyRetirementError::Isolated` or `ReplyRetirementError::Member`. Both
outcomes leave the original reply with its owner until native disposal.

The HTTP finite participant can share one listener across up to 32 independently
prepared Property Read/Write and Thing-root finite collection mappings; native
method/path collisions refuse before setup. `FiniteIngressBinding::validator` supplies one captured `FiniteValidator`
that checks the original candidate's separate input/output roles. There is no
HTTP method, status or retry case in this SPI. A linked
test-only UDP Action participant exercises shared infrastructure and continuing
work over actual I/O. The HTTP Action participant adds a production loopback
 mapping with independent invoke/status/cancel Forms, publication-captured JSON/type
 validation, retained native correlation and manually driven continuing work.
  The composed handoff captures the actual invoke-route validation service and
  each described query/cancel mapping from selected native participants before
  publication. Missing services or control routes refuse qualification; after
  commit the Servient checks the captured Action and operation routes, so a raw
  request cannot downgrade published execution or invent a control Form.
UDP remains test-only. The HTTP Action participant may own several Actions and
one root status mapping on the same listener. Before advertising aggregation it
MUST prove that every declared Action's entire supported invoke/control set is
in that actual native owner. A separately prepared listener cannot satisfy that
inventory through a silent fetch/fan-out. Exact native record-to-Action matching
precedes control dispatch; an invocation token cannot cross another Action's
control path even if their original Form ordinals coincide. Native reply
settlements retain original recipient, target, operation and route, including
root queries with no single invocation. This concrete topology does not constrain
other Bindings' infrastructure layouts or cross-Binding Action routes.

QueryAllActions uses a finite Consumer exchange with separately captured actual
status-validation support. The Producer participant supplies a distinct root
control route at qualification, alongside invoke validation and leaf controls.
Native aggregation, status-resource identity, encoding, ordering and any actual
consistency evidence stay inside the Binding. Servient owns terminal-result
retention and acknowledgement; native history removal follows that decision. Shared borrowed
invocation views confer neither dispatch nor infrastructure shutdown authority.
The [HTTP mapping](../../protocol-bindings/protocols/http/README.md#thing-root-action-status-query)
is an explicit draft-derived subset, not a universal Action/session protocol.

Producer Action query/settlement output lends byte/media slices and fixed metadata,
not a clonable InteractionOutput/Payload/body Arc. Native encoding stays under
its existing Binding owner and envelope; retaining original semantic output
requires retaining its result owner. Acknowledging a native record does not release
the Servient result slot while its original value is still held.

Finite Consumer settlements use the same Core `InteractionOutputView`/`PayloadView`
for normal, rejected and late native output. `ConsumerNativeOutcome` exposes
returned slices/errors or the exact borrowed cancellation disposition; the owning
Binding settlement remains private to its funded Consumer owner. Neither an
owning payload nor its body Arc is lent by a diagnostic accessor. This changes
no native completion, cancellation, transfer or effect evidence.

Producer notification participants additionally supply their exact emission mapping
and actual validation/security services for each selected Property observe,
Thing-root observe-all/subscribe-all or Event subscribe Form before
publication. These services and the complete data allowance are recaptured and
compared before commit; missing or substituted services refuse. Native notification
publication has separate start, progress and retirement controls, not a finite
reply opportunity. Native matching, control I/O and distribution stay with the Binding or broker.
An application-controlled Producer authorizes and owns each accepted subscription.
Physical subscription cardinality follows the native mapping.

Each selected notification start Form contributes one captured route. Its stop
operation still needs complete qualification. A native participation can
supply many routes and declares its concurrent publication slots separately.
The Host registry bounds application sources through its configured behavior
count. Its finite and Action handler lookup envelope remains 16. Servient bounds
the captured table and the actual member records independently. [Capacity ownership](foundation.md)

A Producer can report `LocallyPublished` for an attributable completion at its
declared local send boundary. SDK queue acceptance establishes only handoff.
Interrupted or uncorrelatable sends can remain uncertain. Local completion is
possible with zero recipients. The native writer can return to service at
packet completion while an original outcome is held. Damage to a shared stream
fences its dependents. The handwritten QoS 0 fixture exercises a completed
local write. Its replacement must qualify its own completion signal.
[MQTT cutover and evidence](../work-packages/WP-600-protocol-bindings.md#mqtt-withdrawal-and-sdk-qualification)

The manual Host publication records bounded opaque identities of the original
native participation owners. Publication and retirement reject duplicate,
foreign, omitted or substituted participants. These identities retain no logical
permission or native shutdown authority. An optional owned composition handoff
retains the actual participants and their transferred capacity owner; typed native
progress remains specific to each capability. Each adopted participant retains
its actual backing through native and result disposal, including while lent
to a caller. Drop owes its qualified bounded local disposal. Shared infrastructure
keeps its Binding-owned policy and final-use lifetime.

The retained Property Read `ProducerExecutor::install_policy` borrows the exact
checked native program. Its declaration covers the program's complete indirect
backing, largest individual allocation and bounded local destruction, including
variable schema storage. Preparation captures it after lowering; runtime admission
and currentness checks compare it against that same program. An installation
sharing immutable program backing retains the original charge through final
disposal rather than declaring a second physical allocation.


Open finite Consumer registration pairs the actual portable `ConsumerCompiler`
with the immutable `HostConsumerBindingRegistration`; refusal returns both
original owners. Typed/static pairing has the corresponding public generic path.
Eligibility does not downcast to a built-in compiler, require private inline
support, or require a Copy artifact. Generic compiler erasure keeps its original
owned cursor, output and failure-return mechanisms. The builder bounds actual
indirect backing and destruction as well as the storage for the cursor itself.
The actual data and destination/access services remain captured through execution;
a caller supplies no replacement executor, codec, validator or configuration to a
finite operation. Supplying a separate finite work owner changes Engine
capacity, not this captured native association. The same qualified mapping can
serve independent Consumer associations, but actual native concurrency and
endpoint/variable compatibility remain enforced by its original registration.
A vacant Engine slot is no promise of a free native exchange. `ClientBinding::supports_operation` is only coarse eligibility;
the actual compiler and captured services prove complete Form support. Reusable
semantic content does not qualify another native mapping. The finite preparation
handoff retains exact native artifacts and actual data/execution dependencies;
source-free instance binding supplies access policy/accounts over those owners.
For finite prepared dispatch, `ClientBinding::qualification_revision` covers
operation/URI support and the meaning of pure destination resolution. These
answers MUST stay stable within a revision; a mutable implementation or wrapper
MUST propagate a non-reused revision before changing them. Check metadata,
relevant configuration and actual capacity at their own boundaries.
`ConsumerDefinition` carries
the qualification into Core's sealed dispatch without another coarse eligibility
probe; direct unprepared registration calls still check operation eligibility.
Request identity/operation, original artifact pairing, actual native admission,
result sealing and Binding-owned representation checks remain mandatory.
`ConsumerDataService::qualification_revision` similarly covers complete
schema/media support, while availability and resource bounds remain live checks.
`ConsumerAccessService::qualification_revision` covers complete security support
and its actual security dependencies; it replaces the optional
`security_revision` method. All three provider facets require explicit revision
methods, with no default. Fixed providers explicitly return zero; wrappers
propagate every actual invalidation, without hashing independent revisions into
a value that could be reused. Credentials and current authorization are always
separately obtained. A revision represents no execution grant, cache, native ABI
or protocol whitelist.
HTTP's current full-target artifact remains specialized for its target, method
and headers. A later endpoint or changed native configuration must pass its actual
compiler/compatibility checks; replacing an envelope identity is insufficient.
Shared actual service/registration backing retains original funding through all
mapping and result references. The Host
Consumer entry is `start_finite`; the incorrect Property Read-only entry is
removed there. Retained dual-role/static Property Read adapters still reject other
operations explicitly. Finite requests carry their selected operation and optional
application input; they do not represent continuing Action or notification
conversations. Existing inline aggregate and raw finite APIs retain their
restricted purposes. Notification preparation uses a separate typed facet:
`ConsumerNotificationPreparation` compiles owned programs on the actual
`ConsumerNotificationBinding` registration. The schema operand is borrowed complete
common meaning, not a by-value tree to copy or a native support certificate.
Its operation-scoped Property/collection/Event registry
captures actual services and configuration without adding finite methods or
passing TD/compiler owners into execution. MQTT supplies that real native facet;
its shared topic interests, queues, control correlation, wakers and final socket
release remain Binding-owned. Each Engine recipient retains independent logical
acceptance, value/data validation, loss and stop. A native program retains its
Property/collection/Event kind, so source-free pairing cannot relabel an Event subscription
as Property observation. The Property DataSchema is distinct from all Event
roles; no native subscription ACK is a Property value. Separate control/response capabilities
must be supported explicitly; protocol ACKs cannot stand in for application data.

Leaf and collection programs can serve independent associations under their
original configuration. A root observation retains one Thing Form, group
authority and member schemas. The Binding maps native evidence to a complete
named Property map or an exact Event identity according to its qualified
representation. Occurrence name and data backing both count at handoff. An
exclusive response follows its original exchange and the retained Event's
response role. Root operations never fall back to a set of leaf subscriptions.
The existing handwritten MQTT subset exercises an exact topic for Property
maps and a terminal single-level filter for named Events. Its restrictions and
wire fixtures are recorded with that implementation. [MQTT subset](../../protocol-bindings/protocols/mqtt/README.md)

Notification kind is an explicit semantic operand, checked against target scope,
actual native program and captured publication route. Producer route lookup uses
both target and kind. Neither a Thing-root target
nor a protocol topic alone identifies the interaction family.

Continuing Consumer Actions use `ConsumerActionMapping` and
`ConsumerActionExchange`, separate from finite results and notification
participation. Every selected operation owns its actual immutable native mapping,
registration/configuration, concrete exchange, continuation and result bounds.
Admission preserves the original dependencies. A shared actual mapping may
serve independent Consumer associations, while fresh permission and admitted native
exchanges remain independent. This grants no cross-endpoint or cross-TD reuse
without concrete dependency qualification. A control's `supports_continuation`
is a bounded, passive comparison with the actual Invoke mapping. An incompatible
pair returns `UnsupportedOperation` so Planning can examine another pairing.
Other errors propagate. The answer must stay stable under the selection
configuration. Different Binding implementations can share a continuation
contract, and two mappings of the same protocol can address incompatible peers.
`destination` calculates the actual target before fresh authorization.
`start` receives that exact operand and captures all borrowed input. The typed
`ActionBinding::Destination` lends identical target text from resolution until
disposal, including after exchange and continuation retirement and through
settlement handoff and validated result loans. Before a native effect, the
Binding must secure the original exchange, any promised continuation or value
backing and local retirement. A typed exchange can use
inline or exclusive storage. Host Bindings can move an admitted byte buffer into
`ConsumerActionOutput` and release the native exchange independently. Refusal permits
no semantic effect. Refused control start does not withdraw unrelated admitted
Invoke work. A successful start retains that operation's own dependencies through
exchange retirement and any unread result; merely retaining a sibling mapping
confers neither permission nor an invocation-wide revocation right. Tokens and
native response envelopes stay opaque to the Engine.

Shared Action schemas do not select a universal representation. Each mapping
is paired with its own qualified data service, media and concrete bounds for
the application-value roles it can return or consume. Invoke qualifies input
and possible completed output. Query qualifies completed output. Cancel's
native acknowledgement carries no application value. A Binding lifts
only an actual completed value into `ConsumerActionReply::Complete`, retaining
that exchange's original payload/media. Native pending/status envelopes remain
Binding-owned. For a validated handoff of normal or late output, the returning
operation's service checks the exact value against the shared output schema
using its own media and limits. Returning media cannot select a replacement codec.

The exchange owner remains retained after response/error until successful local
retirement, including late observations. Pending or failed retirement cannot
release its slot/backing/funding. `abort_local` consumes the complete owner under
a mandatory finite nonblocking local-disposal contract, including destructors;
it makes no remote-cancellation claim. This Host subset admits no detached jobs
or asynchronous cleanup transfer. A Binding that cannot meet local disposal needs
a separately implemented acknowledged successor rather than a fabricated success.
The HTTP mapping has one active finite exchange per actual registration, released
after physical retirement; invocation capacity is independently Engine-owned.

A normal poll error and an original late observation from retirement are separate
outcomes. The Consumer retains the poll error immediately and keeps any late
completion returned by `poll_close` as raw evidence. The Binding performs a bounded close poll without entering access or codec
services. A validator supplies a bounded operation using stack or original
protected workspace when application handoff needs it. Core
governs disposal and validated handoff. [Action outcomes](interaction-core.md#continuing-execution-across-representations)
Consumer Action settlements lend original input and normal/late output slices;
the native exchange may transfer owned output into the invocation, but application
observation cannot detach its body owner from the retained funding.

## Native Thing-root Property collection reads

The implemented finite subset includes all/selected root collection reads and writes; operation flags
alone do not establish support. The actual compiler qualifies its own root Form,
codec/collection service, native mapping and configuration. The HTTP participant
retains an explicit `AffordanceTarget` for every native mapping, preserving Thing
versus Property scope without a sentinel name. Native method/path collisions,
including two different GET operations, refuse before acquisition. Required
coverage compares the original root Form/operation/definition and actual participant.

The Host HTTP finite Consumer permits one unretired native exchange per actual
registration. It releases that occupancy only after dropping the complete
connection/driver, including on error or local cancellation. Original normal,
error and cancellation settlements retain their services, definitions, evidence
and funding independently. Their later destruction cannot release a successor's
occupancy. This concrete policy does not define Thing cardinality, increase
concurrent exchanges or prescribe occupancy lifetimes for other Bindings.

The captured validator must support the complete named-member traversal within
its bounded operation or slice. Before accepting a result obligation, provide
the backing needed for its validated handoff. On yield retain the original
exchange. A caller-owned fixed buffer can supply the same guarantee.
The handler can change interior service policy despite a retained validator loan.
Immediately before output validation, the finite owner rechecks that exact
validator's captured configuration and availability. A change fences the exchange before
the callback, retaining its original reply, accepted behavior and uncertain effect
through native retirement. Restoring metadata cannot reopen the fenced exchange.
Loss of lookup availability with a stable captured bound still permits validation
of the original late result through the retained service; native delivery remains
fenced by the current-pair check.

`FiniteValidator::validate_output` receives the original `InteractionInput`
alongside the original candidate. Selected-member output validation must use that
input, including during late-result handling, rather than current/global request
state. Bound repeated decoding of the original selection and traversal of the
output within the supported operation. Recheck dependencies after the handler.

WriteAllProperties qualifies a separate writable input map and empty completion
role. The captured validator checks the **entire** input before application
authorization and entry. The bounded traversal covers every selected member.
Handler success certifies reported whole-group completion. Atomicity and
rollback depend on the underlying operation. Handler failure after entry retains
possible partial effects. Native reply delivery remains a separate fact.

WriteMultipleProperties uses complete writable eligibility with a separately
validated per-call map/set. Its native input is one group interaction, not a list
of implicit single writes. Captured output validation receives the original input
to associate any `PropertyWriteReport` with precisely that call's selected set.
The [Core report contract](interaction-core.md) retains
member effects, opaque member statuses and supported atomicity independently of
aggregate completion, local cause and delivery. The carrier is inline: existing
`size_of`-based call/output reservations cover it, with no report allocation or
variable cleanup obligation. Normal, unread and late reports use the same
identity/seal/selection checks. An incomplete report is evidence rather than
whole-group success. No HTTP-specific empty-result rule limits another Binding.

HTTP owns its GET/200 JSON all-read, explicit POST/200 JSON selected-read and
PUT/204 empty all/selected-write mappings, with strict complete-result refusal
policy, documented in [its README](../../protocol-bindings/protocols/http/README.md#thing-root-readallproperties).
Other Bindings decline collection operations unless their actual native
capabilities support them. The Engine does not call individual Property operations,
interpret HTTP aggregation, or grant snapshot/atomicity guarantees. Native error
responses cannot certify pre-effect refusal without an actual supported mapping;
uncertain group writes MUST NOT be automatically replayed.
HTTP cannot encode member reports and refuses them, including complete reports,
instead of erasing them or claiming 204 completion. The independent datagram
fixture tests a different native report mapping through public Cargo APIs; it
does not establish production protocol or WebDAV support.

## Shared structured validator qualification

Native participants retain actual source-independent validation services.
PreparedSchema is borrowed, not a Copy kind marker or a protocol program.
Core owns the constraints; concrete codecs supply ValueAccess and media/syntax
rules. Scalar schema support and complete collection-map support are independent
facets: qualification must ask the actual facet used at execution. The default
scalar data-service support covers only primitive type assertions; structured
support is explicit. HTTP's captured JSON services support the bounded Core
subset, with bounded validation scratch and schema backing retained by
native program/configuration snapshots. A native compiler still checks actual
endpoint/method/header/configuration facts. Non-JSON codecs can implement value
access without JSON coercion; no non-JSON interoperability claim follows here.

Continuing HTTP Action input/output use that same constraint/codec contract.
Consumer native qualification consumes the already prepared common meaning;
it does not compile a duplicate schema inside each invoke/control probe. Producer
definition clones and captured Action validators retain immutable value-role
backing. Selected final-TD checks compare borrowed constraints against that
original owner. Native definitions account for variable backing and support-probe
scratch. Native status, continuation, cancellation and physical exchange owners
retain their existing independent contracts. Root Action status and MQTT
notification profiles are separately qualified; this Action support does not widen them.

Qualify bounded structured JSON validation for the complete supported input,
including repeated field scans. Split or refuse an excessively large callback.
The Action's original validation service and schema govern returned output.
A changed dependency fences successful validation. Close and native retirement
can advance without invoking that service.

MQTT's leaf Property/Event JSON services explicitly qualify the same bounded
structured constraints. Producer definitions and captured validators share the
original immutable role owner. Prepared definitions fund variable role backing
once. Managed native participation proves exact schema-owner identity when
qualifying coverage, funds its references and JSON scratch envelope, and retains
the transferred original funding through final work disposal. Equal values from
an independently compiled schema do not establish this ownership compatibility.
Pair the complete native operation inventory, including each retained definition,
with the final covered mappings. An unpaired definition refuses publication.
Each accepted delivery has the storage needed for its validation. Actual MQTT
protocol mapping, NoSec policy, topic attribution and
control/response refusal remain independent checks. Collection mappings retain
their explicitly narrower type-only subset; no Event response follows from a
protocol ACK. See [the concrete mapping](../../protocol-bindings/protocols/mqtt/README.md).

## Finite security verification

An authenticated finite Binding verifies evidence retained by the exact
original reply within its bounded native facet. Qualify the verifier and its
configuration before use and recheck after authorization. Verification
establishes a principal independently of application permission. Dispatch MUST
refuse an already closed publication gate before callbacks. After the last
verification, validation or authorization callback and immediately before
accepting behavior, dispatch MUST recheck the original instance, publication
gate and actual Binding/service pair. Invalidated candidates retain their
original ingress/reply for funded native retirement without entering behavior;
their effect remains NotInvoked. Before each successful native send the runtime
repeats verification, requires the original identity/claims and instance currentness, and invokes the original handler's
fresh application permission, then rechecks verification before native entry.
After those callbacks, the original accepted instance, publication gate and
actual Binding/service pair MUST still be current immediately before native
send. A pre-callback currentness observation grants no permission at that edge.
`FiniteIngressBinding::security_revision` projects the actual verifier's passive
invalidation revision; `RawFiniteHandler::authorization_revision` belongs to
application policy. Sample the former before verification and the latter before
authorization and compare both after the last callback, before behavior/native
entry. A changed revision refuses that attempt; there is no unbounded loop of
mutually invalidating callbacks. The concrete verifier also checks its revision
and applicable limits after verification before publishing a Principal. The revision
contract and acceptance linearization are defined by EXEC-SECURITY-001.
Failure retains the original input/result and native retirement owner; partial
delivery remains Unknown. Redacted protocol
refusals require no permission to deliver application data. The trusted native
principal adapter establishes only its existing identity guarantee. Wrappers
claiming authentication must forward the actual verifier and its revisions.


The finite security collaboration also applies to composed requirements. The
native program retains every advertised branch on Producer paths, or the exact
selected Consumer conjunction. A Binding must independently qualify credential
placements and simultaneous execution, including conflicts with static Form
instructions and indistinguishable alternatives. Native evidence selects one
complete qualified branch and remains with that original reply; it cannot trigger
weaker fallback on authentication failure. Each required verifier must fit the
inclusive callback bound. Recheck actual readiness and dependency revisions
before each verifier. Snapshot all dependency revisions
before verification and recheck the whole sequence after the last callback,
including when one verifier invalidates another. Identity equality cannot replace
this check. Core's EXEC-SECURITY-001 owns the shared composition/authority contract;
concrete Binding documentation owns supported mechanisms and identity composition.

## TD-described finite response identification

A concrete finite Binding qualifies and retains its own unambiguous native
mapping for every admitted primary/additional response. TD branch identity is
independent of native status type, numeric range or representation. A Binding
may classify by content type, native codes, headers or another protocol-native
mechanism; the Engine defines none of those matching schemes. Native numeric
status in BindingResponseMetadata is optional diagnostic provenance. It cannot
supply WoT success or enlarge the original owner's admitted response set.

Native classification returns the original TD branch and terminal disposition;
the result owner independently checks admitted shape, exact media/coding and the
selected schema through captured services. Supplying an arbitrary additional
index or plausible native status is insufficient. A Producer's branch choice
likewise passes captured validation before native encoding. Raw carriers admit
only their narrower documented primary shapes. Local delivery failure and an
application-declared error response remain different outcomes. The actual
Binding must refuse continuing/accepted native states when it cannot establish
the claimed finite semantics; an HTTP status number has no meaning in Core.

The [HTTP response profile](../../protocol-bindings/protocols/http/README.md#td-described-finite-response-alternatives)
provides the first concrete mapping. It does not define a universal response
manager, codec family, success-code class or replacement for continuing lifetimes.

`FiniteValidator::response_contract` lends the original accepted opportunity's
common alternatives to HandlerContext; alternative-capable providers/wrappers
must supply or forward that loan within the bounded validation operation.
Target/operation equality cannot substitute a sibling Form's contract. Actual native attribution/correlation remains Binding-owned:
HTTP's exclusive exchange retains its matched mapping index through validation
and reply, and its validator uses that original index for both data roles and
context lending. The index is checked against the original private reply's
correlation, rather than exposed as a universal Engine route/Form token.
Other native concurrency/lifetime strategies must establish equivalent original
attribution within their own capabilities.

Retaining a settled finite Producer result does not imply native occupancy.
The optional Host [finite work capacity](runtime-safety.md#finite-producer-participation-and-work-capacity)
can admit subsequent exchanges while earlier results remain unread. This changes
no native facet: HTTP still has one queued-or-active connection per participation,
the original accepted mapping/correlation through send/close, and independent
listener leases. Pending parsing retains the Binding's original native owner.
Before accepting an exclusive offer, the Engine secures the owed outcome and
retirement. A shared slot confers no right to redirect a reply.
