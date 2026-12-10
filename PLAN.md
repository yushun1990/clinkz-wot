# ClinkZ-WoT roadmap

The v1 target is a Rust Engine that consumes and exposes Things through
Properties, Actions, Events and described collections, with secure interactions,
client-side Discovery and Directory access, portable semantics and production
Host HTTP/HTTPS. Zenoh/pico and real embedded protocol and hardware
qualification have separate delivery horizons. [Product goals](docs/architecture/00-system-goals-and-context.md)

Develop the Engine first. Prioritize complete WoT interaction semantics, the
protocol-neutral application API, an SPI for independently authored Bindings, and
independently deployable Preparation and Execution. Use the smallest
representative Binding or downstream fixture that can challenge each capability.
Use actual peers, SDKs or devices when the claim depends on their behavior.
Extend a concrete Binding during this work only to validate an Engine capability
or to expose and correct a specific architectural deficiency. Production
hardening and wider protocol coverage follow the Engine foundation and its
application capabilities.

An application should be able to discover a pump, consume its complete
interface, and expose a gateway whose pressure Read calls the pump. Each Thing
remains manageable by name. The gateway can construct its individual TD when a
client asks for it. A held reply on either leg must leave other work able to
progress. [ADR-0028](docs/ADRs/0028-capability-oriented-engine-composition.org) · [End-to-end flows](docs/architecture/10-primary-data-flows.md)

## Capability coverage

| Existing evidence | Remaining capability |
| --- | --- |
| Finite Consumer definitions can run after the TD and compiler are dropped. Independent Bindings exercise Form preference, ambiguity and explicit Action control tuples. [Finite selection](docs/evidence/independent-finite-preparation.md) · [Actions](docs/evidence/consumer-action-composition.md) | Ordinary admission of every described obligation as one coherent interface, including reply-conditioned controls and successful result presentation. |
| HTTP/HTTPS Discovery retrieves direct TDs and Directory pages with bounded navigation and separately authorized device use. [Client evidence](docs/evidence/remote-discovery.md) | Carry applicable retrieval origin through use. Derive trusted individual model variants and compare them with independently materialized TDs. |
| HTTP exercises finite Properties, native root Reads/Writes, Action status, described responses and selected security combinations. [Root Writes](protocol-bindings/protocols/http/tests/write_multiple_properties.rs) · [Response branches](docs/evidence/td-responses.md) · [Security](docs/evidence/security-composition.md) | Directional data, exact destination and credential audience, and fresh decisions on response-derived effects and disclosure. |
| Host finite Producers serve at an assigned endpoint. Caller-owned Reads retain original reply slots. A shared HTTP listener isolates exact routes across replacement. [Publication](docs/evidence/finite-producer-publication.md) · [Shared listener](docs/evidence/producer-shared-http-listener.md) | Closed exposure from authored or completed descriptions, native shared ingress, on-demand TDs, and suspended behaviors with independently settling child calls. |
| Downstream conversations exercise Event selection, root members, original replies and independent stop. [Notification evidence](docs/evidence/consumer-notification-composition.md) | Demand-driven handoff, application-originated Property changes and Events across committed paths, isolated cleanup and two-ended application replies. |
| HTTP Read reuses lowering in both roles. Mixed Host turns and caller-owned finite/Action execution have scoped evidence. [Consumer reuse](docs/evidence/consumer-execution-reuse.md) · [Producer reuse](docs/evidence/producer-preparation-reuse.md) · [Caller-owned Actions](docs/evidence/continuing-action-runtime-independence.md) | Independently share descriptive meaning, executable definitions, behavior and compatible facilities. Measure the ordinary turn and qualify equivalent lifetimes on each supported profile. |

## Engineering priorities and dependencies

Use the application-facing blueprint to define the ordinary calls and their
outcomes before implementing the remaining capabilities.

1. **Make one complete Host Consumer Thing usable by name.** The caller
   supplies one individual TD and deployment. After dropping its view, it
   recovers the Thing by scoped name and reads either Property over its HTTP
   or UDP peer. Qualify both workers and their progress on the same async
   façade. Deliver direct HTTP compilation, effective TD rules and located
   refusal for these Reads. With zero optional report capacity both Reads
   succeed. A late worker incompatibility yields no candidate traffic,
   preserves a vacant key or coexisting incumbent, and returns the inputs for
   a compatible retry. Migrate the preparation and registration callers used
   by this slice and retire obsolete mechanisms at their last supported use.
   Follow with a Read and an explicit continuing Action on one registration.
   Qualify joint control compatibility, scheduling and independent retirement
   on the original job before exposing that mixed-family handle. Allow the
   worker to service Cancel during Query retirement or qualify a serviceable
   serial schedule.
   [TD](docs/work-packages/WP-100-core.md) · [Preparation](docs/work-packages/WP-200-planning.md) · [Scoped management](docs/work-packages/WP-400-servient.md#manage-a-thing-by-name)
2. **Carry a prepared interaction to its actual effect.** Extend independent
   target preparation to Notifications and Producers. Qualify the real worker
   before admitting the individual. Use fixed, instance-bound, call-supplied
   and response-derived operands where each becomes known. Check generated
   data with the first Write, Action input or Event response that sends it.
   Extend explicit Action controls to reply-derived targets using the
   actual-audience authorization decision directly, without waiting on
   unrelated directional-data cases. Two-ended callback control uses that
   destination decision, demand-driven Consumer handoff, Producer admission
   with a return path for advertised application replies, and isolated reply
   retirement. A complete admission needs a path for every applicable later
   choice on the original work. Use the observed HTTP body-allocation failure
   to exercise preservation of a classified response through public settlement.
   Strict wire ingestion can start with its literal input corpus and compare
   shared TD semantics when both entries are available.
   [Strict ingestion](docs/ADRs/0020-strict-json-value-decoding.org) ·
   [HTTP case](docs/work-packages/WP-600-protocol-bindings.md#host-httphttps) ·
   [Binding handoffs](docs/work-packages/WP-300-bindings.md) · [Preparation contracts](docs/spec/planning.md)
3. **Expose and compose Things on real facilities.** An authored TD or a
   completed model and Binding contributions determine what must be served.
   Native matching and a closed local commit establish the recipients, public
   communication facts and behavior. Those facts enable on-demand TD
   construction. A finite gateway can deliver forwarding once it can retain
   the inbound reply, issue a separately authorized outbound Read and settle
   both legs. By-name child replacement exercises the gateway's actual facility
   pairing. Scoped management, capacity, rollback and local retirement travel
   with the first working slice of each.
   The existing exact HTTP route already supports work on physical retirement
   before result handoff.
   [Servient](docs/work-packages/WP-400-servient.md) · [Owner-backed capacity](docs/work-packages/WP-000-foundation.md)
4. **Measure reuse and qualify deployment.** Compare fresh specialization
   with checked reuse against a materialized TD under equivalent relevant
   target and policy assumptions on the normal deployment turn. Vary idle Things
   independently of active work. Trusted model comparison uses individual TD
   semantics. Discovery can independently exercise relative Form resolution
   with the applicable document URI of a retrieved TD. Exercise source-free fleet
   installation, a statically paired operation and optional on-device
   commissioning using their natural APIs. Preserve the execution dependency
   boundary from the first public slice. Implement and qualify each deployment
   as its product workload calls for it. Defer broad allocator-free
   migration until a deployment requires it. Any guaranteed capacity belongs
   to the specific deployment and suppliers that offer it. Retire
   superseded APIs, accounting and generated tables as
   their last consumers migrate. Real Binding I/O, checked
   source-free builds and independent review join the foundation evidence.
   [Integration](docs/work-packages/WP-700-integration.md) · [Discovery](docs/work-packages/WP-500-discovery.md)

### Notification migration

The demand, original reply and control handoff can proceed alongside TD work
and independent Preparation. Exercise attributable item rejection on both
sides of transfer, isolated required-reply retirement on the same continuing
subscription, and loss of continuing authority or continuity on the native
path as part of that handoff. Use independent Binding fixtures for a read-only
Property change, one Event submission per distinct committed outward facility,
and mixed outcomes through report failure. Each Binding owns native distribution,
confirmation and protocol retransmission.

One reply-capable facility can exercise Consumer replies reaching original
Producer behavior after local publication. Its dependencies are destination
authority, both directional handoffs, closed Producer admission and isolated
reply retirement. Qualify the application calls and SPI with a controlled
two-ended exchange. A webhook peer can exercise the actual callback destination.
Host and caller-owned deployments can also exercise demand, sibling progress
and retirement with their own drivers. [Callback evidence](docs/work-packages/WP-300-bindings.md#two-ended-callback-evidence)

### Production delivery

Host HTTP/1.1 and HTTPS remain the first production Binding target (M5C).
Qualify its advertised envelope with independent peers, including webhook
hosting, proxy use, authenticated notifications and sustained mixed-role use
where offered. The SDK-backed MQTT successor has its own two-role broker and
independent-client qualification. A targeted SDK experiment can inform an
earlier Engine decision when it depends on native queueing or completion.
The full MQTT matrix belongs to delivery of those roles.
[MQTT qualification](docs/work-packages/WP-600-protocol-bindings.md#mqtt-withdrawal-and-sdk-qualification)

Deployment owns external TD hosting and Directory synchronization. Uninterrupted
replacement is qualified only by deployments that explicitly offer it and can supply the
necessary overlap or handoff. The baseline permits an authorized service gap
at an exclusive route.
[Protocol delivery](docs/work-packages/WP-600-protocol-bindings.md) · [Local publication](docs/spec/runtime-safety.md#producer-publication)

## Milestones

M2 through M5B can reach their Engine objectives while M5C is open. M6 joins
those public capabilities with the production Host HTTP/HTTPS delivery for v1.

| Milestone | Status | Completion boundary |
| --- | --- | --- |
| M0 — Repository-grounded governance | CLOSED | Stable ownership and recoverable Git/remote workflow |
| M1 — Architecture authority and closure | IN_PROGRESS | One revision, explicit predecessor dispositions, authority checks and independent review |
| M2 — Foundation and semantic Core/TD | IN_PROGRESS | Effective individual TD/TM semantics, directional data/security, original work, bounded owner-backed storage and time |
| M3 — Preparation | IN_PROGRESS | Whole-interface coverage on a specified target, actual compatibility at admission, independent construction and checked reuse |
| M4 — Binding capability/lifecycle | IN_PROGRESS | Independently authored compiler and execution roles exercise substitution, native controls, recipient and reply attribution, and physical release through the SPI |
| M5A — Servient runtime | IN_PROGRESS | Scoped management, complete exposure, public description facts, composed dispatch and original-work settlement |
| M5B — Discovery client | IN_PROGRESS | Bounded authorized introduction/exploration, applicable source provenance and independently usable results |
| M5C — Host HTTP/HTTPS production | OPEN | Independent peers, security, lifetimes and sustained use for the advertised delivery envelope |
| M6 — Integration/conformance | OPEN | Joined public capability, profile, interoperability, measured resource/performance and removal evidence |
| M7 — v1 release | OPEN | Independent technical release acceptance after M6 |
