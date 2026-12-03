# ClinkZ-WoT roadmap

The v1 target is a Rust Engine that consumes and exposes Things through
Properties, Actions, Events and described collections, with secure interactions,
client-side Discovery and Directory access, portable semantics and production
Host HTTP/HTTPS. Zenoh/pico and real embedded protocol and hardware
qualification have separate delivery horizons. [Product goals](docs/architecture/00-system-goals-and-context.md)

An application should be able to discover a pump, consume its complete
interface, and expose a gateway whose pressure Read calls the pump. Each Thing
remains manageable by name. The gateway can construct its individual TD when a
client asks for it. A held reply on either leg must leave other work able to
progress. [ADR-0026](docs/ADRs/0026-complete-interface-admission.org) · [End-to-end flows](docs/architecture/10-primary-data-flows.md)

## Capability coverage

| Existing evidence | Remaining capability |
| --- | --- |
| Finite Consumer definitions can run after the TD and compiler are dropped. Independent Bindings exercise Form preference, ambiguity and explicit Action control tuples. [Finite selection](docs/evidence/independent-finite-preparation.md) · [Actions](docs/evidence/consumer-action-composition.md) | Ordinary admission of every described obligation as one coherent interface, including reply-conditioned controls and successful result presentation. |
| HTTP/HTTPS Discovery retrieves direct TDs and Directory pages with bounded navigation and separately authorized device use. [Client evidence](docs/evidence/remote-discovery.md) | Carry applicable retrieval origin through use. Derive trusted individual model variants and compare them with independently materialized TDs. |
| HTTP exercises finite Properties, native root Reads/Writes, Action status, described responses and selected security combinations. [Root Writes](protocol-bindings/protocols/http/tests/write_multiple_properties.rs) · [Response branches](docs/evidence/td-responses.md) · [Security](docs/evidence/security-composition.md) | Directional data, exact destination and credential audience, and fresh decisions on response-derived effects and disclosure. |
| Host finite Producers serve at an assigned endpoint. Caller-owned Reads retain original reply slots. A shared HTTP listener isolates exact routes across replacement. [Publication](docs/evidence/finite-producer-publication.md) · [Shared listener](docs/evidence/producer-shared-http-listener.md) | Closed exposure from authored or completed descriptions, native shared ingress, on-demand TDs, and suspended behaviors with independently settling child calls. |
| Downstream conversations exercise Event selection, root members, original replies and independent stop. [Notification evidence](docs/evidence/consumer-notification-composition.md) | Demand-driven handoff, isolated emission cleanup, two-ended callback control and SDK-backed broker qualification. |
| HTTP Read reuses lowering in both roles. Mixed Host turns and caller-owned finite/Action execution have scoped evidence. [Consumer reuse](docs/evidence/consumer-execution-reuse.md) · [Producer reuse](docs/evidence/producer-preparation-reuse.md) · [Caller-owned Actions](docs/evidence/continuing-action-runtime-independence.md) | Independently share descriptive meaning, executable definitions, behavior and compatible facilities. Measure the ordinary turn and qualify equivalent lifetimes on each supported profile. |

## Engineering priorities and dependencies

1. **Establish the individual interface and admit it as a whole.** Start with
   independently authored TDs on the existing finite Consumer and a downstream
   Binding. Correct the standard context pair and distinguish an unusable
   required operation from an unused fallback. Strict admission, bounded
   inspection and actual peer use provide the first observable boundary.
   Use the same effective source facts for Discovery provenance and trusted TM
   completion. Each source path can progress on its own inputs.
   [TD](docs/work-packages/WP-100-core.md) · [Preparation](docs/work-packages/WP-200-planning.md) · [Discovery](docs/work-packages/WP-500-discovery.md)
2. **Carry a prepared interaction to its actual effect.** Extend independent
   target preparation to Notifications and Producers. Qualify the real worker
   before admitting the individual. Use fixed, instance-bound, call-supplied
   and response-derived operands where each becomes known. Directional values
   and current authority at the actual audience enable dynamic Action controls
   and two-ended callback control. A complete admission needs a path for every
   applicable later choice on the original work.
   [Binding handoffs](docs/work-packages/WP-300-bindings.md) · [Preparation contracts](docs/spec/planning.md)
3. **Expose and compose Things on real facilities.** An authored TD or a
   completed model and Binding contributions determine what must be served.
   Native matching and a closed local commit establish the recipients, public
   communication facts and behavior. Those facts enable on-demand TD
   construction. Accepted inbound work and a separately authorized outbound
   call enable a suspended Producer behavior. Scoped management, capacity,
   rollback and local retirement travel with the first working slice of each.
   [Servient](docs/work-packages/WP-400-servient.md) · [Owner-backed capacity](docs/work-packages/WP-000-foundation.md)
4. **Measure reuse and qualify deployment.** Compare fresh specialization
   with checked reuse against a materialized TD and the normal deployment
   turn. Vary idle Things independently of active work. Compare Host driving
   with source-free caller-owned storage and supplied time. Retire superseded
   APIs, accounting and generated tables as their last consumers migrate.
   Whole-project removal follows these cutovers. Real Binding I/O, checked
   source-free builds and independent review join the foundation evidence.
   [Integration](docs/work-packages/WP-700-integration.md)

### Notification migration

Neutral or downstream handoff can proceed alongside TD work and independent
Preparation. It supplies the demand, original reply and separate control
needed by a callback or an SDK-backed MQTT Binding. The callback also needs
qualified setup, actual-destination authority, Producer admission and isolated
delivery failure. MQTT requires a real broker and independent client. Both
handwritten roles have been withdrawn. Neither delivery requires the other.
[Callback evidence](docs/work-packages/WP-300-bindings.md#two-ended-callback-evidence) · [MQTT qualification](docs/work-packages/WP-600-protocol-bindings.md#mqtt-withdrawal-and-sdk-qualification)

### Production delivery

Extend concrete Bindings during foundation work where actual I/O can falsify
a semantic or ownership claim. Qualify the advertised Host HTTP/1.1 and HTTPS
envelope, webhook hosting, proxy use, authenticated notification profiles and
sustained mixed-role workloads for the deployment that offers them. Strict
wire ingestion has its own input contract and qualification. Deployment owns
external TD hosting and Directory synchronization. The baseline permits a
service gap when replacing an exclusive route. A v1 promise of uninterrupted
service through failed replacement remains an Owner product decision.
[Protocol delivery](docs/work-packages/WP-600-protocol-bindings.md) · [Strict ingestion](docs/ADRs/0020-strict-json-value-decoding.org) · [Local publication](docs/spec/runtime-safety.md#producer-publication)

## Milestones

| Milestone | Status | Completion boundary |
| --- | --- | --- |
| M0 — Repository-grounded governance | CLOSED | Stable ownership and recoverable Git/remote workflow |
| M1 — Architecture authority and closure | IN_PROGRESS | One revision, explicit predecessor dispositions, authority checks and independent review |
| M2 — Foundation and semantic Core/TD | IN_PROGRESS | Effective individual TD/TM semantics, directional data/security, original work, bounded owner-backed storage and time |
| M3 — Preparation | IN_PROGRESS | Whole-interface coverage on a specified target, actual compatibility at admission, independent construction and checked reuse |
| M4 — Binding capability/lifecycle | IN_PROGRESS | Independent compiler/execution, native controls, recipient and reply attribution, physical release |
| M5A — Servient runtime | IN_PROGRESS | Scoped management, complete exposure, public description facts, composed dispatch and original-work settlement |
| M5B — Discovery client | IN_PROGRESS | Bounded authorized introduction/exploration, applicable source provenance and independently usable results |
| M5C — Host HTTP/HTTPS production | OPEN | Independent peers, security, lifetimes and sustained use for the advertised delivery envelope |
| M6 — Integration/conformance | OPEN | Joined public capability, profile, interoperability, measured resource/performance and removal evidence |
| M7 — v1 release | OPEN | Independent technical release acceptance after M6 |
