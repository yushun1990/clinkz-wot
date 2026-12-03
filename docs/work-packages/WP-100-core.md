# WP-100 — TD, Thing Models and Interaction Core

TD owns effective individual meaning and model derivation. Core supplies the
semantic operations, data roles, original identities and outcomes used by both
roles. Foundation supplies time and generation. [TD and TM](../spec/td.md) · [Interaction Core](../spec/interaction-core.md) · [Module dependencies](../architecture/20-module-boundaries.md)

## Bounded execution and TD admission

- Validate the individual at each affordance. With a usable Property `a` and
  `properties.b.forms: []`, report the invalid Property `b` at the shared TD
  boundary. Ordinary consumption and inspection use this location.
  [Individual TD semantics](https://github.com/yushun1990/clinkz-wot/issues/328) · [Property serialization](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#property-serialization-json)
- Resolve the effective TD facts once and make them available to Preparation
  in their original scopes, including related Forms and their defaults. Compare
  single and paired standard contexts at the wire. Discovery supplies the
  applicable document URI. WP-200 exercises downstream Event interpretation.
  WP-600 exercises explicit root Reads and Writes with a Profile declaration.
  [Binding handoff](https://github.com/yushun1990/clinkz-wot/issues/314) · [HTTP cases](WP-600-protocol-bindings.md#host-httphttps) · [Discovery provenance](https://github.com/yushun1990/clinkz-wot/issues/330)
- From a trusted TM, resolve imports in source context, accept omitted Forms
  and typed placeholders, and complete the selected individual for admission.
  Compare a direct variant with its materialized TD, including changed root
  membership, security and refusal. Exercise literal duplicate keys, null and
  exact numbers independently in strict JSON. Compare shared field, default, URI,
  security and extension meaning once both input paths are available.
  [Model construction](https://github.com/yushun1990/clinkz-wot/issues/329) · [Strict ingestion](https://github.com/yushun1990/clinkz-wot/issues/336)
- Exercise generated and received data in the same HTTP exchange. Validate
  actual roles, member sets, response representation and original-work ownership
  across Action controls, Notification replies and a pending Producer behavior.
  Check credentials and permission again at the actual effect or disclosure.
  [Directional data and authority](https://github.com/yushun1990/clinkz-wot/issues/294) · [Dynamic Action control](https://github.com/yushun1990/clinkz-wot/issues/331) · [Composed behavior](https://github.com/yushun1990/clinkz-wot/issues/333)

Existing typed TD, response-branch, URI-variable and structured-data tests
supply positive and refusal controls. The original validation and compiler
fixtures have narrower input and resource envelopes. [Response evidence](../evidence/td-responses.md) · [URI variables](../evidence/uri-variables.md) · [Structured data](../evidence/structured-dataschema.md) · [Reported defects and probes](https://github.com/yushun1990/clinkz-wot/pull/325#issuecomment-7318397953) · [Earlier package record](https://github.com/yushun1990/clinkz-wot/blob/5435168bb8dc02b6382ff865a0474a9cf1356156/docs/work-packages/WP-100-core.md)
