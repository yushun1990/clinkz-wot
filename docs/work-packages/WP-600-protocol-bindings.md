# WP-600 — Concrete protocol integration — v6.0

## Target and dependency

Continue Host HTTP/HTTPS production direction; add useful supported capabilities against successor contracts. Zenoh/pico remain optional future Bindings. Keep concrete SDK/security/transport policy in the Binding.

Exact package dependencies belong to [index.toml](index.toml). Runtime and optional
preparation are distinct: dynamic preparation integration needs WP-200, while
execution-only composition does not. Package completion is not a blanket start
barrier; exact available predecessors and affected authority must support the
chosen slice under ADR-0013. No new runtime tranche is admitted by this migration.

## Authority and completion

Applicable requirements: SPI-COMPOSE-001, SPI-NATIVE-001, SPI-INGRESS-001, SPI-DELIVERY-001, SPI-RETIRE-001, PREP-COVER-001, EXEC-SECURITY-001.

Required evidence follows actual claims: Real peer interoperability, malformed/native input limits, publication, cancellation/late results, resource pressure and final physical release for each advertised mapping/profile. HTTP cleartext evidence is not HTTPS/security qualification; no hardware claim from Host tests.

Retained Property Read code/tests and historical tranches remain useful within
their recorded contracts. Their old status does not close this package under
v6. Exact successor source scope/API/state/resource changes, removals, checks and
independent review are determined from the current repository for each material
slice, not from a saved next-action list. New interaction families and Bindings
are outside this architecture migration.

## Finite publication on Host and caller-owned deployments

The [finite deployment evidence](../evidence/finite-producer-publication.md)
covers the public Host and caller-owned deployment against the following wire
and ownership cases. Use the [assessed prototype's wire cases](https://github.com/yushun1990/clinkz-wot/pull/308)
for assigned addresses, split final membership, ambiguity and unrelated
registrations. Stage two closed endpoints for one remaining exact member slot.
Serve the advertised Read at the winner's address. Recover the loser's inputs,
rebind its original socket and keep a coexisting incumbent serving. Exercise
cancellation, foreign and stale owners, and a late result held through replacement.

On caller-owned storage accept two exchanges on the same participation, finish
them out of order and retire each original reply exactly once. Time out the
first exchange and inject an isolated retryable error on its reply retirement.
Observe its timeout and separate cleanup error, keep its reply and slot, and
complete the second exchange on the wire while the gate stays open. Retry
the first retirement, check delivery evidence and reuse the released slot.
Repeat with loss of reply isolation or required ingress. Verify that the
affected publication stops accepting, its outstanding replies drain exactly
once, and an independent publication still serves. Check handler effects,
loan disposal and socket reuse. A refused offer keeps its reply and deadline.

Preserve the four regressions from the [prototype review](https://github.com/yushun1990/clinkz-wot/pull/308#pullrequestreview-6040164603). A
terminal owning-driver error stays terminal. Two Reads on one final member
fit that member's actual cleanup slots. Passive zero-work observation invokes
no configuration callback. HTTP's execution-only feature build compiles and
runs its own test targets.

Establish generic delivery failure isolation with a downstream or neutral
owner. Carry the broker and callback cases into their respective mappings.

## MQTT withdrawal and SDK qualification

Withdraw both handwritten Consumer and Producer registrations and delete
their wire runtimes before or with the first incompatible Notification SPI
change. Remove framing, packet IDs, writers and session machinery, examples,
workspace and downstream dependencies, CI entry points and active capability
claims. Preserve portable lifecycle cases in neutral or downstream tests.
The Owner accepts the MQTT gap. The handwritten cases below document the
pre-cutover fixture. Host HTTP/HTTPS remains the v1 production target.

Qualify the SDK-backed Host Binding with a real broker and independent
standard client. The SDK owns transport/TLS, frames, packet IDs, acknowledgements,
QoS, session and worker mechanics. The Binding owns Form interpretation,
compatible sharing, eligibility, command attribution, callback fencing and
the bounds at its SDK ingress. Measure observable queue admission and loss
at that boundary. Exercise leaf and described root Property/Event Forms in
both roles, sibling delivery and local release, full queues, broker loss,
late callbacks and the selected reconnect/replay policy.

On same-filter replacement, exclude data or loss while the new lease is
ineligible. Exercise legitimate delivery before the new SUBACK and buffered
traffic after the old removal. When registration attribution matters, qualify
a boundary, isolate the receiver or decline sharing. Distinguish mapped
commands from last-user housekeeping. For Producer QoS 0 exercise attributable
local send completion, zero subscribers, interrupted send, independent
healthy publication and writer release while holding the original result.
[Native contract](../spec/binding-spi.md#notification-reception-and-control) ·
[Replacement counterexample](https://github.com/yushun1990/clinkz-wot/pull/316#discussion_r4725858725)

## HTTP Producer data prerequisite

The JSON/type validator is shared in `codecs/json`; moving it out of HTTP does
not broaden its supported DataSchema subset or retire its existing regression
obligations. MQTT Property values/Event data use the same actual decoder/type service.

The existing single-route HTTP service implements the prepared type-only schema
subset from WP-200 using its actual JSON decoder and Core's value-type relation.
The source-independent native program retains the assertion. Serving requires an
actual `ProducerOutputValidator` facet, borrowed from the captured provider/program;
numeric service limits alone cannot establish it. Installation-only providers
omit this facet. Schema/encoding
failure becomes a Core validation error before native delivery and maps to HTTP
500 with JSON null. The generic shape seal remains a separate check.

Preparation refuses unimplemented schema assertions before native setup. The
former extension-only recursive schema acceptance is removed, so nested/schema
facets accepted at older revisions are not inherited as supported behavior.
The HTTP policy/compatibility revision changes with this narrower executable
contract. Core/HTTP runtime-only dependency cuts remain unchanged.

Evidence is the real-peer `producer_serving` and pure `producer_preparation`
targets, with the existing installation/funding/Consumer loop regressions. The
changed codec runs under the existing 4096-byte result limit and manual dispatch
allowance; native parser/SDK backing retains its existing Host deployment policy.
No general validation performance, constrained execution or SDK maximum is claimed.
Historical evidence keeps its original revisions and no completion state changes.

This prerequisite alone does not implement qualified publication from the v6
shared logical runtime. Complete multi-participant qualification, aggregate
admission, final endpoint/dependency revalidation and the Servient-local final-TD
commit remain required under SAFE-PUBLISH-001.

## Direct shared finite HTTP participation

`HttpFiniteBinding` implements `FiniteIngressBinding` directly over the real
nonblocking listener and shared Hyper transport. It uses none of the old
Producer installation, accept-permit, request or sealed-response ABI. The native
owner contains no authority/handler/registry. `HttpFiniteConfig` captures the
owned prepared program/schema, exact native operands, candidate and timeout;
one actual logical behavior can serve independent participants. The runtime-only
normal graph still excludes TD, Planning and Servient.

The concrete limits remain loopback/nonzero HTTP/1.1 bodyless GET, exact path/Host,
one connection/correlation, 16 headers/8192 bytes, 4096 I/O bytes per native poll
and JSON results <=4096 bytes. Readiness keeps semantic acceptance closed.
Malformed native input disposes its connection without dispatch and preserves
the listener. Request timeouts span the original input/reply. After dispatch,
reply retirement aborts the correlated connection and releases its route's busy
slot. Participation close also releases the listener lease. A started write
reports Unknown delivery on abort.
Drop disposes native owners before program/services, without network waits/tasks.
An opaque native issuer and monotonic correlation fence the original reply;
numeric Binding/instance equality cannot substitute a sibling's opportunity.

Raw output also has to fit the concrete HTTP encoding. Malformed JSON, unsupported
media/coding or a body above the native 4096-byte limit refuses before any response
is queued or written, even if the Engine's result envelope is larger. The native
mapping error closes through the retained owner and settles the original value/
effect as NotDelivered. Only an original error result maps to the fixed 500/null;
a substituted error cannot certify delivery of an original successful output.

The `finite_producer` target uses actual HTTP peers and the public Consumer, with
sources destroyed before execution, shared mutable behavior, type/Unicode/exact
integer rejection, zero/short/exact credits, failed setup/cleanup, original-result
retention and socket reuse. The old funded public root and its account/transport
regressions remain restricted independent evidence. It is not wrapped by the new
path; retiring it requires replacement of its funded execution guarantees plus
the successor final-description commit. No old API becomes successor authority.
Neither successful HTTP I/O nor required output validation is qualified TD
publication. Multi-route HTTP matching, HTTPS/security, constrained execution,
aggregate capacity and release qualification retain their separate boundaries.

## Integration priority after the Producer foothold

Whole-Thing composition and the HTTP finite/Action participants now supply
qualified publication with real I/O, within their supported envelopes.
[Open Consumer integration](WP-200-planning.md#open-consumer-integration) also has
an executable finite foothold. Further protocol work follows
[PLAN.md's capability priorities](../../PLAN.md#near-term-capability-growth-and-priority)
across both roles and Property/Action/Event, retaining ownership/publication
regressions. Choose a mapping for the capability or interoperability gap it
addresses; a convenient protocol feature is not its own roadmap priority.
HTTPS/security and other work retain their dependencies and qualification scope.

## TD-driven Consumer observation

TD-driven Property observation and Event preparation now execute through the
bounded MQTT Consumer facet. Qualified Producer Property sources publish actual
values through the same narrow native publication lifecycle as Event data, with
explicit family discrimination. The mapping follows MQTT observe/unobserve
SUBSCRIBE/UNSUBSCRIBE guidance for non-retained QoS 0; establishment neither
performs a Read nor invents an initial value. The
[real broker tests](../../protocol-bindings/protocols/mqtt/tests/property_observation.rs)
exercise both Engine roles, validation, independent stop, cancellation,
replacement, failure, capacity and final physical cleanup. Current loss policy
reports drops or terminates and makes no coalescing/replay guarantee.
The [MQTT README](../../protocol-bindings/protocols/mqtt/README.md) owns exact limits.
HTTP streaming remains an optional additional mapping; this does not qualify
that unimplemented path, broad security/schema support or a production profile.

### Optional HTTP SSE mapping

HTTP SSE is one candidate for Consumer Property observation, not the prescribed
next slice or a dependency of other Affordance families. The concrete scope below
applies if this mapping is selected against the roadmap's remaining gaps.

The existing [HTTP compiler](../../protocol-bindings/protocols/http/src/compiler.rs)
accepts finite `ReadProperty`/`WriteProperty` without a subprotocol. Its
[transport](../../protocol-bindings/protocols/http/src/transport.rs) validates a
bounded JSON response and collects it to EOF. Reuse suitable HTTP/Hyper I/O
mechanics, not that finite body collector or its total-response wire cap as the
stream model. The Binding needs bounded streaming framing/decoding and retained
native progress/retirement; the Engine keeps logical delivery and visible loss.

Executable evidence for this mapping when selected:

- Consume a TD, select the actual registered observation capability, retain
  resolved URL/method/subprotocol, schema/media/security facts and stop mapping,
  then destroy the source before opening a real loopback TCP stream. Unsupported
  Forms remain explicit; ordinary HTTP reads still run through the same common
  selection path. No hard-coded program bypasses TD preparation.
- Deliver multiple validated Property values while the connection remains open,
  including fragmented UTF-8/lines, multiline data, comments, malformed/oversize
  input and incomplete EOF. Check SSE wire `text/event-stream` separately from
  the supported data encoding/Property schema. Start with a declared cleartext
  NoSec/type-only subset; reject unsupported selected schemas/security before
  effects. Establishment fabricates no initial value and performs no hidden read.
- Bound per-poll work, frame and line backing, and any ingress buffering at its
  owner without a lifetime byte cap on a valid continuing stream. Exercise slow consumers, visible
  loss/termination, real peer failure, stop before/after establishment, late data,
  policy/replacement races and lost owners. Retire the original socket/parser
  and release accounts; two live observations demonstrate independent stop.
- Interpret explicit `UnobserveProperty` support or a documented native implicit
  removal mapping; do not invent DELETE from an observe URL. Report local release
  separately from remote cancellation certainty. SSE has no application
  dataResponse; retain the general Event response/cardinality regressions.

Standards basis: [TD 1.1 Recommendation, PropertyAffordance](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#propertyaffordance)
defines observation semantics without guaranteeing an initial value. The
[HTTP Binding draft's SSE example](https://w3c.github.io/wot-binding-templates/bindings/protocols/http/index.html)
is mapping guidance, not a Recommendation or an Engine SPI. Use the
[HTML event-stream parsing rules](https://html.spec.whatwg.org/multipage/server-sent-events.html#parsing-an-event-stream)
for the concrete framing. Record the supported mapping and limits with its code;
do not claim browser EventSource or WoT Profile conformance from this subset.

Redirects, reconnect/replay/Last-Event-ID policy, TLS/authentication, broader
DataSchema, Event subscribe/response, Producer notifications, broker-native
sharing and constrained execution are outside this proposed SSE subset; their
roadmap priority is independent of it. The proposed mapping terminates
observably on disconnect and follows no redirects; it does not promise replay or
remote receipt. These are concrete Binding limits, not new Consumer SPI rules.

## Joined HTTP finite participant

`HttpFiniteProducer` is the optional preparation facet for `HttpFiniteBinding`.
It constructs the direct native configuration with the actual pure HTTP compiler
and rechecks the exact mapping and actual `bound_address` after closed setup.
Its normal runtime graph retains no TD, Planning or Servient dependency.
HTTP protocol vocabulary, GET/path/Host matching, native correlation/reply,
JSON/type checking and physical retirement remain in the Binding.

The restricted single-read facade retains one Property/Form. Whole-Thing
composition additionally supports independently prepared Read/Write mappings
on a shared HTTP listener, with endpoint NoSec, JSON and the existing type-only
schema subset. GET returns primary 200 with a value; PUT requires validated
input and reports empty terminal 204 only after handler success. Supplied
nonzero loopback endpoints must match the immutable listen operands. Native
readiness is not publication: closed setup accepts/parses no stream and buffers
only the OS-owned bounded listen backlog requested at 128; backlog saturation
may wait/refuse peers. No native callback receives behavior/dispatch power.
Publication occurs solely at WP-400's final local commit after complete
requalification. Port-0 TD rewriting is refused, not silently substituted.

The public `serve_property` example now uses this joined path. Real raw peers
and the public Consumer in `joined_producer` test final TD truth, original result
and delivery, before/after-publication cancellation, occupied-port failure,
dependency loss, replacement, partial-write uncertainty and retained cleanup.
The original raw HTTP and legacy installer tests continue to test their own
ownership/resource/framing contracts; their prior acceptance does not transfer.
Producer native response delivery does not prove remote receipt. The
[Property Write target](../../protocol-bindings/protocols/http/tests/property_write.rs)
adds Engine-to-Engine and independent-peer evidence for shared Read/Write,
complete advertisement, input/authority refusals, uncertain effects, replacement,
late results, bounded retained owners and final socket/account release.
The [HTTP README](../../protocol-bindings/protocols/http/README.md#composed-property-readwrite)
owns the exact supported mapping. TLS, authentication, general schemas,
constrained/automatic execution and production resource/performance qualification
remain open; no family, package, milestone or architecture gate is closed.

## TD-driven Producer Event emission

The bounded Host [MQTT Event mapping](../../protocol-bindings/protocols/mqtt/README.md)
adds pure operation preparation, actual startup-registration pairing, closed
native installation and complete final TD qualification to the distinct
Producer Event emission capability. It captures actual JSON/type and NoSec
services and native publication identities before the local commit. Every
advertised Event operation/Form is supported or publication refuses; control
schemas, dataResponse and required response branches are not silently dropped.

MQTT is selected for native broker matching/distribution: one application Event
publication reaches zero or many independent subscribers without Engine fan-out.
One application-owned native service can share a connection across Things;
logical close preserves siblings and pending work pins physical resources.
The shared JSON validator is extracted from HTTP without broadening its subset.
This is basic executable capability evidence, not WP-600 production closure or
a change to the selected Host HTTP/HTTPS release direction.

`cargo test --locked -p clinkz-wot-binding-mqtt --features broker-tests` starts
real Mosquitto peers and exercises actual delivery, native unsubscribe, NoSec/
data refusal, actual service capture/substitution, prepublication fencing,
slot/account saturation, cancellation/deadline, replacement, partial-write
uncertainty, late success, broker failure and final socket/account release.
Default qualification tests need no broker; execution-only compilation retains
no Planning/TD dependency. The runnable `emit_event` example uses the same
qualified public composition.

The broker receives a sibling's packet while the first Thing retains its
result. During a replacement's partial write, both original emissions can be
disposed while the replacement keeps the writer. An independent connection
also completes a packet after interruption fences the shared connection.
[Producer Event broker tests](../../protocol-bindings/protocols/mqtt/tests/producer_events.rs)

The [Consumer MQTT integration](../../protocol-bindings/protocols/mqtt/tests/consumer_events.rs)
now joins this Producer through TD-selected subscription establishment, actual
captured validation/access services, per-item validation, independent logical
cursors/permission, stop/unsubscribe and final socket/account release. The
typed registry uses the open notification facet and owns source-independent
definitions. Native topic refcounts, distribution, bounded queues and original
control frames remain in MQTT. Focused real-broker cases cover replacement,
authorization, invalid data, loss/overflow, retained data, cancellation, partial
controls, broker failure and Drop cleanup; pure qualification tests cover
unsupported semantics, ambiguity/selectors and actual registration/service pairing.
The [MQTT README](../../protocol-bindings/protocols/mqtt/README.md) owns concrete
scope and policies, including retained-data loss and the absence of replay.
Broader schema/security, TLS, QoS 1/2, reconnect, Event responses with real native
cardinality, separate control Forms, other notification collections and constrained execution remain
outside this slice. No package, architecture gate or milestone closes here.

## TD-driven continuing Consumer Actions

`HttpActionConsumer` is the Consumer counterpart of the existing qualified
`HttpActionRuntime` POST/GET/DELETE mapping. The shared pure native lowering
checks each operation's described method, response, URI-variable and security
subset. Planning prepares common structured input/output meaning and captures
the independently selected operations and actual services; the execution-only
facet consumes no TD/compiler. The native
token survives exchange/socket disposal and is expanded only in selected control
Forms, under fresh actual-destination authorization. A wire Location cannot select
or redirect a control.

The [Action Consumer target](../../protocol-bindings/protocols/http/tests/action_consumer.rs)
joins actual Engine roles and covers pending/completed and cancellation paths,
unsupported/missing mappings, input/output validation, uncertain cancel reply,
resource pressure, policy/service loss, deadlines, abandonment, both role
replacements, malformed/fragmented native replies and complete final socket/account
release. Existing Producer and synchronous Consumer tests retain their scopes.
The [HTTP README](../../protocol-bindings/protocols/http/README.md#td-driven-continuing-consumer-actions)
owns concrete limits, explicit preparation allowance and supported wire outcomes.
Structured nested input/output, integer bounds and string lengths now execute
through the shared schema/JSON contract; native probes no longer rebuild Consumer
schemas. Producer clones/validators share immutable backing, complete final-TD
checks compare retained constraints, and variable definition/support-probe costs
are included. Root status preparation and MQTT collection mappings retain their
separately declared narrower scope.
No general HTTP Action interoperability, TLS, arbitrary DataSchema/security,
constrained/automatic progress or remote effect certainty is claimed.

## TD-driven HTTP Property collection reads

The joined Consumer and Producer support the bounded root GET/200 JSON mapping
defined by the [HTTP README](../../protocol-bindings/protocols/http/README.md#thing-root-readallproperties).
Real [collection execution tests](../../protocol-bindings/protocols/http/tests/read_all_properties.rs)
join multiple Properties in one native request and exercise adversarial native
responses independently of the Producer. Existing Property/Action/Event paths
retain their own evidence and narrower qualification claims.

ReadMultipleProperties uses one explicitly described HTTP POST, TD's default JSON
name-array request and an exact selected-map primary 200 response. The
[HTTP selected-read contract](../../protocol-bindings/protocols/http/README.md#thing-root-readmultipleproperties)
owns the supported wire mapping and bounds. The
[selected-read tests](../../protocol-bindings/protocols/http/tests/read_multiple_properties.rs)
join Engine Consumer/Producer and independent malformed/partial peers. The claim
is Host/manual, JSON/type-only and endpoint-NoSec; URI templates, GET query
selection, general security/schema support and production qualification remain open.

WriteAllProperties joins Consumer and completely qualified Producer with one
root HTTP PUT and strictly empty 204 response checked through EOF, as specified
by the [HTTP all-write contract](../../protocol-bindings/protocols/http/README.md#thing-root-writeallproperties).
The [real HTTP tests](../../protocol-bindings/protocols/http/tests/write_all_properties.rs)
cover complete input, partial application failures and ambiguous independent
peers without retry, atomicity or rollback claims.

WriteMultipleProperties joins both TD-driven roles through one HTTP PUT/204
interaction using caller-selected writable values. Exact mapping, source status,
unsupported responses and limits belong to the
[HTTP selected-write contract](../../protocol-bindings/protocols/http/README.md#thing-root-writemultipleproperties).
The [real HTTP tests](../../protocol-bindings/protocols/http/tests/write_multiple_properties.rs)
cover independently schema-validated subsets, member permission, actual partial
application, malformed peers and lifecycle/resource refusal and release. HTTP
provides no per-member or atomicity report; a separate test-native datagram
fixture challenges the shared SPI with richer evidence without extending HTTP's
production qualification.

## TD-driven MQTT Property collection observation

Both TD-driven roles now execute ObserveAllProperties/UnobserveAllProperties
through the [declared MQTT mapping](../../protocol-bindings/protocols/mqtt/README.md#thing-root-property-observation).
[Qualification](../../protocol-bindings/protocols/mqtt/tests/collection_qualification.rs)
and [real Mosquitto evidence](../../protocol-bindings/protocols/mqtt/tests/observe_all_properties.rs)
cover a combined root Form and complete future-only named maps, with no hidden
per-Property lowering. The MQTT guidance does not define an observe-all default;
this concrete mapping supplies the native policy. Deltas, wildcard extraction,
atomic snapshots, fleet scaling and general production/profile qualification
remain outside this evidence.

Both roles also execute SubscribeAllEvents/UnsubscribeAllEvents over the
[explicit MQTT wildcard mapping](../../protocol-bindings/protocols/mqtt/README.md#thing-root-event-subscription).
[Qualification](../../protocol-bindings/protocols/mqtt/tests/event_collection_qualification.rs)
and [real broker tests](../../protocol-bindings/protocols/mqtt/tests/subscribe_all_events.rs)
retain native topic-to-Event attribution, independent data schemas and logical
subscriptions, mapped stop uncertainty and final release. QoS 0 supplies no
application dataResponse. This mapping explicitly refuses unsupported member
controls/responses, overlap, name encodings and general delivery guarantees.

This scoped capability changes no work-package dependencies, gate, milestone or production qualification
status.

## TD-driven HTTP QueryAllActions

The [declared HTTP mapping](../../protocol-bindings/protocols/http/README.md#thing-root-action-status-query)
uses one explicit GET/200 and draft-derived Action-name/status arrays, with
actual Consumer status validation and complete qualified Producer inventory.
[Real HTTP evidence](../../protocol-bindings/protocols/http/tests/query_all_actions.rs)
includes independent malformed/lost native responses, two Action definitions and
concurrent instances, permissions, full advertisement, original late results,
replacement, capacity, blocked cleanup and final release. HTTP Profile draft
status guidance is not Recommendation authority or full profile conformance.
Distributed aggregation, complete history, optional status metadata, broader
schema/security, HTTPS, constrained execution and production qualification remain
outside this bounded Host/manual increment; no package or milestone closes.

## Finite TD Security / HTTPS increment

The selected Basic/header Property Read/Write capability and its boundary corrections,
qualification, negative network evidence, ownership and remaining unsupported
roles/profiles are recorded in [the security evidence](../evidence/td-security-https.md).
The applicable preparation, Core and Binding contracts remain authoritative;
this increment grants no broad scheme/composition or production-profile acceptance.

## Finite HTTP exchange occupancy

Multi-instance execution exposes a coupling between retained result consumption
and an already retired connection. The concrete HTTP policy now releases its one
native occupancy lease after connection/driver retirement, while original result,
service and account owners remain retained. Old result/cancellation destruction
cannot release a successor's lease. The [investigation and alternatives](../../workspace/0114-multi-instance-native-occupancy.md)
and [real-I/O regressions](../../protocol-bindings/protocols/http/tests/support/native_occupancy.rs)
scope this correction. It raises no capacity, introduces no pool/scheduler and
changes no work-package dependency or qualification status.

## Structured Notification execution

The real MQTT leaf Property/Event path now executes the shared bounded structured
JSON subset through completely qualified Producers and TD-selected Consumers.
[Notification evidence](../evidence/structured-dataschema.md#notification-execution)
records nested validation, independent adversarial ingress, original ownership,
sharing and cleanup. MQTT collection mappings remain type-only and unsupported
Event controls/responses still refuse the complete description; native ACKs grant
no application response capability.

## Dynamic HTTP Property interactions

HTTP demonstrates the shared variable/execution boundary with changing native
ports/paths/queries, verified TLS and exact credential audiences. The
[profile and evidence](../evidence/uri-variables.md) retain refusal of unsupported
Producer mappings, operation families and portable dynamic I/O. This changes no
dependency, qualification, package, gate or milestone status.

## TD-described finite responses

The [HTTP finite response profile](../../protocol-bindings/protocols/http/README.md#td-described-finite-response-alternatives) supplies the bounded real-I/O participant documented in [response evidence](../evidence/td-responses.md).
No package, gate or milestone acceptance follows from this increment.

## HTTP definition compilation (0081)

The [Binding dependency/operand contract](../spec/binding-spi.md#explicit-http-definition-compilation)
is implemented by optional `HttpDefinitionCompiler` and opaque
`HttpRequestDefinition` / `HttpBoundRequest`. The existing HTTP lowering remains
the one instruction compiler; explicit supplied definitions skip it after exact
normalized-input comparison and concrete destination qualification. The same
input extraction feeds fresh lowering, eliminating the separate dependency
visitor; owned input descendants are sized to actual content. Runtime-only HTTP
recognizes the bound artifact and retains its existing per-call inline program,
I/O/occupancy and cleanup contracts. The private-policy identity is revised to
include this interpretation; ordinary endpoint-specialized and restricted inline
preparation remain supported choices.

[Evidence](../evidence/consumer-execution-reuse.md#explicit-http-definition-compilation)
separates K lowerings from N checked bindings, includes an independent-compilation
control and real HTTP/TLS execution, and records original-account/final-result
retention, mismatch/refusal/rollback and limitations. Source scope is
`src/definition.rs`, `src/definition/preparation.rs`, native artifact resolution
in `src/lib.rs`, and the definition/HTTPS tests. No Binding dependencies are added
to Engine modules, and no native execution owner or per-Thing Runtime is required.
This increment does not close WP-600 or qualify all protocol/profile families.

## Reusable HTTP Producer preparation

The [explicit HTTP Producer definition path](../spec/binding-spi.md#reusable-http-producer-instructions)
qualifies reusable response/validation instructions for NoSec Property Read,
then checks and binds fresh native route operands through `ProducerCapability`.
The source-free runtime consumes these instructions without a compiler or TD.
[Evidence](../evidence/producer-preparation-reuse.md) includes actual avoided
lowering, distinct HTTP publications/behavior/permissions, complete final-TD
refusal, native collisions, publication failure isolation and final original-bank
and socket release. Existing specialized Write/collection/HTTPS and continuing
Action/MQTT paths retain their separate scopes; no broad reuse, production,
package, milestone or independent acceptance follows.

## Independent HTTP publications on shared native infrastructure

`HttpFiniteListener` supplies optional compatible native route leases to existing
finite participants. [The Binding contract](../spec/binding-spi.md#independent-http-listener-participation)
owns its route collision, buffering, timeout and last-participation release policy;
the Engine SPI and per-description qualification/publication contracts are unchanged.
[Real NoSec Read evidence](../evidence/producer-shared-http-listener.md) covers
independent publication, replacement, original accepted work, pressure and final
release on one listener. This changes no dependency, admission, gate or milestone
status; shared HTTPS/Actions, mixed families and production scope remain open.

WP-400's [optional finite work capacity](../evidence/producer-finite-capacity.md)
uses this unchanged native listener/driver to separate publication, active work
and retained outcomes. It adds no HTTP concurrency or protocol-mapping contract.
