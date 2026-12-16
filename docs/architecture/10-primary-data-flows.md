# Primary data flows

## Discovery and source selection

`DISC-CLIENT-001`: A Discoverer independently performs Introduction and
authorized Exploration. It may return a TD, a ThingLink, a Directory result
or a fragment for inspection. The application can stop there, follow a link,
query a Directory, or choose a Thing to consume. Searching a Directory can use
a dedicated client without strictly consuming its entire management interface.
Discovery clients may share suitable transports with interaction clients.
[WoT Discovery](https://www.w3.org/TR/2023/REC-wot-discovery-20231205/#discoverer-process)

The Discoverer checks the actual destination, transport trust, credential
audience and disclosure authority on each retrieval or navigation. Deduplicate
introduction locations and track visited links, bound input, pages, retained
results and cumulative work, and report incomplete traversal on exhaustion.
Cancellation retires the discovery session's own work. Independently admitted
Things have their own lifetimes.

Carry the selected individual description or semantic view, its retrieval
provenance, applicable document URI/base and disclosure context into TD
processing. For a direct TD at `https://unit.example/7/td`, relative Form
`temperature` can resolve to `https://unit.example/7/temperature`. A Directory
page's navigation URL supplies no such fact about an embedded member. Obtain
the applicable member base or decline an unresolved target. Directory identity,
TD authorship, Thing identity and permission to use a device each need their
own evidence. [TD base](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#td-vocab-base--Thing)

Deployment chooses between an independently supplied TD and an authoritative
provisioner. A fragment or model link can help shortlist a unit. Using a
prepared family requires a trusted connection between that unit, the variant
and the values on which selection depends. Deployment resolves conflicting
sources and controls refresh or withdrawal. Catalog changes have effect on a
local registration only through its owner's policy.

## From the chosen source to a call

1. TD interprets the selected description. Preparation establishes the whole
   interface against the intended execution capabilities. An authored TD and a
   trusted constructor for the same individual are subject to the same test.
   Fixed and fleet workers can receive the trusted whole-interface decision
   from earlier construction. A commissioning participant can prepare locally.
2. Servient receives that decision intact or independently establishes coverage
   for this individual. It admits the Thing after checking the outstanding
   operand, facility and management conditions. The preparer can now be absent.
3. A caller names the Thing and operation. Servient admits work on the
   original registration under the restrictions applicable to that call. The
   Binding can use a fixed destination, bind call values, or later interpret a
   response according to a prepared control rule.
4. The caller can receive an authorized checked value, invocation, subscription
   or failure on that call. If result storage fails after a reply, the mapped
   branch, effects and any continuing rights already established stay with the
   original interaction. A detached outcome can outlive removal and shutdown.
   A loan or callback retains its own backing until release. Local settlement
   and physical retirement can finish at different times.

[Strict admission](../spec/planning.md) · [Interaction semantics](../spec/interaction-core.md)

## A locally exposed intermediary

A pump gateway consumes an upstream pump and exposes a pressure Read on a
different protocol. The two interfaces may use the same public Thing ID in
their respective scopes. Deployment supplies public addressing and security.
The outward Binding stages a closed route. Servient commits its actual
communication facts, local readiness and behavior together. An authorized
renderer can use those facts to construct the individual TD when requested.

A remote Consumer can obtain that TD, admit it and issue the Read. The gateway's
Binding matches the request and retains its reply. Servient admits the inbound
caller and invokes the pressure behavior. The behavior starts a separately
authorized upstream Read and yields. On completion it validates the outward
value and settles that particular inbound reply. A failed child can instead
settle the parent with its mapping's failure disposition. A parent timeout
leaves an already started child with its own outcome and retirement owner.

For a service-owned sample, the upstream Consumer hands the checked value
to the trusted gateway. Alice losing portal access need not prevent Bob from
using that sample. The application controls redistribution. A Producer reply
sent by the Engine to Alice still needs permission at delivery. For a delegated
Read, bind the outbound use to Alice's purpose and credential audience.
If that delegation must hold at dispatch, the actual queue or submitter must
enforce it there or the gateway must decline that path.
[Effect and disclosure](../spec/interaction-core.md#data-and-security)

A Host can await the upstream call. A board can retain both legs in caller
storage and return to its driver loop. A virtual Thing can instead combine two
readings or offer a last-known value. Its application owns the units, freshness,
aggregation and failure meaning it advertises. A transparent continuing proxy
also correlates each outward invocation and control to the original upstream
job. [Producer publication and composition](../spec/runtime-safety.md) ·
[WoT intermediary pattern](https://www.w3.org/TR/2023/REC-wot-architecture11-20231205/#indirect-communication)

## Host Discovery client contract

The existing HTTP/HTTPS client and its pagination and trust restrictions are
scoped implementation evidence. [Host client contract at the pre-consolidation revision](https://github.com/yushun1990/clinkz-wot/blob/e38521a7fd1c7b4ef3707abcbe0315c12d584ad1/docs/architecture/10-primary-data-flows.md#host-discovery-client-contract) ·
[Remote Discovery](../evidence/remote-discovery.md) ·
[Secure Discovery to Consumer](../evidence/secure-discovery-consumer.md)
