# ClinkZ-WoT target architecture

An application consumes or exposes a physical or virtual Thing and addresses
a Property, Action, Event or Thing-root operation. Ordinary admission establishes
that its deployment can realize the **complete described semantic interface**.
A caller can decide what to do after admission, including how to control an
invocation or end an observation. The trusted application owns business
authorization. Servient enforces lifecycle, security and applicable restrictions
at the actual effect and disclosure. The linked Binding owns native execution
and physical retirement. Admission qualifies the dependencies of the promised
interactions. Each owner bounds what it retains and preserves original rights
and settlement. A fully transferred snapshot leaves live capacity and drain.
Deployments can separately supply capacity guarantees for a stated workload.

Start with the [module responsibilities and dependencies](architecture/20-module-boundaries.md)
and [end-to-end flows](architecture/10-primary-data-flows.md). The exact contracts
for admission and execution are in the [domain specifications](spec/README.md).
[ADR-0028](ADRs/0028-capability-oriented-engine-composition.org) records the choice to derive each deployment
from its applications, then share code where the resulting contracts fit.
[ADR-0029](ADRs/0029-application-trust-and-interaction-lifetimes.org)
records the trust boundaries and the superseded obligations.
A source-free fleet worker, an integrated desktop application, a commissioning
RTOS task and a static board can all implement these guarantees.

`AUTH-REV-001`: The [source map](spec/authority.toml) identifies the normative
owners in this tree. The domain contracts specify observable guarantees.
An application-facing API, SPI or native state machine implements the
applicable contract on its deployment. Evaluate alternatives from the actual
caller before choosing reusable mechanisms. The API inventory describes
concrete implementation ownership and planned removal. The state projections
describe observable transitions.
Git identifies the applicable revision. Integration of the independently
reviewed tree activates its decisions together on the default branch.

`AUTH-EVIDENCE-001`: Architecture, implementation admission, tested behavior
and release qualification are separate claims. Existing package records,
fixtures, gates and measurements describe the revisions and cases they
examined. Reuse their evidence only for an invariant their oracle actually
tests. A successful per-operation preparation test, for example, cannot
establish whole-interface admission. Uppercase requirement terms in registered
specifications use RFC 2119 and RFC 8174 meanings.

## Standards and product scope

The baseline comprises the dated W3C Recommendations for WoT Architecture 1.1,
TD 1.1 (including Thing Models) and Discovery. The Scripting API Group Note
illustrates application interactions. The HTTP Profiles Working Draft and
Draft Binding Registry illustrate particular conventions and their
documentation. ClinkZ selects its admission, SPI and ownership contracts.
[Architecture](https://www.w3.org/TR/2023/REC-wot-architecture11-20231205/) ·
[TD](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/) ·
[Discovery](https://www.w3.org/TR/2023/REC-wot-discovery-20231205/) ·
[Scripting API](https://www.w3.org/TR/2023/NOTE-wot-scripting-api-20231003/) ·
[Profiles draft](https://www.w3.org/TR/2025/WD-wot-profile-20251104/) ·
[Draft Registry](https://www.w3.org/TR/2025/DRY-wot-binding-registry-20251104/)

The [product goals](architecture/00-system-goals-and-context.md) and
[delivery roadmap](../PLAN.md) own scope. Architecture review does not grant
implementation or milestone acceptance.
