# WP-200 — Optional preparation — v6.0

## Target and dependency

The target is strict whole-interface admission and independent Preparation
against the specified execution target. A source-free deployment checks actual
facility and operand conditions that remain open. Materialization may be
incremental once support is established. [Preparation contracts](../spec/planning.md)

Exact package dependencies belong to [index.toml](index.toml). Runtime and optional
preparation are distinct: dynamic preparation integration needs WP-200, while
execution-only composition does not. Package completion is not a blanket start
barrier; exact available predecessors and affected authority must support the
chosen slice under ADR-0013. No new runtime tranche is admitted by this migration.

## Authority and completion

Applicable requirements: PREP-ADMIT-001, PREP-ISOLATION-001, PREP-SELECT-001, PREP-DEFER-001, PREP-REUSE-001, PREP-COVER-001.

Required evidence follows actual claims: Downstream compiler/executor pairing without whitelists; source destruction before execution; pure construction capacity/cancellation/rollback; selected support and qualification/materialization consistency. Existing Copy/eager tests remain adapter regressions.

Retained Property Read code/tests and historical tranches remain useful within
their recorded contracts. Their old status does not close this package under
v6. Exact successor source scope/API/state/resource changes, removals, checks and
independent review are determined from the current repository for each material
slice, not from a saved next-action list. New interaction families and Bindings
are outside this architecture migration.

## Final membership and preparation work

Exercise the different sources of final facts. A Binding-generated Form can
use the same checked native route and public addressing as its matcher. For an
authored Form, a late assigned address or a real competing owner, check the
affected dependencies. A shortage unwinds the candidate. A source-free worker
checks the actual deployment against its prepared domain.

For ordinary consumption, a readable Property and an unrealizable described
Event must refuse together. A TD with two alternative Forms for that Property
can succeed with one usable Form if the whole interface is covered. Independent
preparation of a continuing Action must account for a control on the original
job even when its target comes from the Invoke reply. These cases distinguish
the target from the earlier per-operation fixtures.

## Type-only schema prerequisite

The Host-only `type_schema::prepare_type_schema` prepares the optional type
assertion from TD-resolved `SchemaView` facts into Core-owned fixed-size
`TypeSchema`. It refuses
const/enum/composition, nested properties/items, required/range/multiple/length,
pattern/format/content and unknown extension assertions; this is a supported
subset rather than a promise to validate arbitrary DataSchema. Metadata, default,
unit and read/write annotations impose no value assertion. Missing type is
unconstrained only when no unsupported assertions remain.

The HTTP Producer captures this result with native operands. The actual executor
performs the corresponding codec/validation check before success sealing. The
preparation pair requires an actual validation-service facet for a serving
provider; a numeric response policy is insufficient. The
extension-only `supported_schema` predicate is removed. Complete final-TD
participation/behavior/readiness qualification remains distinct from the existing
single-Property `Covered` shape marker and `PreparedProducer` adapter.

## Joined v6 preparation boundary

The joined Producer and open Consumer paths supply composition footholds for
[the roadmap](../../PLAN.md#engineering-priorities-and-dependencies).
Neither path generalizes the Copy/atomic Property Read adapter into the v6
compiler contract. A Producer's
selected mapping must capture the *actual* Binding/configuration and executable
codec/schema/security services, carry independent owned facts after source TD
destruction, and qualify every retained final Form/effective operation before
Serving. Final endpoint facts discovered during closed native setup require
revalidation; optional deferred pure materialization cannot defer detection of
deterministic Unsupported. Explicitly reduced TDs need complete requalification.

Relocate runtime output/reclaim ownership out of Planning-dependent Servient
adapters when constructing the execution-only composition. Keep pure
preparation and live instance/physical infrastructure ownership independent;
consider checked definition reuse only with proved compatibility. The
type-only HTTP schema path is valid evidence for exactly its supported subset,
not general DataSchema acceptance. Test the first composed path rather than
introduce a universal artifact/cache/program type or a preparatory gate.

## Open Consumer integration

The following package records document particular implementations and their
regression evidence. The finite selector historically admitted individual
operations, and the continuing Action fixture used explicit control Forms.
These cases exercise compiler, execution and custody mechanics. The target
contract for successful ordinary consumption is PREP-ADMIT-001.

## Implemented open finite Consumer slice

`open_consumer::ConsumerRegistry` admits compiler and static data/security
profiles independently of live execution. `ConsumerCompiler` keeps its Work,
configuration and actual Layout contract for owned incremental authoring.
`BindingCompilerInput::operation_input` lends Form/operation facts. The output
is immutable WoT meaning and a native program with their preparation backing.

`ConsumerExecutionRegistry` attaches actual executor, codec, validation and
access owners without source data or a compiler. Installation captures native,
data and security revisions. Live Servient calls separately reserve work,
authorize the actual destination and original instance, and obtain credentials.
Explicit retained service imports preserve original funding across registries.
A single prepared definition can attach to multiple native registrations with
independent authority and capacity. See the [finite preparation evidence](../evidence/independent-finite-preparation.md)
and [Planning contract](../spec/planning.md#independent-preparation-and-execution).

The standalone [downstream crate](../../tools/architecture-fixtures/open-consumer/README.md)
is outside workspace membership and supplies its own real datagram finite
Binding, variable owned request program/destructor, incremental compiler and
integer codec/access service. One application selects and executes both it and
HTTP after dropping the source/compiler owners. It covers actual pairing,
unsupported operations/alternatives, ambiguity, selectors, anonymous TDs, short
credit, allocation/capacity refusal, compilation failure/cancellation, original
results/accounts, replacement, validation/service loss, cleanup and final release.
It replaces the old owned-compiler admission-rejection demonstration with successful
composed real execution. Commands and exact author results belong to the PR;
this does not grant independent acceptance or package/milestone closure.

The Host finite path bounds preparation targets and execution registrations to
32 each, reported Form/operations and required operations to 128, and concurrent
logical slots to 32.
An early return aborts any incomplete job. The evidence covers supported finite
operations, including the structured schemas, response alternatives and HTTPS
security forms registered below.

## Consumer operation composition

Confirmed defects and alternatives are recorded in
[0095](../../workspace/0095-consumer-operation-and-instance-composition.md).
The shared registry now selects exact affordance kind/name/operation coordinates;
it prepares Property Read/Write and explicitly synchronous Action invocation using the
same owned compiler/actual service boundary. Same-named Properties and Actions
remain independent. Required input and output schemas are captured separately;
missing roles prohibit data, and each present schema must fit the supported
shared type-only subset. Binding operation metadata only narrows eligibility.
Read/Write on one Property retain separate definitions, Forms and schema roles.
ReadOnly/writeOnly declarations and explicit operation applicability constrain
selection before native preparation. Consumer unsupported alternatives remain
visible; whole-TD Producer qualification never drops an unsupported Write.

The independent downstream Binding executes these finite interactions over real datagrams
after TD/compiler destruction, including warm calls, rejected/unpaid inputs,
empty Action roles, policy/replacement/cancellation and retained late results.
The finite facet keeps continuing/unspecified Action synchronicity, control operations, collections,
additional/different response formats and unsupported schema/security assertions
remain explicit unsupported alternatives. This is not a universal finite model
for every WoT operation or complete Action support. Notification preparation uses
the notification facet described in the
[Planning contract](../spec/planning.md#the-contract-of-ordinary-consumption).

The existing registry/erasure is retained because the owned compiler is usable;
its Property-shaped keys, requests and validator contract are replaced rather
than repeated for each family. A general schema IR, security verifier framework,
first-use cache or protocol-specific stream adds no necessary functionality to
this composition proof and is not introduced.

The [continuing Action preparation](https://github.com/yushun1990/clinkz-wot/blob/e38521a7fd1c7b4ef3707abcbe0315c12d584ad1/docs/spec/planning.md#continuing-consumer-action-preparation)
adds an operation-scoped reusable definition through `ConsumerActionRegistry`.
It selects the first complete Invoke/Query/Cancel combination through the
registered Bindings under one effective configuration. Preparation uses supplied
static capabilities and retains the selected native programs and shared Action
meaning. Each described control needs a compatible program. A shared bounded
schema pair serves Invoke input and completed output, and Query completed
output. Cancel uses its native acknowledgement role. Installation checks
the actual executors and executable services, including continuation transfer.
Compatible installations of an endpoint-specialized definition reuse its TD
admission, schema construction and native lowering.
[Action evidence](../evidence/consumer-action-composition.md)

## Implemented finite join

`finite_producer::qualify_property_read` decodes the exact bounded retained TD,
performs TD Basic admission, complete `ValidatedProducerCursor` coverage through
`ProducerPropertyReadAdmission`, then lends resolved meaning to the actual
`FiniteProducerCompiler`. The open compiler constructs the concrete native
Binding and independent passive configuration snapshot; its final check sees
that same Binding after closed setup. Runtime types still belong to the Binding.
There is no `ProducerExecutor`, legacy installer or compatibility adapter in
this join. Source/semantic loans die before native progress.

The first scope is one Property, one Form, exactly effective `readproperty`, one
actual behavior, at most 16 KiB retained JSON and 256-byte property names.
Unsupported root Forms, siblings, operations, mapping, schema, security and
lifecycle declarations refuse the entire input. An explicit final reduced
description would have to run the same complete process. This implementation
charged work before JSON decoding, TD steps and lowering, and could retry pure
qualification on fresh credit. Warm Serving never reinterprets the TD. In the
successor a runnable yield preserves the job and exhaustion ends it. Acquire
qualification scratch when the final TD is known or use actual slots already
held under an advance promise.

The whole-Thing selector's owned definitions can also be handed to the managed
composition owner in [WP-400](WP-400-servient.md#owned-composed-host-producer).
Pure caller construction/compilation stays separate from runtime ownership
handoff. Check the exact staged TD, actual registration set and complete
behavior/mapping set after closed native setup and before publication. Planning returns the observations establishing unique
coverage. Closed installation uses them at the Servient publication decision.

`check_final_thing` shares the bounded common TD walk with construction but
compares the existing owned definitions in place. It never reconstructs a full
`PreparedThing` beside the original. Each selected provider performs its actual
complete `check_final`; every other candidate runs `supports` to detect new
ambiguity under the same matching/error contract as `prepare`. Original operation
coordinates, selected registration identity, complete final operation count and
behavior coverage remain checked. The HTTP participant compares borrowed input with original instructions; the
test-only UDP participant reuses its pure mapping logic without boxing another definition.
An incomplete walk cannot certify support.

The earlier managed path estimated the largest sequential callback using
`final_check_temporary_bytes`. Replace that declaration with usable scratch for
the TD walk and the callback that actually runs. A failed acquisition rolls
back the closed candidate. A promised advance reserve supplies the overlap.

The notification registry also selects an observable Property's Form and
captures its own value schema, actual Binding/configuration and data/access
services. Its PropertyValue schema variant cannot become an Event data/control
role. The downstream fixture implements this public facet in an external Cargo
crate. [Downstream Property observation](../../tools/architecture-fixtures/open-consumer/tests/support/composition.rs)

## Thing-root Property collection reads

The root semantic loan now supplies Property schemas with their local contexts.
The open Consumer selects an actual root Form and captures an owned combined
readable-member schema with actual services. Whole-Thing Producer preparation and
final comparison include the root operation, every retained Property Form and
original member meaning. See the [Planning contract](../spec/interaction-core.md#described-collections).

ReadMultipleProperties shares the bounded readable-schema loan and independently
paid temporary/retained schemas. Preparation captures an actual root Form and
request/result services; invocation supplies a separate bounded selection and
performs encoding. Complete final qualification compares the original eligible
member meaning. The [selected-read tests](../../protocol-bindings/protocols/http/tests/read_multiple_properties.rs)
exercise static refusal, actual services, source destruction and cleanup credit.

WriteAllProperties adds an independently derived writable **input** schema and
actual map validation support to the same finite preparation, without selection
encoding or an output map. Member eligibility, work and separate schema cleanup
are covered by the [collection-write tests](../../protocol-bindings/protocols/http/tests/write_all_properties.rs).

WriteMultipleProperties prepares the complete writable eligibility and explicitly
qualifies selected-map validation. Invocation derives its own set only after all
supplied values validate; no selected-read encoder or individual Property mapping
substitutes for that facet. Final qualification compares original member meaning.
The [selected-write tests](../../protocol-bindings/protocols/http/tests/write_multiple_properties.rs)
exercise these boundaries and the existing prepaid schema cleanup.

## Notification setup and control qualification

Exercise a callback address supplied at setup and a separately described
control Form whose URI variable comes from the validated Thing-issued result.
Reject a substituted caller ID. Qualify the mapping's offered guarantees and
the root or leaf role schemas. Check the actual control destination and
credential audience at dispatch. A fixed-endpoint mapping with private
correlation can still qualify its own controls.
[Notification preparation](../spec/planning.md#the-contract-of-ordinary-consumption)

## Thing-root notification preparation

ObserveAllProperties selects an explicit collection kind and root Form, retaining
the shared TD-readable member schemas and actual map/access services. The
[Planning contract](../spec/planning.md#the-contract-of-ordinary-consumption)
owns its preparation and funding semantics.

SubscribeAllEvents additionally retains an Event-name table with four separate
roles, using the operation-scoped shared TD closure and actual scalar validators.
The downstream fixture checks member roles, available services and root Form
selection. [Downstream Event collections](../../tools/architecture-fixtures/open-consumer/tests/notification.rs)

This scoped capability changes no work-package dependencies, gate, milestone or production qualification
status.

## Root Action status preparation

The finite Consumer now admits QueryAllActions with named Action output roles and
an explicitly supported actual status validator. Producer composition captures a
Thing/root query route in the same qualified Action route set as leaf controls.
[Planning](../spec/planning.md#reuse-and-final-producer-coverage) owns exact
selection/final-qualification rules; [TD](../spec/td.md) owns the bounded root loan.
The [HTTP integration](../../protocol-bindings/protocols/http/tests/query_all_actions.rs)
covers source destruction, unsupported output/mapping/service assertions, missing
root behavior, incomplete native inventory and changed final description/services.
No new dependency, gate or package acceptance is introduced.


QueryAllActions Consumer qualification additionally checks every resolved response
predicate, including extension vocabulary outside HTTP. The earlier per-operation response-envelope regression left the root
unselected while preparing another leaf. A complete Thing with that unsupported
root now fails the target admission contract. The supported response semantics remain Binding-owned; this is not
a mandatory-extension vocabulary or another selection mechanism.

## Executable reusable structured data

The bounded [prepared DataSchema contract](../spec/interaction-core.md) now
covers nested object properties/required names, integer boundaries and Unicode
string lengths for the real HTTP finite slice. Core owns the alloc-only
constraint model/evaluator; TD supplies common facts, Planning owns pure
construction/borrowed compatibility, and codecs lend actual encoded values.
TypeSchema is replaced directly; data-service schema inputs borrow PreparedSchema.
Property Read/Write and ReadAllProperties demonstrate constraint reuse across
independent Consumers, while fully qualified Producers validate input before
behavior and declared output before delivery. Dynamic storage/destruction and
actual validator qualification remain funded. Whole-TD normalization reuse,
native retargeting, richer schema assertions, non-JSON interoperability,
continuing-family reuse and a portable Engine runtime remain unproven. Detailed
executable scope is in [structured schema evidence](../evidence/structured-dataschema.md).
No package, architecture gate or milestone acceptance is claimed.

## Finite TD Security / HTTPS increment

The selected Basic/header Property Read/Write capability and its boundary corrections,
qualification, negative network evidence, ownership and remaining unsupported
roles/profiles are recorded in [the security evidence](../evidence/td-security-https.md).
The applicable preparation, Core and Binding contracts remain authoritative;
this increment grants no broad scheme/composition or production-profile acceptance.

## Structured Notification execution

Notification preparation now uses the same bounded structured normalizer and
borrowed census for leaf values, all four Event roles and collection members.
Native Consumer callbacks borrow the original schemas; variable backing and
disposal remain funded through the selected definition. The downstream cases
exercise the separate Event data, control and response roles.
[Structured data](../evidence/structured-dataschema.md#notification-execution)
Actual collection/control/security support still qualifies independently.


## Security composition correction

The existing EXEC-SECURITY-001 / PREP-SELECT/COVER/REUSE-001 scope now replaces
singleton requirements with bounded effective composition, exact Consumer branch
selection and complete Producer security qualification. HTTP finite Read/Write
executes independently paired Basic/API-key services, conjunctions and distinguishable
alternatives. Domain specifications own meaning and the Binding owns placement,
identity composition and operation limits. [Scoped evidence and superseded
assumptions](../evidence/security-composition.md) identify the supported subset,
revocation/ownership obligations and remaining work. No package/milestone,
production-security or additional Embedded acceptance is claimed.

## URI-variable preparation

Complete effective declaration/schema qualification, reference requirements,
source-independent content reuse and actual native eligibility are admitted for
the [bounded Property increment](../evidence/uri-variables.md). Static and dynamic
destination permission have distinct timing; final Producer qualification remains
complete. Dependencies and package/gate/milestone status do not change.

## TD-described finite responses

Selected Consumer and complete final Producer response qualification, exact reuse comparison and funded preparation are demonstrated in [response evidence](../evidence/td-responses.md).
No package, gate or milestone acceptance follows from this increment.

## Explicit definition compilation and checked instance binding (0081)

The [HTTP increment](../evidence/consumer-execution-reuse.md#explicit-http-definition-compilation)
uses the existing owned `ConsumerCompiler`, generic erasure and
`ConsumerRegistry` admission. Planning jobs remain bounded native preparation;
the selected concrete capability distinguishes lowering from dependency checking
and instance specialization. No common compiled-program type, reuse lookup table,
new resource schema, TD interpretation or Servient owner is introduced.
PREP-REUSE-001 now explicitly distinguishes skipped compilation from semantic
sharing and interning. The Binding contract owns one typed native-input extraction and equality;
the normal common/schema/security/service qualification remains mandatory.

Affected source is HTTP's definition/preparation and native artifact resolution,
its compiler/input representation, and shared response extraction/packing.
In that increment each mapping reserved global live, artifact and cleanup
capacity for its cursor, output, temporary storage, rollback and references.
The successor bounds those acquisitions at their owners and retains any
shared deployment quota through its specified release point. Existing inline
output and closed aggregate layouts are unchanged. The owned callback's temporary
bound includes the published security-extraction envelope and bounded normalized
vectors; this is separate from retained input capacity. Validate the HTTP definition
and HTTPS reuse fixtures, full affected HTTP regressions, runtime-only HTTP build,
Planning/finite tests and authority projections. No execution coordinator or
runtime-safety change is admitted here. Package/gate/milestone status is unchanged;
independent acceptance reconstructs the exact PR diff and executable evidence.

## Notification mapping reuse and service ownership

The notification registry's raw startup adoption and explicit retained-owner import now
fund shared actual data/access services once. Each selected mapping captures its
original data/media/native-support declarations and checks callback changes;
definition funding covers its own program/schema/record costs. The source-free
mapping can be bound to independent Consumer policies/accounts without repeating
invariant preparation. Endpoints and native registration remain specialized;
changing a TD or endpoint requires appropriate new qualification. This supplies
the notification F2/F3 handoff correction, not the continuing Action correction.
The [Planning contract](../spec/planning.md#the-contract-of-ordinary-consumption)
owns exact preparation scope, and
[notification evidence](../evidence/consumer-notification-composition.md) scopes
executable claims. No new admission gate or package closure is introduced.

A single preparation now selects an Event across independently typed native
registrations. The external fixture exercises competing providers, Form
preference, configuration changes and independent retirement over two transports.
[Heterogeneous Event evidence](../evidence/consumer-notification-composition.md#heterogeneous-event-selection)

## Reusable Producer preparation

[Planning](https://github.com/yushun1990/clinkz-wot/blob/e38521a7fd1c7b4ef3707abcbe0315c12d584ad1/docs/spec/planning.md#reusable-producer-preparation) now distinguishes
one description's `PreparedThing` selection from concrete reusable instruction
subdefinitions. The actual capability can check and bind supplied immutable work
through the existing `prepare` boundary. Every instance still runs complete
common TD/behavior/provider qualification and verifies the actual closed native
installation while the coverage dependencies remain current. No new common program, cache or Consumer-style association
layer is introduced. [HTTP evidence](../evidence/producer-preparation-reuse.md)
proves actual avoided response/schema lowering, checked distinct names/routes,
refusals and original ownership. This does not establish normalized whole-TD,
other Producer-family or constrained preparation reuse; dependencies and package
status remain unchanged.
