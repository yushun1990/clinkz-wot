# TD and Thing Model semantics

`WOT-SEM-001`: TD owns the shared interpretation of an individual description.
Resolve Thing-root and affordance scope, effective operations and defaults,
the applicable document URI and `base`, scoped URI variables, schema references,
responses and effective security. Preserve source coordinates, order and
distinctions between absent, null where permitted, and explicitly empty values.
Accept valid anonymous TDs and empty affordance names. Input validity, an
unsupported processing capability and exhausted resources have distinct outcomes.
[TD 1.1](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/)

An owned document, a bounded reader or a trusted static constructor can supply
the effective facts. Each must preserve the scope, provenance and related Forms
needed by its consumers. Whole-individual validity and coverage can require
facts outside a selected Form. A compiler can borrow a group, revisit bounded
input or use typed constants. Round-trip and rendering users retain descriptive
facts that an execution-only worker can omit.

A Property Form's default operations depend on readability and writability.
`observable` is a hint. An Action Form defaults to Invoke, and absence of
`synchronous` makes no timing promise. A default Event Form covers Subscribe
and Unsubscribe. Root collection Forms carry their own operations and member
scopes. An affordance URI-variable declaration shadows the same name on the
Thing. TD resolves their meaning. The Binding interprets native expansion,
matching and method conventions. [Default values](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#sec-default-values)

Form security overrides Thing-level requirements. Preserve conjunctive
requirements, Combo alternatives, references and scopes. A Combo specifies
exactly one of `oneOf` or `allOf` with at least two referenced schemes.
Omitted and explicitly empty operators remain distinguishable. A selected cyclic,
undefined or incompletely understood requirement cannot become an empty or
unsecured mechanism. Unknown unused definitions can be preserved. Live user
identity, private keys, transport trust and current authorization have their
own owners. [Security vocabulary](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#securityscheme)

`WOT-EXT-001`: Preserve unknown extension associations and descriptive
metadata through document round trips. Resolve terms in their own contexts,
including aliases, nested responses, schema definitions and the compatible
standard TD contexts. A Binding can depend on an expanded term wherever its
convention reads it. Refuse an interpretation missing a necessary dependency.
Other annotations can remain descriptive. A Profile claim can identify
applicable conventions. It cannot certify peer conformance or local ability.
Contexts and model imports may be provisioned or obtained under explicit
source policy. Runtime effects never fetch them implicitly. The scoped input
contracts of [ADR-0020](../ADRs/0020-strict-json-value-decoding.org) apply to
strict wire ingestion and typed inputs.

## Response facts

Resolve primary and ordered additional responses with their scoped terms,
effective media and selected schema. If a Form omits `response`, its primary
response uses the Form's effective `contentType`. A present `response` object
must supply its own `contentType`. An empty primary response object is invalid.
Each entry in `additionalResponses` that omits `contentType` inherits it from
the Form, even when the primary response declares a different media type.
Additional response success defaults to false. A named schema references the
applicable definition. Preserve absence of application data and distinguish
it from a present null or empty binary body. The Binding recognizes the actual
native branch. [TD 1.1 response-related terms](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#sec-response-usage)

## Thing Models and individual descriptions

A TM can omit communication details or contain typed placeholders. A trusted
constructor resolves imports, inheritance and references in their originating
contexts, selects optional affordances, substitutes values in their proper
types, and completes communication and security to obtain an individual
variant. A communication-independent model can define shared descriptive
meaning without yielding executable instructions. The option that adds a
Property may also change a root operation's membership. Resolve dependencies
for the chosen variant before reusing an executable definition. A constructor
can lend its effective facts directly to Preparation and a renderer.
Ordinary individual input refuses a document whose root type is Thing Model,
including a model with local Forms. Submit the completed individual after derivation.
[TD 1.1 model derivation](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#thing-model-td-generation)

## Constructing a TD on demand

A TD describes an interaction interface. Its claims about operations, Forms,
data and security must be accurate. It makes no assertion of current service
availability. An author can describe an existing third-party device without
owning its listener, serving its TD or locally exposing that device.

For a locally exposed Thing, construct its individual TD from the authoritative
descriptive source or variant, per-instance completion values and the committed
public communication and security facts **of that exposure**. Include its
human metadata, languages, links, scoped extension terms, operation/response
relationships and selected outward Forms in order. A listener's private bind
address can differ from the deployment's public address. Relative Forms must
resolve to the intended interaction service from the TD's hosting context.
Use one consistent set of these facts for a local rendering. A failed staged
route contributes no public Form. Gate description disclosure under the
applicable policy, including a cached result.

Share the model, retain original bytes when exact bytes or signatures are
promised, or fill a template when the individual TD is requested. A source-free
worker can omit descriptive material when another participant holds the
rendering inputs or when it supplies execution alone. Native instructions
cannot reconstruct omitted translations, extensions or dynamic public values.

Deployment owns external hosting, Directory registration, synchronization,
version consistency, freshness and availability of external copies. The
Engine's guarantee concerns truthful local capabilities and the facts for
accurate construction. External publication success or failure is a separate
outcome. The Engine needs no distributed commit, tracking of externally served
versions or continuous consistency verification.
[WoT Discovery TD Server](https://www.w3.org/TR/2023/REC-wot-discovery-20231205/#exploration-server)
