# Module boundaries and dependencies

| Responsibility | Inputs, decisions and outputs |
| --- | --- |
| TD / TM | Interprets the selected source in context. Resolves shared WoT semantics or derives an individual interface from an authoritative model, options and completion values. Makes the same meaning available to Preparation and TD construction. |
| Discovery | Provides independently usable Introduction and authorized Exploration. Returns descriptions or selection evidence with applicable origin and provenance. Owns its retrieval work. |
| Preparation (Planning) | Establishes complete semantic coverage for the specified target. Coordinates Binding Compilers and resolves genuine alternatives under deployment policy. Produces or reuses executable definitions with explicit remaining conditions. |
| Core | Defines protocol-independent operations, data roles, security, identity, ownership and observable outcomes shared by both roles. Foundation supplies time and generation primitives. |
| Servient | Admits and manages logical Things and actual work. Binds checked operands and compatible facilities, commits local exposures, gates effects and disclosure, dispatches captured behavior and sees accepted obligations through settlement. Its application façade can compose Discovery and Preparation. |
| Binding Compiler | Interprets its protocol, payload and platform conventions for the supplied semantic scope. Establishes exactly what it can realize on the target and builds Binding-owned native entries. May consider related Forms together. |
| Binding Execution | Uses those entries with actual facilities. Owns native addressing, matching, correlation, distribution, I/O, progress and physical retirement. Supplies native evidence and the original reply where applicable. |
| Application / deployment | Chooses description sources, trust, Binding implementations, compatible facilities, preferences, access policy and the progress/storage environment. Supplies behavior and instance context. Owns business state, delegation, fleet provisioning and external publication policy. |

Each participant enforces the resources it supplies. The composer can establish
a joint lifetime condition for two facilities without exposing their allocators
to Core. A deployment promising a cross-Binding tenant quota must supply an
owner for that quota. A call using an existing native receipt needs no second
account or queue. [Owner boundaries](../spec/foundation.md)

`MOD-DEPS-001`: The execution dependencies point toward Core and the native
facilities. In the graph, `A → B` means A uses B's contracts. Deployment
supplies concrete implementations at composition.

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
