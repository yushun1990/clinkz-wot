# WP-500 — Discovery and Directory clients

Discovery uses WP-100's TD semantics and its own native retrieval facilities.
An application can inspect a result, follow a link or select an individual
for ordinary consumption. Only the last step uses the interaction runtime.
DISC-CLIENT-001 governs the client. TD, security, cancellation and resource
contracts apply at the relevant handoffs. [Discovery and source selection](../architecture/10-primary-data-flows.md#discovery-and-source-selection)

## Retrieval, provenance and selection

The existing Host client supports configured direct TD GET and Directory
array listing over HTTP/HTTPS, bounded navigation, explicit trust and
independent device credentials. The result currently retains the decoded TD.
A relative Form without an explicit base loses the direct retrieval URI.
[Client result](../../discovery/src/http/mod.rs) · [Wire and navigation evidence](../evidence/remote-discovery.md) · [Two-peer HTTPS workflow](../evidence/secure-discovery-consumer.md)

Carry the applicable document URI, source and disclosure context with the
selected description. Use a direct TD and an embedded Directory member on
different origins as controls. A Directory navigation URL can resolve a
pagination link without establishing the member's interaction base. Exercise
a ThingLink or fragment as a selection input, with an independently authorized
next retrieval. A trusted provisioner can supply model facts for a selected
unit. [Client provenance and bounded traversal](https://github.com/yushun1990/clinkz-wot/issues/330) · [Shared TD interpretation](https://github.com/yushun1990/clinkz-wot/issues/328)

Bound deduplication, visited links, pages, retained descriptions, input bytes,
elapsed time and repeated work at their owners. Preserve partial traversal
status, cancellation of original I/O, already delivered pages and the lifetime
of an independently admitted Thing. Replace inference from a global work
vector with the actual TD job result. Keep traversal and report limits on the
retrieval or inspection request. Retain a transferred page or description
across session close. Check that it remains usable with its provenance
without blocking drain. A borrowed page retains its backing until release.
Selecting a complete result for consumption uses ordinary admission
independently of remaining Directory report capacity.
A source-free worker receiving a provisioned definition omits this client.
External Directory registration and synchronization belong to deployment. [Job bounds and resource migration](https://github.com/yushun1990/clinkz-wot/issues/335) · [Earlier package record](https://github.com/yushun1990/clinkz-wot/blob/5435168bb8dc02b6382ff865a0474a9cf1356156/docs/work-packages/WP-500-discovery.md)
