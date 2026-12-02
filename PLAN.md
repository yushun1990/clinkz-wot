# ClinkZ-WoT roadmap

The v1 delivery target is a Rust Engine that consumes and exposes Things through
Properties, Actions, Events and described collections, with secure interactions,
client-side Discovery/Directory, portable shared semantics and Host HTTP/HTTPS
production delivery. Zenoh/pico and real embedded protocol and hardware
qualification have separate delivery horizons. [Enduring product goals](docs/architecture/00-system-goals-and-context.md)

## Delivery strategy

One application should be able to publish independent Things on a shared service,
consume complete interfaces through unrelated Bindings, and continue working
while earlier results await collection. The target includes independent
Preparation, source-free execution and original-work retirement on Host and
constrained deployments. [Architecture](docs/design.md)

During Engine convergence, extend Bindings only as far as needed to validate
specific Engine or SPI claims against representative native behavior and
failure. Comprehensive production Binding development follows its existing
milestone, including [M5C for Host HTTP/HTTPS](#milestones).

### Capability coverage

| Capability | What an application can exercise | Remaining foundation work |
| --- | --- | --- |
| Consumer choice and instance authority | A managed Host Consumer can retain named finite mappings and use a separate call pool. Finite preparation selects per operation in TD Form order and can inspect unused alternatives separately. Continuing Actions choose a compatible Invoke/Query/Cancel tuple in Form order. Events can select either of two independent Bindings. Both continuing searches account for competing providers under one effective configuration. [Managed Consumer](servient/finite/src/consumer_managed.rs) · [Finite selection](planning/src/open_consumer/finite.rs) · [HTTP Query Form orders](protocol-bindings/protocols/http/tests/action_consumer.rs) · [Event selection](tools/architecture-fixtures/open-consumer/tests/event_selection.rs) | Whole-interface admission and notification preparation against independent target capabilities remain open. |
| Producer publication | An application supplies a TD, behaviors and policy. Linked finite services assemble the selected members. The Host qualifies the actual final address and every advertised operation before opening ingress. An assigned-endpoint loser releases its socket and returns the original handlers. [Public Host](servient/src/host_producer.rs) · [Wire and contention evidence](docs/evidence/finite-producer-publication.md) | Continuing Actions use the composed caller with explicitly assembled participants. [HTTP Action Producer](protocol-bindings/protocols/http/tests/action_producer.rs) |
| Finite Properties and collections | Both roles execute HTTP Read/Write and root ReadAll, ReadMultiple, WriteAll and WriteMultiple. Direct verified HTTPS supports selected data and security combinations. With shared Host capacity an expired, accepted HTTP PUT can release its connection while the same Thing and a sibling keep serving and the caller keeps its outcome. [Root ReadMultiple](protocol-bindings/protocols/http/tests/read_multiple_properties.rs) · [Root WriteMultiple](protocol-bindings/protocols/http/tests/write_multiple_properties.rs) · [Structured values](docs/evidence/structured-dataschema.md) · [Composed security](docs/evidence/security-composition.md) · [Retirement over HTTP](protocol-bindings/protocols/http/tests/support/accepted_timeout.rs) | HTTP serves one native exchange per finite participant. The caller-owned Read supports multiple active replies on one member. Per-effect credential and data-direction work continues. [Independent reply retirement](servient/finite/tests/borrowed_producer.rs) |
| Continuing Actions | HTTP Invoke, Query and Cancel retain the original invocation across exchanges. QueryAllActions observes a root inventory with per-invocation identity, output and visibility. A source-free Consumer can drive an invocation with caller-owned storage. [HTTP root status](protocol-bindings/protocols/http/tests/query_all_actions.rs) · [Caller-owned Action](docs/evidence/continuing-action-runtime-independence.md) | Producer retention reads process time. The aggregate walk must bound handle construction as well as lookup. |
| Observations and Events | Neutral and downstream Bindings exercise logical observations and subscriptions, independent stop and cleanup, and member-specific Event validation and replies. [Consumer notification evidence](docs/evidence/consumer-notification-composition.md) | The accepted handoff, isolated emission cleanup, two-ended callback and SDK-backed MQTT qualification have separate implementation work. [Notification migration](#notification-migration) |
| Definition reuse and deployment | Compatible HTTP Reads in both roles can reuse prepared instructions. Mixed Host turns drive both roles. Caller-owned Consumers execute Read and continuing Action. An endpoint-specialized Host Action definition can install on independent executors. A caller-owned Producer serves a trusted final Read with supplied storage, time and manual progress. [Consumer reuse](docs/evidence/consumer-execution-reuse.md) · [Producer reuse](docs/evidence/producer-preparation-reuse.md) · [Finite deployments](docs/evidence/finite-producer-publication.md) | Costs on the ordinary deployment turn, cross-endpoint reuse in a second Binding, and caller-owned notification lifetimes remain open. |

## Engineering priorities and dependencies

### Retire the superseded resource architecture

Complete the ownership and bounded-progress migration before expanding interaction
coverage. The finite Producer already demonstrates closed acquisition, rollback
and individually retired replies. Its Host preparation and composed participants
still use legacy accounting. The remaining dependencies determine the order.
[Accepted migration](workspace/0133-resource-management-proposal.md#disposition-of-308-and-the-roadmap) · [Owner and progress contracts](docs/spec/foundation.md)

1. **Finite Consumer Read convergence.** Host Reads use the same finite calls
   as Write and the collection operations. Source-enabled Host preparation and
   source-free mappings share that execution path. Caller-owned Reads lend
   prepared meaning and keep their typed result slot through disposal. The
   restricted Read façade, schema-2 policy and inline compiler are retired.
   Shared Host outstanding-call, response, scratch and cleanup accounts still
   cover multiple families. Host registration and preparation still consume
   footprint and artifact declarations. The remaining route-stage plan adapter
   serves Producer paths.
   [Host execution](servient/finite/src/consumer.rs) · [Caller-owned evidence](docs/evidence/constrained-finite-execution.md)
2. **Continuing and published work.** Consumer Invoke/Query/Cancel share bounded
   progress and independently backed exchange, continuation and result ownership
   on Host and caller-owned paths. Migrate notification conversations in the
   [cutover order](#notification-migration). Migrate Producer candidate,
   invocation, delivery and reply owners with their Bindings and deployment loops. Secure real continuation, correlation, reply and handoff
   storage before effects. Drive local retirement under saturation and distinguish
   isolated cleanup failure from lost ingress. Shared access and validation work
   declarations still serve notifications or preparation. Delete them with their
   last consuming chain, along with the remaining per-family credit factories.
   [Action execution and evidence](docs/evidence/continuing-action-runtime-independence.md)
3. **Preparation and Discovery.** Move TD traversal, Planning search and Discovery
   retrieval to the jobs that repeat visits, delegate, rewind or retry. Bound
   per-turn visits and cumulative work through exhaustion. Preserve page, byte,
   deadline and input ownership limits. Distinguish configured capacity limits,
   actual storage demand and advance-availability guarantees. Retire unnecessary
   maximum-capacity preallocation. Use bounded, demand-based Host allocation and
   caller-supplied constrained storage. Back each advance-availability guarantee
   with actual supply held by its owner. This also releases dependencies of the
   finite Producer staging and Consumer registration paths.
   [Independent Preparation and Execution](#independent-preparation-and-execution) · [Cost and scale validation in #298](https://github.com/yushun1990/clinkz-wot/issues/298)
4. **Shared quotas and final removal.** At each cutover identify the promised
   participants, unit and last holder. Conserve any retained aggregate across
   old and new participants, including taken results, through their final
   release. Where availability is promised in advance, hold actual supply at
   its owner and exercise the same path with the remaining pool exhausted. Retire obsolete ceilings at their last caller. Remove the flat
   resource profiles, global work classes and budgets, generic reservations,
   footprint declarations, generators, overlays and digest checks as their
   consumers disappear. [Quota cutover](docs/spec/foundation.md) · [Package dependencies](docs/work-packages/index.toml)

**Retirement is complete** when supported public paths, examples, fixtures,
benchmarks, build features and CI compile and run without the superseded APIs,
generated tables or work factories. Current specifications and public inventories
must describe the enforcing owners. Verify real Host and independent Binding I/O,
caller-owned execution and the no-pointer-atomics build, bounded callbacks and
refusal of unsupported reentry, job exhaustion, first cause and late evidence,
and reuse after final release.
For each continuing shared ceiling, test last-unit contention with a held result.
Review that evidence and the execution-only dependency graph at one revision.
[Runtime safety](docs/spec/runtime-safety.md) · [Integration obligations](docs/work-packages/WP-700-integration.md)

### Notification migration

Both handwritten MQTT roles have been withdrawn before the first incompatible
Notification SPI change. Neutral and downstream tests carry forward portable
regressions. MQTT availability resumes after SDK qualification against the
retained broker scenarios. [Cutover and SDK acceptance cases](docs/work-packages/WP-600-protocol-bindings.md#mqtt-withdrawal-and-sdk-qualification)

Migrate the retained Consumer and Producer handoffs over Binding-owned ingress,
including independent progress, original replies and backed terminal evidence.
Establish delivery failure isolation on a neutral or downstream owner. The
two-ended callback then joins the applicable handoff, setup/control selection,
actual-destination authority and Producer admission. The SDK-backed MQTT
mapping qualifies broker delivery in both roles against a real broker and an
independent client. The callback can proceed through its own prerequisites
during the MQTT gap. A representative notification/response on caller-owned
storage supplies the constrained profile evidence. Independent Preparation
continues on its own dependencies. [Runtime acceptance cases](docs/work-packages/WP-400-servient.md#raw-consumer-notification-conversation) ·
[Profile evidence](docs/work-packages/WP-700-integration.md#migration-and-integration-evidence)

### Independent Preparation and Execution

The Host finite Consumer and continuing Consumer Actions provide scoped
evidence for preparing before execution and using compatible actual services.
The remaining foundation work includes whole-interface coverage, independent
notification and Producer preparation, checked model-derived instantiation
and dynamic control operands. Assess source-free execution on the intended
deployment. [Preparation contracts](docs/spec/planning.md) ·
[Finite evidence](docs/evidence/independent-finite-preparation.md) ·
[Continuing Action evidence](docs/evidence/consumer-action-composition.md)

### Qualify the interaction through its first effect

Exercise ordinary whole-interface admission on independent TDs and trusted model
variants, including incompatible controls on the same invocation. Correct the
standard TD context-pair defect, model completion and preservation of the
applicable retrieval origin. Exercise generation versus receipt with the same
object bytes, and authorize the actual target, next hop and credential audience
after reentry or a newly learned destination.
[Interaction semantics](docs/spec/interaction-core.md) · [TD semantics](docs/spec/td.md)

### Carry admitted work across exchanges

- **Continuing Actions.** Claim the invocation and initiating reply before
  handler entry. Secure wire correlation when the mapping promises an
  addressable identity, later control or root status lookup. Query and Cancel
  use the original mapping and fresh permission. Under saturation local close
  can retire the original exchange and preserve a late value for authorized,
  validated handoff. Use the supplied monotonic clock for Producer retention
  and bound the aggregate inventory walk, including handle construction. [Core driver](core/src/execution/action.rs) · [Producer store](servient/finite/src/action.rs)
- **Failure isolation for deliveries.** Extend the finite Producer’s isolated
  reply cleanup and required-member loss cases to notification emissions using
  a neutral or downstream Binding. Carry the broker cases into SDK qualification.
  Preserve each delivery's first cause, native effect, cleanup
  error and backing through physical retirement and result disposal. A peer can
  receive the Event, cleanup can fail and then recover, and the same healthy
  Thing must still emit. A failed subscription
  can close its own conversation. Actual loss of a required installed member
  must fence its original publication as soon as the loss is observed, even
  by an emission. A damaged shared stream fences its dependents while an
  independent service continues. Migrate the Binding and Servient handoffs
  together under the delivery failure contract.
  [Emission ownership](servient/finite/src/notification_publication.rs) · [Runtime Safety](docs/spec/runtime-safety.md)
- **Two-ended subscriptions.** Join qualified setup, control and destination
  permission to exact Producer publication, funded admission and delivery
  isolation. The Consumer offers its callback address. The Producer can deny
  it or accept a funded obligation and return the ID used
  for separately authorized cancellation. A missing or malformed ID preserves
  remote uncertainty. Validate the occurrence and any application reply with
  their own target, authority and owner. A delayed cancellation must leave a
  same-subscriber successor on the same route able to receive and stop with its
  own ID. Retain broker-owned fan-out even with zero Engine subscribers, one
  root control across distinct members and refusal when required source
  evidence is unavailable. Exercise the notification and its response with both
  caller-owned storage and Host driving. [Producer sources and subscriptions](docs/spec/interaction-core.md#producer-sources-and-subscriptions) · [Two-ended callback evidence](docs/work-packages/WP-300-bindings.md#two-ended-callback-evidence)

### Measure staging and reuse on the public paths

On the public paths, stage concurrent candidates and measure actual allocator
backing at peak, after commit and while results are held. Record headroom for
advertised quotas, useful completions and local retirements per bounded turn.
Candidate, serving instance, accepted work and shared service release at their
respective last use. [Resource ownership](docs/spec/foundation.md)

Measure compilation reuse as soon as a mapping's invariant inputs are known.
Compare fresh specialization with checked reuse on HTTP and a worthwhile second
mapping, for example MQTT root Event member/filter instructions bound to
different prefixes. Count actual lowerings and per-instance affordance visits. Compare source-to-ready work,
peak and retained backing, warm dispatch and the ordinary deployment turn for
one and many instances. Hold active work fixed while varying idle Things.
Use the comparison to decide where specialized mappings or indexes pay for
themselves. [Measured HTTP baseline](docs/evidence/consumer-execution-reuse.md#measured-costs-and-benefit) · [Dependencies of reuse](docs/architecture/30-compiled-plan-lifecycle.md)

Foundation completion includes joined public paths, consistent domain contracts,
representative Host and caller-owned execution, and independent review of the
execution-only dependency graph and the supported no-pointer-atomics build.
[Public caller census](docs/reviews/review-11-engine-architecture-audit.md#public-api-and-caller-census) · [Work-package dependencies](docs/work-packages/index.toml)

After resource retirement, product webhook hosting, proxy support,
authenticated notification profiles, strict ingestion and sustained workload
qualification require evidence for the advertised deployment. The selected
baseline permits a service gap for an exclusive route that must close before
replacement. A v1 commitment to continuous service through failed replacement
is an open product decision. [Discovery client evidence](docs/evidence/remote-discovery.md) · [Local replacement contract](docs/spec/runtime-safety.md#producer-publication)

## Milestones

| Milestone | Status | Completion boundary |
| --- | --- | --- |
| M0 — Repository-grounded governance | CLOSED | Stable ownership and recoverable Git/remote workflow |
| M1 — Architecture authority and closure | IN_PROGRESS | One revision, explicit prior dispositions, checks and independent review |
| M2 — Foundation and semantic Core/TD | IN_PROGRESS | Shared semantics, data/security, owner/work/time and supported profiles |
| M3 — Preparation | IN_PROGRESS | Actual pairing, pure/deferred construction, coverage and reuse obligations |
| M4 — Binding capability/lifecycle | IN_PROGRESS | Open native facets, recipient authority and physical retirement |
| M5A — Servient runtime | IN_PROGRESS | Logical publication, dispatch, accepted work and cleanup |
| M5B — Discovery client | IN_PROGRESS | Bounded trusted retrieval/continuation and exact client scope |
| M5C — Host HTTP/HTTPS production | OPEN | Real supported mapping and security/lifetime qualification |
| M6 — Integration/conformance | OPEN | Joined capability, profile, resource/performance and removal evidence |
| M7 — v1 release | OPEN | Independent technical release acceptance after M6 |
