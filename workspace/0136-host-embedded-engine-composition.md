# What should Host and Embedded deployments share?

**DISCUSSING** · Architecture investigation for the Project Owner

A cloud worker and a pump controller should agree on what a described Property
Read means. The cloud can wake a task when the reply arrives. Firmware can
consume the same reply in its next control-loop turn. I propose sharing the
meaning of the Read, the authority to perform it and the rules for settling
it. Share the Rust that implements those rules where both callers can use it.
Let the deployment choose how to prepare the Thing and drive the exchange.

## Start with the application

ClinkZ-WoT exists to consume, expose and discover Things in Rust. A client
can read, write or observe a Property, invoke and control an Action, subscribe
to an Event, or use a described collection operation. A Producer has the
corresponding obligations. A gateway can do both on one request. Interactions
must respect described security, application authority, native capabilities
and finite resources. Third parties must be able to supply Bindings. These
goals apply wherever a deployment offers the interaction. The v1 delivery
priority is Host HTTP/HTTPS. [Product goals](../docs/architecture/00-system-goals-and-context.md) · [Roadmap](../PLAN.md)

W3C defines an abstract architecture, the TD information model, Forms and
interaction vocabulary. A Thing Model (TM) can describe a class of Things.
An individual TD can be hosted externally. Discovery distinguishes finding
an exploration service from retrieving descriptions. These Recommendations
allow different concrete implementations. The Rust API, compilation
algorithm and resource policy are ClinkZ design choices. Protocol mappings
also have their own publication status. For example, the Binding Templates
Group Note is retired. [WoT Architecture 1.1](https://www.w3.org/TR/2023/REC-wot-architecture11-20231205/) · [TD 1.1](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/) · [WoT Discovery](https://www.w3.org/TR/2023/REC-wot-discovery-20231205/) · [Binding Templates](https://www.w3.org/TR/2025/NOTE-wot-binding-templates-20251104/)

Eclipse Paho illustrates one design freedom. Its asynchronous C MQTT client
maintains the connection on background threads and reports results through
callbacks. Its embedded C++ client avoids dynamic allocation, uses replaceable
OS and network functions, and shares packet coding with another embedded
client. A WoT Engine has an additional job. Even a perfectly interoperable
MQTT exchange cannot establish who may receive an Event, which Thing owns
the subscription, or whether a pending reply survived replacement. Those are
reasons to share semantic rules and comparison cases. Whether to share the
implementation of a rule depends on the owners it needs. [Paho threading](https://eclipse-paho.github.io/paho.mqtt.c/MQTTAsync/html/async.html) · [Paho embedded clients](https://eclipse.dev/paho/clients/c/embedded/)

### Five deployments that constrain the design

| Deployment and workload | Where description and work live | Failure the design must handle |
| --- | --- | --- |
| Cloud platform consuming many customer Things and exposing virtual Things | A control plane discovers TDs, specializes repeated models and rolls out definitions to workers. Many idle registrations share a few native pools. | One tenant holds a reply while another progresses. An old worker or credential cannot confer authority on a replacement. Memory for idle definitions and live calls can scale independently. |
| Ordinary Host application reading a device and listening for changes | A single process consumes an individual TD at startup, uses its existing event loop and calls by name. It may embed a prepared definition for a known device. | A missing worker for a required operation is explained at admission. Closing a subscription retires its native work while the application continues. A second service or offline tool should be optional. |
| Industrial gateway exposing pressure while consuming a pump | A commissioned model and field-discovered devices coexist. A listener or bus may serve many Things. A handler can suspend on a separately authorized downstream Read. | A slow pump cannot monopolize ingress. Replacing its registration fences stale completions. The upstream reply and downstream call each need an owner even if the other leg terminates. |
| RTOS device discovering a replaceable field module | Linked Bindings, an RTOS task, a bounded arena and an SDK mailbox can support on-device TD interpretation. Commissioning can accept new TDs between control cycles. | Oversized input or exhausted scratch leaves a coexisting incumbent usable. Preparation must fit the device's progress contract. A refused new module cannot become partly callable. |
| Constrained bare-metal MCU serving a sensor or polling a known actuator | Firmware contains a static definition, handlers, protocol tables and a few caller-owned buffers. A superloop supplies time and services I/O. The TD may be distributed by a gateway. | Occupying the last exchange slot produces a bounded refusal. A late completion after stop cannot reach a reused slot. The image should be able to omit a TD parser, heap, thread runtime and compiler. |

The independent choices are **when the description becomes known**, **where
it can be prepared**, **which facilities are present**, and **who supplies
storage, time and progress**. An offline-prepared cloud worker and a static
MCU have more in common at admission than either has with a device doing
Discovery. Conversely, an RTOS commissioning task and a desktop application
both need dynamic preparation. Heap availability, pointer atomics, thread
mobility and asynchronous syntax are also independent. A single-threaded
RTOS task could use an unboxed future with caller-owned storage.

### What a caller or peer must be able to rely on

1. **The same individual interface.** Given the same source, origin, policy
   and target capabilities, agree on effective Forms, defaults, security
   alternatives, data direction, root membership and response meanings.
   Preserve unknown extension associations when round-tripping a document.
   Refuse an unsupported required interpretation. A different provisioned
   backend can legitimately select a different Form.
2. **An honest admission.** Preserve ClinkZ's promise for ordinary consumption.
   Before returning the Thing, qualify every described obligation together,
   including later choices such as Query and Cancel on the job actually
   created. A Producer must serve every Form and security alternative it
   advertises. Partial inspection can locate a missing obligation. A trusted
   author can supply a smaller, accurate individual interface. A small MCU
   gets the same meaning of successful admission.
3. **Authority for this effect.** Check the actual principal, target, members
   and credential audience at the last point an effect can still be stopped.
   Check disclosure when releasing a value or rendering a TD. A Directory
   credential can authorize retrieval. A prepared instruction establishes
   how to act. Using a control destination learned from an Invoke reply needs
   a fresh decision for the original job.
4. **Custody of this interaction.** Refusal before acceptance returns
   protected inputs. On acceptance someone owns the original reply, job or
   occurrence, its evidence and a way to settle each promised disposition
   once. A local timeout can win while the peer still acts. A late completion
   belongs to the old registration even after its name is reused. Preserve
   per-member or partial effects for a root Write and per-delivery evidence
   for Events. An uncertain effect cannot trigger an implicit replay.
5. **Bounded progress and release.** Identify who drives each wait, who can
   refuse growth, and when storage is reusable. A withdrawn observer can
   still own an outstanding occurrence reply. Another observer on the same
   listener must remain serviceable. The progress assumption, latency, memory
   limit and capacity available for new work can differ by deployment.

The TD supplies common descriptive meaning. Complete admission, accountable
settlement, scoped management and independent sibling progress are Engine
guarantees. They must also hold when the Binding uses a private SDK or the
application supplies a fixed buffer. [Admission](../docs/spec/planning.md) ·
[Interaction semantics](../docs/spec/interaction-core.md) · [Runtime safety](../docs/spec/runtime-safety.md)

## Which architecture fits those requirements?

| Composition | Where it earns its cost | What would disqualify it |
| --- | --- | --- |
| One parameterized implementation of preparation and execution, with storage and driver adapters | One correction reaches every caller of a shared algorithm. A good fit for finite states with the same inputs and lifetimes. | Requiring an immediate compiler to manufacture resumable state, a native callback to enqueue a second reply, or a fixed image to link an allocator solely to use that implementation. |
| Retain the TD and interpret it on demand | Attractive for a small Host application. If the assignment is checked at admission, execution can call a typed handler with already resolved operands and keep the document for display. | Discovering a missing decoder or incompatible Cancel only on first use breaks whole-Thing admission. Repeating provider search on every call makes execution depend on a live source and prevents an execution-only worker. |
| Independent Host and Embedded engines, with common specifications and behavioral cases | Each can express radically different memory, timing and SDK contracts. A hard dependency or binary-size limit could justify an independent subsystem. | Two copies of TD defaults, security selection or retirement rules can drift. A Linux gateway with static workers and a dynamic RTOS device would still need combinations on both sides of the split. Maintaining two full engines needs evidence at more than one subsystem. |
| A Host compiler and a small execution-only engine for every device | Simple firmware images, central provisioning and repeatable build-time checks. Useful for a factory-fixed controller or a fleet worker on any OS. | A disconnected gateway that must commission a previously unknown TD cannot depend on that service. Supporting an on-device preparer already breaks this as a universal partition. |
| Compose description, preparation and execution where each is needed. Share implementations at individual boundaries | A desktop and RTOS application can reuse a resolver. A cloud worker and bare-metal device can omit it. A tested transition can serve two owners with different storage. | More than one implementation of a boundary requires comparable observable tests. A portable Binding may incur two integration costs if adapters expose needless differences. Count those costs against the simpler shared implementation. |

**Proposal for discussion.** Choose the last composition. Give every supported
interaction one semantic contract. Specify the information and custody that
must cross each component boundary. Use a common Rust implementation when
real callers can use it without inheriting unrelated storage or progress
requirements. Specialize the smallest boundary with a demonstrated mismatch.
This places the decision at a resolver, compiler, native facility or call
driver. A new pair of top-level Engine crates would need a separate reason.

### What is shared, and by whom?

A responsibility can live in a function, a tool on another machine, or
several cooperating objects.

| Responsibility | Semantic contract or SPI handoff | Reusable code and deployment choices |
| --- | --- | --- |
| Foundation | Compare deadlines in the original monotonic clock domain. Keep identities safe across reuse and distinguish source timestamps from operation time. | Reuse checked time arithmetic and generation values. A Host timer, extended board counter or RTOS clock supplies time. A borrow can pin an owner. Pools, work meters and scheduling belong where enforced. |
| TD / TM | Interpret an individual in its source context. A trusted TM constructor resolves imports, options and typed substitutions, including their effect on root membership. Producing the same individual must yield equivalent meaning. | Reuse defaults, URI resolution, security and schema logic where feasible. An owned document, bounded reader or generated facts can supply it. An execution worker can omit descriptive material. A renderer needs the original metadata, extension associations and committed public facts. |
| Planning | Establish complete target coverage and resolve genuine alternatives deterministically. Report ambiguity, unsupported meaning and resource refusal distinctly. Preserve eligibility conditions for later binding. | An integrated preparer can call a known compiler directly. A fleet tool can reuse target-specific lowering. A commissioning task can yield as it walks a TD. A fixed construction can establish coverage when built. No intermediate plan object is needed solely to represent the responsibility. |
| Core | Define operation and data roles, identity, authority, effects, continuing rights and observable outcomes. Preserve native evidence such as collection atomicity where offered. | Share a validator, a first-cause transition or a call state machine when its dependencies fit. An owned Host result, a borrowed loan or a typed firmware value can implement the same presentation and lifetime promise. |
| Binding Compiler | Receive the effective semantic scope, related Forms, target assumptions and data/security roles. Report coverage, open conditions or refusal. Produce native entries that survive the source. Only the concrete Binding interprets protocol vocabulary. | A bounded direct call, batch tool or resumable job can implement lowering. The author of a fixed Binding can supply a checked typed constructor. Group Invoke with its controls when their compatibility depends on the same token or facility. |
| Binding Execution | Qualify entries against the actual facilities. Own wire I/O, correlation, native matching, original replies, evidence and physical release. Hand eligible ingress to Servient with its actual rights. | A Host SDK callback, RTOS mailbox or polled driver can use its native receipt. Reuse protocol coding where it fits. An agreed transfer can connect two Bindings on one job, provided issuer, destination, lifetime and allowed controls survive the handoff. |
| Servient | Own scoped admission, lookup, withdrawal, behavior dispatch, authority at use and settlement. Stage Producer routes closed, then commit the qualified interface and behavior together. Retain both legs of a composed interaction independently. | A Host façade can offer name lookup and awaitable operations. A board can use typed calls, a static name index and caller-owned slots. Code that renders the public TD or integrates Discovery can live with the participant that holds the necessary facts. |
| Discovery | Introduction and authorized Exploration yield independently usable results with provenance and the applicable base. Retrieval is separate from authority to interact. Bound navigation and cancel retrieval on its own owner. | Share link, origin and result rules. A cloud Directory client and a gateway-local discoverer can use different transports. Provisioned firmware can accept a trusted individual from another participant and omit Discovery altogether. |

A **shared SPI** here means, for example, that an independent Binding can
cover a described Read, refuse an incompatible target, return an attributable
native result and retire it without changing Core or gaining handler dispatch
authority. A general Host extension point needs a concrete, documented Rust
interface for independently authored providers. A linked board driver might
satisfy the same handoff through typed functions or an application enum.
One provider can offer both, or support just one. Share a Rust trait when two
real callers agree on its ownership and driving convention. A stable common
trait, binary layout or artifact format would add a portability promise of
its own.

### Following one definition into use

| Entry | What establishes support | What the executing participant still checks |
| --- | --- | --- |
| Dynamic preparation in the application | Resolve an authored or discovered individual TD with its applicable base. Select a coherent set of known Forms and Bindings under the deployment's policy. | Bind actual codecs, services, routes and instance operands before publication or registration. A failed eligible alternative may allow a permitted fallback before commit. |
| Offline preparation | A tool prepares for a specified target and records the assumptions and still-open conditions. A fleet can share immutable definitions over a proven range of unit IDs. | Check trusted provenance and integrity where needed, exact native compatibility, per-unit values and actual services. A version label or matching model ID alone cannot establish these. An incompatible worker refuses the definition. |
| Static construction | A hand-authored typed definition or generated table can pair an operation with its native implementation at build time. A fixed pairing needs no compiler invocation. Compare model-derived variants with independently materialized individual TDs, including refusals. | Check remaining per-instance and facility conditions. A static Producer still needs the actual route, behavior, public address and security before opening ingress. By-name management can be a ROM table. |
| Field preparation on Embedded | A linked set of Bindings can prepare an unknown individual from a bounded reader, in a commissioning task or over explicit turns. A new TD may use a known convention without reflashing. | Refuse unsupported terms required by the selected mapping, excessive input or incompatible handoffs before installing. Retain the job's remaining work and scratch across yields. A dynamic worker can also execute prebuilt definitions. |

**Source-free execution** can follow any of these entries. Give the worker
the established operation and data semantics, native entry or constructor
and any conditions to check on its actual assignment. Once admitted, fresh
calls require neither source traversal nor provider search. If construction
is the only way to establish support, complete it before admission. The
worker can then operate with the source, compiler and selection registry absent.
A call may still supply a URI variable, and a peer may supply an Action
status target. Validate those operands at their point of use and authorize
the resulting effect. Cross-machine delivery can use a target-specific
encoding or generated firmware. In-process reuse of a Rust value proves only
in-process reuse. A device that must render its own individual TD also needs
access to the descriptive and public exposure facts.

### Follow the last buffer

Suppose a gateway is holding a client's only reply slot while its handler
asks a pump for pressure. Servient owns the original logical request. The
listener owns the physical reply until last use. The outgoing Binding owns
its call and the receiving facility may lend the result buffer to a decoder.
If that decoder needs the same cell exclusively while the loan is live, the
assignment is structurally impossible. Supply disjoint scratch, decode
directly from the loan, or refuse the assignment. If an independent call
temporarily occupies an otherwise suitable slot, the outgoing call can refuse
before sending. The gateway can still settle the original inbound reply.
Waiting on a slot that only this reply could release would strand the gateway.

On Host the reply might be a native receipt and the child's storage fallible.
On an MCU they could be two fixed cells with different release points. Both
must secure rollback before acquisition and a way to retain evidence or
irreplaceable rights before an effect or one-use handoff. A failed body
allocation after the peer has acted can fail presentation while leaving the
known branch and effect on the original work. A tenant-wide quota or a
guaranteed control lane adds a specific owner, participants and release
point. Structural admission alone makes no such capacity promise.

## Where the repository supports or resists this design

The accepted architecture already permits direct typed calls, independently
prepared workers and different profile drivers. ADR-0027 withdrew mandatory
footprints and a transitive admission bank. An older parity decision required
one code-level transition kernel per shared capability. Treat that as history.
The active profile contract specifies equivalent behavior and allows different
native definitions and runtimes. The proposed change in engineering practice
is to choose a shared implementation independently at each boundary and judge
it through real callers. [Earlier parity decision](0045-host-constrained-parity-proof-and-evolution.md#decision) ·
[ADR-0027](../docs/ADRs/0027-resource-ownership-and-interaction-acceptance.org) ·
[Profile contract](../docs/spec/runtime-safety.md#concurrency-and-execution-environments) ·
[Binding SPI](../docs/spec/binding-spi.md#composing-a-third-party-binding)

### Mainline evidence

These observations use [`c5e43064`](https://github.com/yushun1990/clinkz-wot/tree/c5e43064fae3280f6d46273dd5d520d5d33f9d06).

| Observation | Architectural consequence |
| --- | --- |
| Foundation's build reads a 196-row resource table. The common compiler asks for artifact, temporary, cursor and work bounds, then passes a `WorkBudget` through each step. The Host Read example constructs accounts, supplies work repeatedly and polls with a no-op waker and a timer. [Generator](../foundation/build.rs) · [Compiler](../planning/src/binding_compiler.rs) · [Application example](../protocol-bindings/protocols/http/examples/read_property.rs) | Time and identity can stand alone. A Host user needs an understandable refusal and progress on readiness. Move private accounting and scheduling behind the actual preparer, facility and façade. Keep a cooperative drive for applications that need it. |
| TD's `semantic` module is gated on `std`. The constrained fixture's optional preparer uses a validated TD cursor, a gateway resource profile, a work vector and a narrow integer/NoSec mapping. It does support selecting a non-first Form and dropping the TD. [TD exports](../td/src/lib.rs) · [Field preparation fixture](../tools/architecture-fixtures/constrained-consumer/src/preparation.rs) · [Test scope](../docs/evidence/constrained-finite-execution.md) | Dynamic Embedded preparation is possible in a limited envelope. Making the full resolver Host-only or making every field device replay this cursor would each add an avoidable restriction. Compare a bounded on-device reader with Host semantics on the same supported inputs before choosing between porting and specializing it. |
| With default features off, the umbrella crate still pulls in TD, Planning and Discovery. The finite Servient, runtime-only HTTP Binding and source-free constrained fixture have none of those normal dependencies. Enabling the fixture's `prepare` adds TD without Planning or Discovery. [Umbrella](../clinkz-wot/Cargo.toml) · [Finite Servient](../servient/finite/Cargo.toml) · [HTTP](../protocol-bindings/protocols/http/Cargo.toml) · [Fixture](../tools/architecture-fixtures/constrained-consumer/Cargo.toml) | A source-free boundary already works for selected paths. Offer a usable worker entry with those dependencies and keep integrated preparation convenient. Changing the umbrella alone would leave the actual owners and firmware link requirements untouched. |
| Both the Host finite Consumer and the borrowed Read owner use `FiniteCallState` with different native storage. An independent UDP compiler's definition can outlive its source and run on two executors. The HTTP shared-listener fixture isolates routes and retains the listener for a surviving sibling. [Finite transitions](../core/src/execution.rs) · [Borrowed Read](../servient/finite/src/borrowed_consumer.rs) · [Offline UDP](../tools/architecture-fixtures/open-consumer/tests/integration.rs) · [HTTP listener](../docs/evidence/producer-shared-http-listener.md) | Reuse the finite transition while it fits. Let the listener own native matching and last-user release. An Action with overlapping controls or an Event with a reciprocal reply needs evidence for those lifetimes. |
| The Host Discovery client drives its own budgeted TD validation. Its workflow retrieves a TD, then selects and separately authorizes an interaction. [Retrieval admission](../discovery/src/http/admission.rs) · [Workflow tests](../discovery/tests/workflow.rs) | Reuse a reader or transport when its trust, cancellation and resource lifetimes fit. Discovery must supply the applicable origin. A Directory page URL alone cannot resolve a relative device Form, and cancelling the search cannot withdraw an independently admitted Thing. |

On this revision, the runtime-only HTTP suite (3 tests), shared-listener
cases (19), Discovery workflows (2) and offline two-executor UDP case passed.
The caller-owned fixture passed 44 tests without optional features and 48
with `prepare,host-meaning`. Both the source-free and preparation-enabled
fixture libraries checked on `thumbv6m-none-eabi`.

I repeated the downstream final-binary comparison with Rust 1.95.0,
disabled dependency defaults, a live `no_std` entry point and panic abort.
Foundation's `ClockId` linked to an ARM ELF. Core's `ActionProgress::can_control`
and the finite Servient's `ReadResultSlot<u8>` each required a global
allocator. That is a packaging constraint for a heapless worker even when
the chosen operation uses an inline cell. The network tests used Host
sockets. Board RAM, latency and native I/O remain unmeasured. [Final-link comparison and recipe](../docs/work-packages/WP-700-integration.md#migration-and-integration-evidence)

### What PR #345 isolates

The suspended candidate compares the same mainline base with
[`ec88f8bd`](https://github.com/yushun1990/clinkz-wot/compare/c5e43064fae3280f6d46273dd5d520d5d33f9d06...ec88f8bd08e33e8c0c99bbf0600de3bd4efbcb2d).
It removes the footprint declaration, work argument and output wrapper from
the shared compiler, admits real Host storage fallibly and preserves the
original cursor or artifact on failure. The HTTP compiler now expresses its
lowering with one `compile` call. Host registration adapts it to `start`
and `step`, allocates a cursor slot and a separate program slot, and retains
the plan and candidate identity for the step. A resumable third-party compiler
needs a job owner. An immediate compiler can qualify the same inputs before
returning. Keep type erasure
where heterogeneous providers use it, and compare a direct call on the same
inputs before adopting the adapter as a common compiler interface.
[HTTP compiler](https://github.com/yushun1990/clinkz-wot/blob/ec88f8bd08e33e8c0c99bbf0600de3bd4efbcb2d/protocol-bindings/protocols/http/src/definition/preparation.rs) · [Adapters and storage](https://github.com/yushun1990/clinkz-wot/blob/ec88f8bd08e33e8c0c99bbf0600de3bd4efbcb2d/planning/src/binding_compiler.rs#L215)

The candidate also illustrates a representation choice. Its general
`ResolvedBindingInput` borrows a `ResolvedSemanticDocument` behind the
`std` feature. Its portable Property Read input comes from a logical plan
for one selected Form. A field preparer could lend equivalent facts from
bounded storage. An Action compiler may need several related Forms at once.
Define the semantic scope each compiler needs, then choose how long to lend
it and in what representation. [Compiler inputs](https://github.com/yushun1990/clinkz-wot/blob/ec88f8bd08e33e8c0c99bbf0600de3bd4efbcb2d/planning/src/binding_compiler.rs#L14)

Five regressions on the intermediate `d0281bdd` revision distinguish the
obligation to preserve from the mechanism that happened to expose it. The
corrected head contains regression cases. The observations below use the diff,
review and author follow-up as evidence about this candidate. [Review and corrections](https://github.com/yushun1990/clinkz-wot/pull/345#issuecomment-7475378852)

| Observation | Owner and design implication |
| --- | --- |
| A UDP executor could install a definition whose carrier could never hold the fixed result media label. | The actual worker must reject that structural mismatch before I/O. Body growth and later exhaustion still belong to the call. [UDP case](https://github.com/yushun1990/clinkz-wot/blob/ec88f8bd08e33e8c0c99bbf0600de3bd4efbcb2d/tools/architecture-fixtures/open-consumer/tests/integration.rs#L398) |
| An empty static Servient turn could start route setup. Retrying a refused compiler start could also exceed the original job's allowance. | The static driver owes a bounded turn, and an incremental job owns its cumulative effort through retries. A synchronous Host or offline compiler can enforce input and work bounds by a different algorithm. [Empty turn](https://github.com/yushun1990/clinkz-wot/pull/345#discussion_r4822082263) · [Refused starts](https://github.com/yushun1990/clinkz-wot/pull/345#discussion_r4822082265) |
| Re-requesting the same refused semantic loan allocated its arenas again. A long unused base could reject an absolute href. | The TD reader owns repeated resolution work. The applicable URI inputs determine what needs checking. A target's scratch limit has no bearing on an unused operand's WoT meaning. [Loan](https://github.com/yushun1990/clinkz-wot/pull/345#discussion_r4822082268) · [Base URI](https://github.com/yushun1990/clinkz-wot/pull/345#discussion_r4822082273) |

Even after the repairs, the Host report defaults to 128 entries and an
assessment to 1,024 native starts/polls. The author reports that 100 Properties
exhausted the latter default and prepared with 4,096, before any execution call.
That measures this search strategy. Reusing it as a limit on Thing size would
penalize an offline batch compiler and say little about a static device.
The portable first-match planner has separate prefix and operand bounds.
Discovery and the constrained reader still consume the ledger-backed walk.
Actions and Notifications still need joint control qualification. Preserve
the rollback, bounded-work and actual-worker cases in a successor. Decide
whether to carry over the cursor, wrapper and search strategy separately for
each caller. [Search settings and experiment](https://github.com/yushun1990/clinkz-wot/pull/345#issuecomment-7475378852) · [Remaining callers](https://github.com/yushun1990/clinkz-wot/blob/ec88f8bd08e33e8c0c99bbf0600de3bd4efbcb2d/docs/work-packages/WP-000-foundation.md#remaining-readers-after-the-finite-compiler-migration)

## What would change the recommendation?

- **How much preparation code to share.** Give the direct Host compiler, an
  offline constructor and a bounded field preparer an individual with a
  relative Form, a security alternative, a root operation and a continuing
  Action. Hold target capabilities and policy fixed. Compare effective
  meaning, chosen Forms, controllable branches and located refusals against
  an independently materialized TD. Count provider visits, scratch high-water
  mark, synchronous work and repeated lowering. If one callable implementation
  fits both dynamic environments and their failure contracts, use it. If a
  control loop needs to yield, introduce resumable state at that boundary.
- **How much execution code to share.** Run the same admitted interaction
  through a Host SDK and caller-owned driver with actual peers. Revoke a job
  with a reply outstanding, reuse its name, exhaust result storage and
  deliver a late completion. Compare effect, first cause, current disclosure,
  original reply ownership, sibling progress and last release. Timings and
  numbers of polls may differ. Exercise an Event with a reciprocal reply or
  a Query/Cancel pair before extending a Read result to continuing work. A
  shared driver that cannot express these outcomes should give way to a
  smaller reusable rule or independent drivers.
- **What firmware must carry.** Build a live source-free image for a named
  board alongside a build with on-device commissioning. Check the link
  dependencies, then measure flash, stack and RAM including SDK buffers,
  maximum drive time and cleanup under pressure. A successful library build
  or Host loopback run answers only part of this question. Likewise, measure
  the cloud worker with idle Thing count varied independently of active calls
  before claiming a fleet benefit.

Host HTTP/HTTPS can remain first delivery. Its next whole-Thing path can
exercise two Properties on different workers, with late incompatibility
refusing the entire registration before either peer sees traffic. Preserve
the source-free and field-prepared compositions in the design now. Board-specific
allocation, timing and protocol qualification follow the deployment that
claims them. If the discussion converges, assess any changed meaning against
the module dependency, TD, Preparation, Core, Binding, Foundation/time,
Servient and Discovery owners before migrating callers. In particular the
time amendment specifies concrete Rust surfaces today. Changing those would
require deliberate succession. Retire old registries, accounts and fixtures
as the last supported caller migrates, preserving their failure cases.
[Source map](../docs/spec/authority.toml) · [Time amendment](../docs/amendments/WP-100-time-domain-v1.md) · [Work packages](../docs/work-packages/index.toml)

### Questions for the Project Owner

- Which field deployment must accept a previously unknown individual TD
  while disconnected from a gateway or provisioning service? Its update
  frequency and tolerated service gap would set the first commissioning workload.
- Which board, native SDK, available RAM/flash and maximum interruption of
  the application loop represent the first constrained product? These set
  the qualification target and determine whether allocator-free firmware or
  bounded dynamic allocation is required for that release.
- Must separately upgraded tools and workers exchange prepared definitions
  across versions or vendors? That commitment would justify an interchange
  format, compatibility policy and related testing. A jointly built worker
  and provisioner can use a private format or generated code.

The proposal retains the enduring goals and complete-interface contract. These
questions concern deployment commitments and delivery order. The technical
choices about crate boundaries, Rust traits and cursor ownership can be made
against the comparisons above.
