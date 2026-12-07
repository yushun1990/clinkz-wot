# What should Host and Embedded deployments share?

**MIGRATED** · The Owner accepted the investigation at [eba58c0e](https://github.com/yushun1990/clinkz-wot/blob/eba58c0e8c3f13811741131fb5fe6ef7c5fae454/workspace/0136-host-embedded-engine-composition.md). The discussion below records the reasoning at that revision. [Formal decision](../docs/ADRs/0028-capability-oriented-engine-composition.org) · [Engineering roadmap](../PLAN.md)

A successful `consume` should mean the same thing to a desktop application and
to a field controller. On the desktop, opening a Thing from a TD and awaiting a
named Property is a natural interface. A controller with a known pump can call
a typed entry that borrows its one receive cell. Both should get a usable result
or a refusal they can act on, and both must be able to rely on who owns a late reply.

ClinkZ-WoT enables Rust applications to consume, expose and discover Things,
including through independently supplied Bindings. W3C supplies the roles,
interaction vocabulary and TD/TM processing model. ClinkZ also promises
complete admission of the individual interface, authority at use and
accountability for accepted work. Host HTTP/HTTPS is the first delivery
priority. The discussion assumes that a deployment can opt into dynamic
Embedded preparation, that board, RAM ceiling and deadline are still open,
and that preparation and execution may be separated in time or across machines.
A universal encoding or cross-version ABI would be a further product decision.
[Product goals](../docs/architecture/00-system-goals-and-context.md) · [Roadmap](../PLAN.md) · [WoT Architecture 1.1](https://www.w3.org/TR/2023/REC-wot-architecture11-20231205/) · [Thing Description 1.1](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/)

Paho's asynchronous C MQTT client drives work on background threads. Its
embedded C++ client uses replaceable platform functions and avoids dynamic
allocation. Both speak MQTT.
For WoT, agreement on the wire still leaves a question when an alarm arrives
after its Thing has been replaced. The receiver must attribute the occurrence
and any reply to the original subscription. A comparison between Engines has
to include what the application and peer observe over that lifetime.
[Paho asynchronous client](https://eclipse-paho.github.io/paho.mqtt.c/MQTTAsync/html/async.html) · [Paho embedded clients](https://eclipse.dev/paho/clients/c/embedded/)

## Derive each deployment from its application

These sketches show proposed application calls and ownership. Names are
illustrative. Each example has its own composition and driving convention.

### Ordinary Host application

A maintenance application opens a third-party TD, displays pressure and
listens for an alarm. It already owns an HTTP client, credentials and an
event loop. One process can perform the whole operation.

```text
host = Host.with_services(http_client, codecs, access_policy)
pump = await host.consume(td_bytes, document_uri)
pressure = await pump.read("pressure", operator)
alarms = await pump.subscribe("alarm", operator)
alarm = await alarms.next()
await alarms.stop()
```

Here `consume` resolves the complete individual, qualifies related operations,
binds actual services and registers it under a vacant scoped name. If a distinct
required alarm is unsupported, the call returns a refusal identifying the alarm.
An unusable Form may have a usable alternative for the same operation. The Host
can own an indexed TD during preparation, call a known Binding compiler once
per selected group and keep an immutable native definition. A heterogeneous
provider registry can select among independently installed providers. A single linked provider needs only a call.

The SDK drives real I/O. A completed read can return an owned value. A pending
request keeps its SDK receipt and a route to completion or retirement. A
subscription owns its continuing rights independently of any one waiter.
Dropping the application view leaves the managed Thing recoverable by name.
A convenience façade can implement all of this without asking the application
to mint work credits or drive unrelated requests.

### Fleet preparation and source-free cloud workers

A fleet service commissions pumps of one model with an optional alarm and
unit-specific endpoints. The provisioning tool and workers may be released
together or deployed on different machines.

```text
variant = models.select(pump_model, options, communication_policy)
prepared = provisioner.prepare(variant, allowed_unit_operands, worker_target)
package = rollout.deliver(prepared, worker_build)
unit_a = worker.install(package, bindings_for(unit_a_id), expected_vacant)
unit_b = worker.install(package, bindings_for(unit_b_id), expected_vacant)
pressure = await unit_a.read("pressure", tenant_a)
```

The provisioner resolves the selected variant, including the alarm's effect
on root membership. Its Bindings establish which unit addresses and other
operands may vary without changing eligibility or lowering. Each completed
installation must agree with preparing that unit's individual TD, including
selection and refusal. Each worker verifies the handoff's provenance and integrity
as its deployment requires. It checks that its executor understands the native
definition and that the actual codecs, security services and unit operands
satisfy the definition's assumptions. It checks live credentials and permission
at use. The worker rejects an incompatible or stale rollout while the current
installation continues to serve callers. A matching model ID cannot establish
worker compatibility. A trusted constructor can compile a separate definition
per unit when no safe range of operands is known.

Read-only instructions may be shared. Each installation has its own identity,
authority and draining calls. A worker can execute after the source, compiler
and discovery client have gone away. A provisioner in the same process can
hand over a typed value. Across machines the deployment can deliver a private
encoding or generate code for a worker image.
Serving a public TD requires a participant with descriptive and public
exposure facts, which can be omitted from the worker.

### Dynamically commissioned RTOS device

A disconnected controller must replace a field module from a newly supplied
TD using its linked Bindings. Acquisition yields the document and its applicable
origin. The control task must keep using a coexisting incumbent during
preparation. In this example the device gives the commissioning task bounded
turns and separate candidate storage.

```text
job = commissioning.begin(td, origin, linked_bindings, candidate_arena)
on_commissioning_turn(window):
    match job.advance(window):
        More          => schedule_next_commissioning_turn()
        Ready(module) => station.replace_if_current(old_id, module, facilities)
        Refused(why)  => report_to_installer(why)

on_sample_request:
    station.current_module().read_into(pressure_cell, controller_access, on_pressure)
on_bus_completion(receipt):
    fieldbus.complete(receipt)
on_pressure(result):
    controller.record(result)
```

The job owns the input or its durable loan, partial resolution, lowering
position, scratch and remaining allowance. Yield makes real progress resumable.
On completion, the installed entries obtain durable backing before the job's
arena is reused. On refusal or cancellation, only candidate resources unwind.
The worker qualifies the new binding against the actual bus, decoder and
cells, then the station commits against the expected registration. Outstanding
calls remain on the old owner. A controller with an exclusive route may
instead require authorized withdrawal and an explicit service gap.

The fieldbus owns the accepted exchange and the loan of the pressure cell
through completion. The controller can reuse the cell after the result loan
ends. A full mailbox refuses before sending unless the facility can already
retain any irreversible handoff. If a separate
commissioning task can lower a bounded input in one invocation, it can use a
direct compiler. A device offering a bounded subset reports unsupported
required meaning or exhausted capacity before registration. Neither partial
inspection nor a successful Read establishes support for a whole unknown TD.

### Fixed-function bare-metal MCU

A sensor board exposes a known read-only pressure Property. The firmware
builder controls the definition, typed handler and Binding. There is no
field-editable source or runtime choice of providers.

```text
boot:
    sensor = station.expose(PRESSURE_SENSOR, read_pressure, bus, reply_cell)
on_bus_frame(frame):
    sensor.receive(frame)
on_send_complete(receipt):
    bus.release_reply(receipt)
```

The static definition pairs each offered operation with a native entry and
data rule. Generated code or a checked handwritten constructor can establish
coverage. Boot checks the actual endpoint, security configuration, behavior
and exclusive use of the reply cell, stages ingress closed, then publishes.
The Binding matches a native request. The station checks authority and enters
the selected handler. A bounded synchronous sensor read can supply a typed
value directly. If transmission borrows the result, the bus keeps the cell
until it releases it. The station can resolve the sensor's public name with a
ROM entry and a live bit. If hardware completions can survive removal, drain
them before reusing the slot or retain a generation for correlation. A fixed
Consumer of a known pump could similarly expose `pump.pressure.read_into(cell, caller)`. A provisioner can host the
individual TD externally. The firmware can omit a parser, compiler, discovery
client, heap and task runtime by design. A final linked image must establish
which of these properties an implementation achieves.

An **industrial gateway** can compose the last example's ingress with the
first or third example's outbound call. Its listener holds the upstream reply
while an authorized handler awaits the pump. The outbound call has its own
authority, receipt and deadline. The handler releases its driving turn so the
pump and sibling routes can progress. If the decoder needs exclusive use of
the same cell still lent to the upstream exchange, the assignment cannot
work. Use disjoint scratch, decode directly from a suitable loan, or refuse
that assignment before publication. Independent temporary occupancy can
instead refuse a call before sending. Even when the outgoing call fails,
the listener still owes the original inbound disposition. Secure rollback
before acquiring each reversible resource and retain any irreplaceable reply
or continuation before an effect can escape. If result allocation fails after
the pump acted, preserve the known branch and possible effect on that call.

## The minimum common semantic Core

The smallest Core is a contract about **an interaction on an individual Thing,
the work it creates, and what may be observed or done next**. The W3C terms
identify the interaction. The additional lifecycle rules below are ClinkZ
guarantees for capabilities a deployment claims. They can be applied to a
typed entry, a dynamic call or an inbound handler.

| Common rule | What the choice of deployment may change |
| --- | --- |
| Identify the root and operation, or affordance kind, name and operation. Associate each accepted use, control and reply with the original registration, caller context and work. Name reuse cannot redirect a late result. | An immutable borrow, worker-issued token plus generation, or reference-counted lease can establish that relationship. A public Thing ID locates a name. It cannot authorize a call or distinguish two calls. |
| Preserve input/output direction, described response branch, applicable schema, media and data presence. Absent data, present null and an empty binary body can have different meanings. A checked receiver may accept additional members that it cannot generate on a Write. | An owned payload, an SDK loan, a decoder writing a typed slot, or a generated checked constructor can deliver the same value. A loan protects the exact validated bytes until release. A generic schema tree and a common value carrier are optional. |
| Check authority for each effect at the last reversible point, including after callbacks or queueing. Check current disclosure rights when handing over retained data. Distinguish refusal before acceptance, first local cause, known or uncertain remote effect and subsequent cleanup evidence. | A Host future, callback, RTOS task or immediate return can convey the outcome. A known result can outlive send permission. A local timeout gives no implicit right to replay or claim remote rollback. |
| A continuing Action retains its original job, grant and mapped rights. Each admitted Query or Cancel settles once and owns any exchange it acquired. A subscription retains demand, attributable occurrences, original replies and stop evidence. A collection reports the mapped atomic or partial outcome for the actual member set. | A capable facility may overlap controls, preempt one, or serialize them if all promised choices stay serviceable. A qualified retained status lookup can use zero new exchanges. A one-use reply can be kept in the native receipt. |
| After withdrawal, fence new effects while settling accepted obligations. Release a physical resource on last use or acknowledged transfer. Distinguish returned protected input, a live result loan and eventual release. | A callback can retire an SDK allocation, an RTOS queue can hand custody to a drain task, or a firmware scope can end a borrow. Bounds, backpressure, deadlines and fairness guarantees depend on actual owners and their driving assumptions. |

Several guarantees cross owners. TD determines what a Form means. Preparation
qualifies the complete interface and its joint control choices. Core gives
the call and its outcomes their meaning. Servient owns scoped admission,
effect and disclosure authority, behavior and settlement. Binding Execution
provides attributable native evidence and retains physical custody through
release. Foundation supplies checked time and identity primitives. A deadline
belongs to its monotonic clock domain. A sample's source timestamp answers
a different question. Each buffer owner enforces its own limit. A deployment
promising a cross-Binding tenant quota supplies an owner for that quota. A
call may satisfy all these guarantees through a direct typed function.
[Interaction contract](../docs/spec/interaction-core.md) · [Servient guarantees](../docs/spec/runtime-safety.md) · [Resource ownership](../docs/spec/foundation.md)

## How the components fit together

### TD meaning, Preparation and Servient

Consider a pump TD supplied by a Directory. A Property has a relative `href`,
a Form-level security override and a structured response. Its Action can
return a job-specific control target. Three different users need different
parts of this description.

1. **The TD reader or model constructor** establishes the individual meaning.
   It resolves the applicable document URI and `base`, defaults, scoped
   variables and terms, response alternatives and security. An import keeps
   its originating context. A model option can change both the affordance
   set and a root operation. A renderer or round-trip editor also needs text,
   order and extension associations. The Directory page URL alone can give
   the wrong pressure endpoint. Discovery owns authorized retrieval,
   provenance, cancellation and navigation bounds. A Directory credential can
   authorize retrieval. Access to the pump requires its own decision. A
   supplied individual can enter Preparation directly.
2. **Preparation** receives the facts needed to establish *complete* coverage
   under the chosen target and policy. For pressure it can lend one effective
   Form with its surrounding data and security scopes. For the Action it must
   make Invoke and applicable controls available together, including native
   terms where the Binding reads them. A reader can revisit bounded source,
   lend scoped facts from an index, or retain selected facts in an arena. It
   must still detect a missing required dependency elsewhere in the individual.
   An unsupported annotation matters when a selected interpretation depends
   on it. Only the concrete Binding interprets its protocol vocabulary.
3. **The executing Servient** needs the covered entries, bound operands,
   remaining checks, behavior on the Producer side, and actual facilities.
   It can discard the source. A relative target fixed by preparation can
   become a native operand. A URI variable provided by the caller is checked
   for that call. A destination learned in an Action reply must be validated
   and authorized for the original job before a control uses it. A local
   exposure can be described from the authoritative description and committed
   public address/security facts, even if another participant renders it.

Thus the TD semantic representation is the information each consumer can
recover in context. It can be an owned document on Host, a bounded indexed
view during commissioning, or typed constants implicit in a static
constructor. For example, a generated decoder can enforce the pressure range
without storing the Property's schema or human-readable label on the worker.
Testing an independently materialized TD against its trusted derived variant
checks that both grant the same interface. Round-trip fidelity and execution
coverage are distinct obligations. [TD/TM processing](../docs/spec/td.md) · [Preparation](../docs/spec/planning.md) · [Discovery boundary](../docs/architecture/10-primary-data-flows.md#discovery-and-source-selection) · [WoT Discovery](https://www.w3.org/TR/2023/REC-wot-discovery-20231205/)

Preparation is an effect-free decision. For a determined assignment it can
lower directly. When alternatives compete, compare only choices that can
affect coverage, apply policy and Form ordering, expose unresolved ambiguity
and distinguish work exhaustion from exhaustive lack of support. Validate
joint handoffs before making an admission promise. These decisions can occur
in a single `consume` call, a fleet tool, a field job or at construction.
Instantiation checks what was deferred against the individual and actual
facilities. A strict incompatible assignment is refused. An integrated selector
can try a permitted fallback before commit. The semantics require neither an
intermediate “logical plan” object nor a fresh search on each call.
[Selection and instantiation](../docs/spec/planning.md#independent-preparation-and-execution)

Servient is the local authority that stages and commits a complete assignment
and fences or replaces it by scoped name. On Host it may be an object owning
a map and SDK clients. On the fixed board a linked station, ROM name entry
and handler can fulfill the same responsibility. A Consumer can select a
usable alternative. A Producer must qualify every Form and security alternative
it advertises against the actual public exposure. A native match gives Servient
a candidate and custody of an ingress disposition. It must establish the
behavior, current permission and reply owner before entering application
code. A shared listener stays live for unaffected routes. Serving a TD,
registering it with a Directory and successfully opening the local route
each have their own outcome. [Publication and addressing](../docs/spec/runtime-safety.md) · [Module responsibilities](../docs/architecture/20-module-boundaries.md)

### Binding Compiler and Binding Execution

A third-party compiler is responsible for answering *what this group of
Forms means on this target*. Its result establishes coverage and identifies
conditions still open. Execution qualifies the actual facilities and answers
*what happened to this original work*. Some Bindings supply only one of
these roles. They can agree privately on the native definition. A usable
Host plug-in interface needs concrete signatures and lifetimes for the
providers it admits. The common SPI specifies the meaning and custody of the
handoff across deployments. Compatible providers can use a documented Host
Rust interface or concrete linked functions on a board.

| Composition | Natural compiler boundary | Natural execution boundary |
| --- | --- | --- |
| Ordinary Host or batch provisioner | `compile(group, target) → native_entry or refusal`. A known compiler returns its native entry directly. A Host registry can erase the *completed* result if it stores heterogeneous types. A fleet tool can memoize entries over a checked domain of operands. | `read(entry, services, call) → value` for an immediate result, or use the SDK's awaitable or completion callback for pending I/O. The native owner keeps the receipt and late evidence until release. The façade can present either completion through `await`. |
| Resumable constrained preparer and driver | `begin(group, scratch) → job`, then `advance(job, turn) → more, entry or refusal`. If the job is abandoned it must release its loans and scratch. Only a lowering algorithm that stops mid-work needs this compiler cursor. A commissioning job may also yield *between* ordinary atomic compiler calls. | `start_read(entry, call, cell) → immediate result, live receipt or refusal`. Interrupt, SDK callback or explicit `step(receipt, turn)` can progress a real exchange. The original owner controls cancellation, result borrowing and retirement. If the native SDK already retains the receipt, use it directly. |
| Statically constructed definition | Build or type-check a pair such as `(read_pressure, pressure_rule)` with its fixed operands. A hand-authored closed definition needs no runtime compiler entry point. Boot still checks any unresolved public or facility operands. | Dispatch directly to the paired function. A response written synchronously into caller storage needs no pending exchange. A DMA send needs ownership through completion. Static construction chooses neither synchronous I/O nor a particular scheduler. |

For the Host compiler a job that remembers only “call `compile` next” adds
a storage lifetime, failure path and second dispatch without resuming any
algorithm. For a bounded field compiler, pretending all work is atomic hides
who owns partial results or how cancellation releases them. The equivalent
execution mistake is forcing a completed typed read to report `Pending` and
then polling it to obtain its known value, or copying an SDK receipt into
a second queue just to drive it. Keep a bridge when it solves a real problem such as translating
native wakeups for the application's event loop, or retaining a value through
a documented loan. An immediate operation still checks permission and owes
the real result or rejection.

Paired native entries may include a codec, a reply discriminator and a
constructor for status controls. If Invoke and Cancel use different Bindings,
qualify the transfer of the original job's token, issuer, peer, allowed
destination, lifetime and release owner. A single-slot device can serialize
when both controls remain serviceable. It must reject an assignment where
Query can finish only through Cancel and Query would block that Cancel.
Producer ingress has the inverse boundary. The Binding supplies a qualified
match and the original reply right, Servient admits and dispatches, and the
Binding transmits and retires that reply. The Binding has no independent
power to enter a handler. [Binding SPI](../docs/spec/binding-spi.md) · [Action control](../docs/spec/interaction-core.md#actions)

### Choosing what to share

| Choice | Where it helps | Costs and limits |
| --- | --- | --- |
| Parameterize one Engine, compiler and driver | One implementation of every rule and one plug-in integration. Attractive for two callers that already use the same facilities and progress convention. | A Host provider pays for a stopped job it never has. A fixed board acquires parsers, registry conventions or synthetic execution state unless every such dependency can be erased. A shared state machine can impose the same incorrect restriction on both users. |
| Build independent Host and Embedded engines | Each can expose native ownership and optimise for its SDK. Physical isolation can be valuable for a firmware link. | It duplicates stable defaults and data rules. A source-free cloud worker and a dynamically commissioning RTOS device cross the supposed partition. A gateway needs both compositions at once. |
| Interpret the TD on demand | A local interpreter can inspect a rarely used Thing with little up-front lowering. | Interpreting each effect retains source and repeats decisions. Discovering a missing required operation at call time breaks successful whole-Thing admission. A qualified interpreter can still participate in an integrated Host deployment that keeps source. |
| Always prepare on Host | A central provisioner keeps field images small and simplifies rollout for a closed fleet. | Disconnected field commissioning cannot accept a previously unknown individual this way. A prepared Host worker and a fixed MCU can use this composition by choice. |
| Compose the responsibilities above at the point of use | Ordinary Host has one entry call, offline workers can omit parsing, RTOS can commission locally, and fixed entries can call real facilities directly. A Binding can support the integrations its users actually need. | Two implementations of a rule can drift. Each concrete SPI offered to third parties needs documentation and a real integration. Explicitly compare observations over their common capability, including failure and release. |

**Recommendation for discussion.** Share the interaction rules and the
meaning of component handoffs. Select native implementations independently
for each use described above. Then reuse code with the same inputs, output
meaning, custody and progress assumptions. Checked time arithmetic, TD
defaults, directional value predicates, protocol encoders and small
first-cause rules are good candidates. An entire resolver or finite driver
can also be shared when those conditions hold. A Host plug-in registry and
an RTOS commissioning cursor each have a specific user. Neither earns a role
in the other deployment solely because both consume Things. The proposal
requires no new blanket trait, crate split or common intermediate format.

## What the current implementation tells us

The comparison uses mainline [`c5e43064`](https://github.com/yushun1990/clinkz-wot/tree/c5e43064fae3280f6d46273dd5d520d5d33f9d06) and the suspended PR [`ec88f8bd`](https://github.com/yushun1990/clinkz-wot/compare/c5e43064fae3280f6d46273dd5d520d5d33f9d06...ec88f8bd08e33e8c0c99bbf0600de3bd4efbcb2d).

### Topic 0045 and the shared transition kernel

Topic 0045 required one code-level transition kernel **and** one
machine-readable trace oracle for every capability claimed by both profiles.
Its motivation survives. Equal method names and happy-path values say little
about who kept a reservation, whether a reused generation received stale work,
or whether cancellation eventually released a cell. It expressly allowed
different wake counts and physical storage. The active authority map supersedes
`PROFILE-AXIS-001` with `SAFE-PROFILE-001` and retires the frozen Rust API
inventory. The current profile rule requires equivalent supported semantics
and permits different native definitions, runtimes, storage and driving
contracts. Keep 0045's evidence about outcomes, reservations and release.
Retire its presumption of a single code owner and single oracle across every
implementation of a capability. [0045 decision](0045-host-constrained-parity-proof-and-evolution.md#decision) · [Migration commit](https://github.com/yushun1990/clinkz-wot/commit/b8635059059b9f97aba38f6f44fbb59b1eab33b3) · [Authority map](../docs/spec/authority.toml) · [Active profile rule](../docs/spec/runtime-safety.md#concurrency-and-execution-environments)

**Finite Read shows where code reuse works.** Both the Host Consumer and
borrowed Read already drive an exchange in turns. `FiniteCallState` keeps
first cause, cancellation progress and settlement. Each `FiniteCallDriver`
rechecks its authority and polls its own native owner. Sharing that code
saves two implementations of the same polling lifecycle. Its `Context`,
bounded callback and poll requirements describe those callers. They do not
follow from the meaning of reading a Property. An SDK callback and an
immediate typed read can establish the same result and custody directly.
[Finite state and driver](../core/src/execution.rs) · [Host owner](../servient/finite/src/consumer.rs) · [Borrowed owner](../servient/finite/src/borrowed_consumer.rs)

**Continuing Action shows the limit of code parity.** The Host handle and
caller-owned slot both use `step_action` and gate control through
`ActionProgress::can_control`, which requires a pending invocation and one
idle phase. The positive fixture sends Query, receives its reply, and only
then requests Cancel. ADR-0026 records a different schedule on real UDP.
The worker could acknowledge Cancel while Query was pending. The public
handle refused it even while only Query retirement remained. Identical
transitions can reproduce the same lost capability twice. The architectural
correction is to attach the grant, continuation and known outcome to the
job, and to attach each control's acceptance, evidence and retirement to
that control. A serviceable serial facility can still use a single cell.
An independent facility can accept the second control while the first
retires. Both must recheck job eligibility before a queued control sends.
[Shared Action state](../core/src/execution/action.rs) · [Host gate](../servient/finite/src/consumer_action.rs#L1129) · [Borrowed gate](../servient/finite/src/borrowed_action.rs#L571) · [Serial fixture](../tools/architecture-fixtures/constrained-consumer/src/action/tests.rs#L485) · [UDP finding and disposition](../docs/ADRs/0026-complete-interface-admission.org#disposition-of-review-12) · [Earlier integration evidence](../docs/evidence/continuing-action-runtime-independence.md)

Preserve comparable *observations*. For example, put a Query on the wire,
withdraw its waiter, issue an eligible Cancel, replace the Thing and deliver
the old reply. Observe which job received each effect, which control settled
with what evidence, whether the replacement stayed isolated and when the cell
became reusable. For a serial assignment also check how it makes Cancel
serviceable, or where an impossible assignment is refused. A shared scenario
or independent executable oracle is useful when it can judge both native
paths. Matching driver steps, wakeups or internal states cannot establish
these facts. This comparison can qualify an implementation choice without
making a common implementation the starting assumption.

### Disposition of existing mechanisms

| Mechanism and evidence | Proposed disposition and reason |
| --- | --- |
| `ConsumerInstanceRef` retains an `Arc` and checks currentness. `LocalConsumerRef` borrows its owner. The finite execution registry selects native providers. [Host identity](../core/src/consumer.rs) · [Local identity](../core/src/execution/read.rs) · [Registry](../core/src/consumer/finite/registration.rs) | **Retain** attributable original work and revocation. **Specialize** identity storage and lookup. A static borrow or scoped table can establish identity. A registry remains useful where providers actually vary. |
| `PreparedSchema` owns object property names and a vector. `ValueValidator` accepts that schema and a payload view. Core also has owning and lending output types. [Schema](../core/src/data_schema.rs) · [Validator](../core/src/execution.rs) · [Carriers](../core/src/interaction.rs) | **Retain** directional validation and native response evidence. **Specialize** the value path. Keep the dynamic schema evaluator for arbitrary supported schemas. A fixed decoder can establish the same constraints on a typed value. Remove the need to build a schema graph, box bytes or manufacture a payload view just to enter that path. |
| TD's `std`-gated resolved document indexes nodes and scopes for a selected Form. The field Read fixture uses a validated TD cursor, a resource profile and a narrow integer/NoSec mapping. [Resolver](../td/src/semantic.rs) · [Exports](../td/src/lib.rs) · [Field reader](../tools/architecture-fixtures/constrained-consumer/src/preparation.rs) | **Retain** scoped meaning, origins and useful bounded reading. **Simplify** the compiler input to the scopes the requested effect needs. Offer durable owned or bounded loans where appropriate. Neither this single-Form view nor the field fixture's narrower accepted language defines the general TD or Action interface. |
| The Host Read example supplies `WorkBudget`, constructs accounts and polls with a no-op waker and timer. Foundation builds a table of 196 resource fields. Discovery and legacy consumers still use the budgeted walk. [Example](../protocol-bindings/protocols/http/examples/read_property.rs) · [Generator](../foundation/build.rs) · [Discovery reader](../discovery/src/http/admission.rs) · [Remaining migration](../docs/work-packages/WP-000-foundation.md) | **Remove** ambient work vectors, footprint declarations and synthetic polling from the ordinary Host call path. Keep real quotas at their enforcing owner, refusal and rollback at the handoff, and cumulative work or bounded turns on the jobs that need them. Migrate Discovery and the last real readers before deleting the legacy table. The current time amendment remains a separate contract. |
| A source-free finite Servient, runtime-only HTTP and a caller-owned fixture can link without TD, Planning or Discovery as normal dependencies. The no-default-features umbrella still depends on all three. An external UDP definition runs on two executors after source and compiler are dropped. [Umbrella](../clinkz-wot/Cargo.toml) · [Finite worker](../servient/finite/Cargo.toml) · [HTTP](../protocol-bindings/protocols/http/Cargo.toml) · [Fixture features](../tools/architecture-fixtures/constrained-consumer/Cargo.toml) · [Offline fixture](../tools/architecture-fixtures/open-consumer/tests/integration.rs) | **Retain** the independent execution entry and **simplify** access to it. A normal Host application should still be able to select the integrated façade. Preserve a usable source-free composition and the actual-worker qualification check. The two-executor test demonstrates in-process reuse. Transport across separate builds requires its own compatibility evidence. |
| Both finite callers reuse a poll driver. Both Action callers use one idle gate. The HTTP listener already distinguishes shared native route ownership from per-Thing retirement. [Finite driver](../core/src/execution.rs) · [Action kernel](../core/src/execution/action.rs) · [Listener evidence](../docs/evidence/producer-shared-http-listener.md) | **Retain** the finite helper for its natural callers and the listener's last-user release. **Remove** the single idle phase as a general condition for Action controls. Keep any single-flight state local to an assignment that can service its full control contract. A successor must exercise the old failure and both original owners. |

### Implications for suspended PR #345

The candidate removes the footprint declaration, step work argument and
aggregate output wrapper from the common compiler. Its HTTP compiler can
express lowering in one `compile` call. Yet `SemanticCompilerAdapter` turns
that into `start`, which records a plan and candidate, and `step`, which
checks them and calls `compile`. Host erasure allocates a slot for that
cursor and a separate slot for the program. A program genuinely retained
after preparation needs durable storage. The direct compiler has no
between-call state of its own. For this Host path, call the compiler
directly and erase the completed entry only if its actual owner needs
heterogeneous storage. Reserve `begin/advance` for algorithms with work to
resume. This conclusion follows from the two handoffs, without a timing
threshold. [HTTP lowering](https://github.com/yushun1990/clinkz-wot/blob/ec88f8bd08e33e8c0c99bbf0600de3bd4efbcb2d/protocol-bindings/protocols/http/src/definition/preparation.rs) · [Adapter and both storage slots](https://github.com/yushun1990/clinkz-wot/blob/ec88f8bd08e33e8c0c99bbf0600de3bd4efbcb2d/planning/src/binding_compiler.rs#L215)

The general `ResolvedBindingInput` is tied to a `std` semantic document.
The portable Property Read path describes one selected Form. Neither serves
as the universal input to a compiler that may need a related control group
on a field device. Keep a bounded lending interface for its real readers
and qualify the complete group by a representation suited to the preparer.
The author reports a 100-Property case exhausting the default 1,024 native
start/poll allowance and succeeding at 4,096. The result measures this Host
search algorithm and its configured allowance. [Input types](https://github.com/yushun1990/clinkz-wot/blob/ec88f8bd08e33e8c0c99bbf0600de3bd4efbcb2d/planning/src/binding_compiler.rs#L14) · [Search experiment and corrections](https://github.com/yushun1990/clinkz-wot/pull/345#issuecomment-7475378852)

Five repaired cases on the candidate deserve to survive independently of
its compiler design. The worker must reject a carrier too small for a known
UDP result's media label. An empty bounded turn leaves route staging idle.
Retrying a refused incremental start consumes the original job's allowance.
The reader can retain a refused TD resolution so repeating the request stays
bounded. An absolute Form target remains usable with a long, unused base. Keep each case with the actual
worker, driver, job or reader it exercises. If this proposal is accepted,
replace the affected path and its callers together. An adapter with no
remaining supported caller can then be deleted. PR #345 stays suspended
during this discussion. [UDP case](https://github.com/yushun1990/clinkz-wot/blob/ec88f8bd08e33e8c0c99bbf0600de3bd4efbcb2d/tools/architecture-fixtures/open-consumer/tests/integration.rs#L398) · [Empty turn](https://github.com/yushun1990/clinkz-wot/pull/345#discussion_r4822082263) · [Refused start](https://github.com/yushun1990/clinkz-wot/pull/345#discussion_r4822082265) · [Refused loan](https://github.com/yushun1990/clinkz-wot/pull/345#discussion_r4822082268) · [Base URI](https://github.com/yushun1990/clinkz-wot/pull/345#discussion_r4822082273)

## Evidence, qualification and Owner discussion

**Executable evidence.** On the implementation tree from `c5e43064`, the 28
Host Action callback tests, 29 caller-owned Action tests with default features
disabled, and 24 independent Binding Action and selection tests passed. They cover such cases as late
evidence during cleanup, fenced controls, slot reuse and independently
implemented Invoke/control Bindings. The overlapping UDP observation above
comes from the ADR's recorded reproduction. The serial fixture and callback
suites exercise other schedules. Earlier checks on the same code passed for
runtime-only HTTP (3), shared-listener HTTP (19), Discovery workflows (2),
offline two-executor UDP (1) and the caller-owned fixture (44 without
features, 48 with `prepare,host-meaning`). The protocol I/O ran on Host.
[Host tests](../servient/finite/tests/consumer_action_callbacks.rs) · [Caller-owned tests](../tools/architecture-fixtures/constrained-consumer/src/action/tests.rs) · [Independent Binding](../tools/architecture-fixtures/open-consumer/tests/action.rs)

**Deployment qualification.** The caller-owned library checked for
`thumbv6m-none-eabi` with and without field preparation. In final ARM link
probes using Rust 1.95.0, Foundation's `ClockId` linked without an allocator.
Core's `ActionProgress::can_control` and the finite Servient's
`ReadResultSlot<u8>` each required a global allocator. This is a concrete
packaging constraint. A board commitment would require a linked working
image, flash, stack and RAM measurements including SDK buffers, timing of
commissioning and I/O turns, and release under pressure on the actual device.
For a fleet, measure idle instance storage separately from peak live calls,
and qualify provenance, rejection and rollout across the intended tool and
worker builds. The proposed API shapes are design examples. [ARM comparison and recipe](../docs/work-packages/WP-700-integration.md#migration-and-integration-evidence)

Two technical choices remain local to their eventual users. To choose an RTOS
representation for a related Form group, try a bounded index and a revisitable
loan on the same individual. Include a relative target, inherited security and
a late missing control. Compare resolved meaning, rejection before install,
retained input and work on resume. To choose what a fleet can reuse, compare a
shared definition plus unit operands against fresh preparation of each unit.
Vary the base, the optional alarm and a worker codec. Check coverage and the
point of refusal as well as duplicated work. These comparisons guide code
reuse within the proposed boundaries.

**Decision for discussion.** The proposed direction preserves the
enduring goals, ordinary complete-interface admission and Host-first release
order. It adopts independent deployment designs with shared observable
rules and component responsibilities. The Host delivery can exercise the
direct compiler and normal application façade first. The commissioning and
static paths already constrain where source, ownership and progress belong.
A later implementation or change to accepted contracts would need its own
review and deliberate succession of affected callers. [Authority map](../docs/spec/authority.toml) · [Time amendment](../docs/amendments/WP-100-time-domain-v1.md) · [Work packages](../docs/work-packages/index.toml)

Two product trade-offs remain open for named deployments. For an exclusive
field route, is an authorized service gap during replacement acceptable, or
must commissioning provide continuous service? For a fleet with different
administrative owners, which parties, if any, must exchange prepared
definitions across independent upgrades? The former determines staging and
capacity guarantees. The latter could justify a specific compatibility and
support policy. The Owner subsequently left both guarantees to deployments that explicitly
undertake them. The formal decision above records that disposition.
