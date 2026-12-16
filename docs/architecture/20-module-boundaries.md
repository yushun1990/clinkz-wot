# Module boundaries and dependencies

| Responsibility | Inputs, decisions and outputs |
| --- | --- |
| TD / TM | Interprets the selected source in context. Resolves shared WoT semantics or derives an individual interface from an authoritative model, options and completion values. Makes the same meaning available to Preparation and TD construction. |
| Discovery | Provides independently usable Introduction and authorized Exploration. Returns descriptions or selection evidence with applicable origin and provenance. Owns its retrieval work. |
| Preparation (Planning) | Establishes complete semantic coverage for the specified target. Coordinates Binding Compilers and resolves genuine alternatives under deployment policy. Produces or reuses executable definitions with explicit remaining conditions. |
| Core | Defines which operation and data role are involved, which original work owns a right or effect, and what can be observed or done next. |
| Foundation | Supplies checked clock and identity primitives to participants that use them. Each resource owner bounds its own growth, work and release. |
| Servient | Admits and manages logical Things and actual work. Binds operands and compatible facilities, commits local exposures, enforces lifecycle and applicable restrictions on effects and disclosure, dispatches captured behavior and sees accepted obligations through settlement. Its application façade can compose Discovery and Preparation. |
| Binding Compiler | Interprets its protocol, payload and platform conventions for the supplied semantic scope. Establishes exactly what it can realize on the target and builds Binding-owned native entries. May consider related Forms together. |
| Binding Execution | Uses those entries with actual facilities. Owns native addressing, matching, correlation, distribution, confirmation, protocol retransmission, I/O, progress and physical retirement. Supplies attributable evidence, original reply rights and incoming application response values where the mapping offers them. |
| Application / deployment | Chooses description sources, trust, Binding implementations, facilities, preferences and the progress/storage environment. Supplies behavior and instance context. Owns identity, tenancy, business authorization, delegation, redistribution, fleet provisioning and external publication policy. |

The application can keep management and full Thing views private. A fixed
grant can be inherent in the call. The Engine trusts linked code to honor
its SPI and enforces the boundaries between independently supplied inputs.
Only actual dependencies require coordination. A shared pool protects
progress for its users across registrations. The composer qualifies the
promised workflow across pools. [Assignment](../spec/planning.md#independent-preparation-and-execution)

Each participant enforces the resources it supplies. The composer can establish
a joint lifetime condition for two facilities without exposing their allocators
to Core. A deployment promising a cross-Binding tenant quota must supply an
owner for that quota. A call using an existing native receipt needs no second
account or queue. [Owner boundaries](../spec/foundation.md)

`MOD-DEPS-001`: The execution dependencies point toward Core and the native
facilities. Select source handling, preparation location, Binding roles, actual
facilities, storage and progress independently. Derive each application's
natural implementation before choosing common code. Reuse requires compatible
inputs, results, custody and driving. Semantic agreement alone requires no
shared Rust dependency, data type, trait or transition function. In the graph,
`A → B` means A needs B's contract wherever that handoff is present.

```text
Core                         → Foundation
TD / TM                      → Core, Foundation
Discovery                    → TD, selected discovery clients
Preparation                  → TD, Core, Binding Compiler contract
Concrete Binding Compiler    → preparation contract, TD semantics, its native definition types
Concrete Binding Execution   → Core, its native definition types, selected facilities
Servient execution           → Core, Foundation, supplied Binding Execution capabilities
Servient integrated façade   → execution, selected Preparation and Discovery capabilities
Application / deployment     → the capabilities it composes
```

| Application | Components that run there | Where other responsibilities are discharged |
| --- | --- | --- |
| Ordinary Host | Integrated Servient, TD reader, direct preparer, selected Bindings and SDK | Discovery can supply the source. The application can await a named operation on its own event loop. |
| Fleet worker | Scoped installation, native entries, actual services and execution | A provisioner resolves the model and compiles for a target. Each unit binds and checks its own operands. |
| Commissioning RTOS device | Optional local TD reader and preparer, linked Bindings and a station holding the incumbent and candidate | A task can prepare directly or across turns. The bus owns its live exchanges. |
| Fixed MCU | Typed operations, behavior, named management and native reply cells | A builder or trusted author supplies a closed definition. A separate participant can host the public TD. |

A gateway can take ingress from a fixed route and use a separately authorized
outbound Host or RTOS call. Each leg retains its original reply or receipt.
For declared forwarding the composer qualifies the actual child and the
facilities shared across the two legs. A by-name replacement can invalidate
that pairing while each Thing remains independently usable.
[Composed work](../spec/runtime-safety.md#original-effects-and-composed-work)

A compiler and its execution implementation can live in one package. A worker
can link only execution. Preparing a TD can finish before that worker, its
credentials or its live services exist. Core has no upward edge to document
processing, Discovery, Preparation, Servient or any concrete protocol.
Preparation and Servient coordinate using semantic contracts. Binding code
receives neither a Servient dependency nor authority to dispatch application
handlers. A façade convenience call preserves the same independent boundaries.

[Preparation](../spec/planning.md) and the [Binding SPI](../spec/binding-spi.md)
specify what crosses those boundaries. Cargo features, separate crates, static
calls and startup registration are deployment techniques.
