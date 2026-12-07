# WP-100 — TD, Thing Models and Interaction Core

TD owns effective individual meaning and model derivation. Core supplies the
semantic operations, data roles, original identities and outcomes used by both
roles. Foundation supplies time and generation. [TD and TM](../spec/td.md) · [Interaction Core](../spec/interaction-core.md) · [Module dependencies](../architecture/20-module-boundaries.md)

## Bounded execution and TD admission

- Validate the individual at each affordance. With a usable Property `a` and
  `properties.b.forms: []`, report the invalid Property `b` at the shared TD
  boundary. Ordinary consumption and inspection use this location.
  [Individual TD semantics](https://github.com/yushun1990/clinkz-wot/issues/328) · [Property serialization](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#property-serialization-json)
- Give validity checks, inspection and Preparation the same effective TD
  meaning. A bounded view can supply related Forms and their defaults in
  their original scopes. Compare single and paired standard contexts at the
  wire. Discovery supplies the applicable document URI. WP-200 exercises
  downstream Event interpretation.
  WP-600 exercises explicit root Reads and Writes with a Profile declaration.
  [Binding handoff](https://github.com/yushun1990/clinkz-wot/issues/314) · [HTTP cases](WP-600-protocol-bindings.md#host-httphttps) · [Discovery provenance](https://github.com/yushun1990/clinkz-wot/issues/330)
- From a trusted TM, resolve imports in source context, accept omitted Forms
  and typed placeholders, and complete the selected individual for admission.
  Compare a direct variant with its materialized TD, including changed root
  membership, security and refusal. Exercise literal duplicate keys, null and
  exact numbers independently in strict JSON. Compare shared field, default, URI,
  security and extension meaning once both input paths are available.
  [Model construction](https://github.com/yushun1990/clinkz-wot/issues/329) · [Strict ingestion](https://github.com/yushun1990/clinkz-wot/issues/336)
- Use the nested undeclared member observed at an independent HTTP Write peer
  as a regression. Receive the extra member on a Read, then refuse to generate
  the same bytes on a checked Write before any send. Exercise supported tuple
  items, Action inputs and Event responses in their actual directions. Validate
  member sets, response representation and original-work ownership
  across Action controls, Notification replies and a pending Producer behavior.
  Check credentials and permission again at the actual effect or disclosure.
  [Checked Write reproduction](https://github.com/yushun1990/clinkz-wot/pull/339#discussion_r4785488713) · [Directional data and authority](https://github.com/yushun1990/clinkz-wot/issues/294) · [Dynamic Action control](https://github.com/yushun1990/clinkz-wot/issues/331) · [Composed behavior](https://github.com/yushun1990/clinkz-wot/issues/333)

For the first public Read, retain the effective TD rules and replace any
dependency on `ResolvedSemanticDocument` as the sole compiler input. Supply
scoped facts for the actual group of Forms. The optional field preparer can
retain a bounded index or revisit bounded input. A generated decoder can
establish a fixed schema directly. Keep the existing typed TD builder's
`synchronous` semantics for its callers. Other representations can encode
the same Action timing declaration without constructing that builder. Keep `PreparedSchema` and its evaluator
where dynamic schemas use them. Compare an absolute Form beside an unused
long base with a relative Form that really needs it. Repeat a refused semantic
loan under short scratch and verify bounded work and release without rebuilding
unbounded provisional backing. Carry both corrected cases into the readers
that need them. [Current resolver](../../td/src/semantic.rs) · [Field preparer](../../tools/architecture-fixtures/constrained-consumer/src/preparation.rs) · [Base case](https://github.com/yushun1990/clinkz-wot/blob/ec88f8bd08e33e8c0c99bbf0600de3bd4efbcb2d/planning/src/property_read.rs#L909) · [Refused loan](https://github.com/yushun1990/clinkz-wot/pull/345#discussion_r4822082268)

Existing typed TD, response-branch, URI-variable and structured-data tests
supply positive and refusal controls. The original validation and compiler
fixtures have narrower input and resource envelopes. [Response evidence](../evidence/td-responses.md) · [URI variables](../evidence/uri-variables.md) · [Structured data](../evidence/structured-dataschema.md) · [Reported defects and probes](https://github.com/yushun1990/clinkz-wot/pull/325#issuecomment-7318397953) · [Earlier package record](https://github.com/yushun1990/clinkz-wot/blob/5435168bb8dc02b6382ff865a0474a9cf1356156/docs/work-packages/WP-100-core.md)

With WP-600, carry the first local failure and the already selected semantic
branch through the ordinary public settlement. An unavailable body leaves
the remote effect open unless other mapped evidence resolves it. Use the
same rule for known member effects and original continuing rights. Keep
native status interpretation inside each Binding.
[HTTP allocation case](WP-600-protocol-bindings.md#host-httphttps)
