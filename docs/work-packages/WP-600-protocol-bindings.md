# WP-600 — Concrete Bindings and production Host HTTP/HTTPS

Concrete Bindings supply the compiler or execution roles their deployments
use at the WP-300 boundary. A fixed Binding may supply a statically paired
entry, and a worker can link execution alone. Source-enabled integration adds
WP-200 and ordinary application evidence adds WP-400. Use real peers for the
capabilities each Binding advertises. [Binding SPI](../spec/binding-spi.md) · [Package dependencies](index.toml)

During Engine development, reuse a mapping or independent fixture to validate
the architecture. Extend a concrete Binding as needed to test a specific claim
or to deliver the selected public capability on its intended deployment.
Fix an inadequate Engine handoff at its owner. Qualify the wider protocol
envelope with its production delivery. [Engineering priorities](../../PLAN.md#engineering-priorities-and-dependencies)

## Host HTTP/HTTPS

### Representative Engine cases

On one real HTTP Form classify 201 as additional success and 422 as
declared failure. Refuse body storage after the headers on both responses.
Check the original branch and first allocation cause through the authorized
application settlement, remote effect uncertainty, absence of a successful
value and socket retirement. This failure can be repaired on the finite
path independently of complete Thing admission. [Observed failure](../evidence/td-responses.md#allocation-failure-after-response-classification)

Direct HTTP lowering and the downstream async UDP fixture now exercise
scoped Host Reads with a parked caller. The [earlier UDP progress probe](https://github.com/yushun1990/clinkz-wot/pull/346#discussion_r4826096120)
concerned a manually polled Binding. Keep its deployment limits distinct.
Carry the [Host progress and result cases](WP-400-servient.md#manage-a-thing-by-name)
through changes to the HTTP Read handoff. Preserve branch evidence on
header or body refusal. Check the actual bytes and negotiated representation
where variable. Do not require a second media assertion for an immutable
choice already established by the Binding.

On HTTP Action ingress and `QueryAllActions`, verify the [application's
per-job decision](WP-400-servient.md#retire-a-producer-action-independently-of-business-cancel)
on the original invocation. Preserve restrictive behavior until that
decision is available. Compare wire Cancel attempts with local retirement.
A verifier result may be reused within its validity scope. Change evidence,
time or policy between ingress and delivery to exercise a real restriction.

Existing fixtures cover finite Properties and root operations, explicit Action
controls, described response handling, selected security branches, assigned endpoints and shared
listeners. The independent UDP fixtures challenge assumptions about request
shape, endpoint selection and original ownership. [HTTP scope](../../protocol-bindings/protocols/http/README.md) · [Finite Host exposure](../evidence/finite-producer-publication.md) · [Shared listener](../evidence/producer-shared-http-listener.md)

Use a representative wire interaction for directional data, the actual
credential audience or a response-derived Action control when the Engine
claim depends on it. A two-ended loopback webhook can return distinct bodies
and an allowed empty response after local publication. WP-300 owns the
semantic handoff and its independent acceptance cases. [Data and security](https://github.com/yushun1990/clinkz-wot/issues/294) · [Dynamic Action](https://github.com/yushun1990/clinkz-wot/issues/331) · [Callback evidence](WP-300-bindings.md#two-ended-callback-evidence)

### Qualification of the advertised HTTP envelope

HTTP/1.1 with HTTPS is the first production Binding. Pair each explicit
HTTP root Form with the same TD carrying only an added
HTTP Basic Profile declaration. Execute `ReadMultipleProperties` via POST and
`WriteMultipleProperties` via PUT against real peers in both variants. Compare
selection, request and result. Preserve the Profile declaration and separately
refuse a mapping that actually requires an unsupported operand. Include the
supported `WriteAllProperties` and `QueryAllActions` cases that share the
guard. [Root Profile cases](https://github.com/yushun1990/clinkz-wot/issues/328)

Qualify webhook setup, delivery, replies and remote control for the offered
deployment. Production claims for proxying, webhook hosting, authenticated
notification profiles and broader security require independent peers and
sustained workloads in the advertised environment. These cases contribute to
M5C and release integration. [Callback](https://github.com/yushun1990/clinkz-wot/issues/297) · [Production qualification](https://github.com/yushun1990/clinkz-wot/issues/337)

## MQTT withdrawal and SDK qualification

Qualification of both SDK-backed MQTT roles is deferred Binding delivery.
Independent fixtures can exercise the Engine's distinction between an accepted
submission, local completion and a later failure. Use a targeted SDK probe
during foundation work when the selected Engine capability depends on what
the SDK can actually attribute, retain or release. For example, the following offline
case matters if the SDK can still use a retiring Thing's data.

With two Things sharing an offline-capable client and the local driver
running, withdraw one with a queued publish while the broker stays offline.
Establish either callback quiescence or complete acknowledged transfer.
Exercise key reuse, the sibling and any original receipt. Qualify any byte
or item bound at the native queue where buffering first occurs. A pending
token or message-count setting alone cannot establish a byte limit.

Both handwritten roles have been withdrawn. The [pre-cutover tree][mqtt-tree]
and [archived Notification work][mqtt-316] preserve the comparison. The successor
must qualify both Host roles through the accepted Notification handoff. The SDK
owns transport/TLS, framing, packet IDs, acknowledgements, keepalive, QoS, and
session and worker mechanics. The Binding owns selected Form meaning, compatible
sharing, recipient eligibility, actual command acceptance, original-operation
evidence and the bounds at SDK ingress.
[SDK qualification](https://github.com/yushun1990/clinkz-wot/issues/317) · [Binding contract](../spec/binding-spi.md#notification-reception-and-control)

When delivering those roles, use a real broker and an independent standard
client as both publisher and subscriber. Control the timing of broker
acknowledgements, callbacks and loss to exercise the following cases.

| Case | Observable acceptance |
| --- | --- |
| Leaf Forms | Qualify the exact Property and Event Forms in both roles. Publish and observe future updates through independent peers. Exercise same-named Property and Event members with different schemas, malformed and wrong-schema data, and withheld or withdrawn delivery authority. Refuse unrepresentable roles and unsupported media, security or delivery guarantees before native effects. [Leaf Property and Event fixtures][mqtt-leaf] · [Structured payloads][mqtt-structured] |
| Described root Forms | Use one root operation. Qualify complete named Property maps and preserve each Event's exact member and schema. Exercise missing, unknown or invalid map members, unknown Event identities, heterogeneous Event schemas and cross-schema data. Test compatible root and leaf overlap when the mapping offers it, or refuse the overlap while the original interest remains usable. [Property maps][mqtt-maps] · [Event collections][mqtt-events] |
| Independent leases | Share native interest when compatible. Stop or revoke one subscription while a sibling keeps receiving. Test stop during setup and final release with an original result still held. Observe the original peer operation, callback retirement and release of bounded SDK resources. [Consumer lifecycle][mqtt-consumer] |
| Eligibility and gaps across replacement | Delay predecessor data, callbacks and loss across same-filter replacement. Deliver unassigned shared-source data only to eligible recipients. An early PUBLISH may belong to the new subscription before SUBACK, and buffered predecessor data may arrive after UNSUBACK. Where attribution matters, prove the boundary, isolate the receiver or decline reuse. Report a known attributable gap once, before the next affected handoff. Exercise overflow, the mapping's retained-data policy and uncertain continuity separately. [Replacement counterexample][mqtt-replacement] · [MQTT 3.1.1 §§3.8.4 and 3.10.4][mqtt-spec] |
| Command admission and late evidence | Fill the SDK submission boundary. Observe a pre-effect refusal, then accept an original command while another command is pending. Drive the accepted work from a different driver and associate its late acknowledgement with the initiating lease, even while the same-filter successor closes. Revocation prevents a new dispatch. Housekeeping and local sibling release supply no mapped acknowledgement. Local release can coexist with unresolved remote effect. [Archived command cases][mqtt-commands] |
| Producer QoS 0 | SDK queue admission proves handoff. Only attributable completion at the qualified local send boundary supports `LocallyPublished`. Exercise completion with zero subscribers, no application response handler or storage, and controlled broker denial. Use an independent subscriber and permitted marker publications to distinguish local completion from delivery. Interrupt accepted work and preserve uncertainty when the send boundary cannot be established. Release native send capacity while the original result is held and another publication proceeds. [Producer broker cases][mqtt-producer] · [SDK probes][mqtt-probes] |
| Failure and recovery | Break the broker connection with original work pending. Preserve the first cause and any original effect evidence, fence only the dependents of the lost service, and keep an independent publication usable. Exercise explicit recovery and the selected reconnect/replay policy against current authority and original generations. Measure actual worker, queue, callback and loss bounds. [Consumer lifecycle][mqtt-consumer] · [Producer broker cases][mqtt-producer] |

[mqtt-tree]: https://github.com/yushun1990/clinkz-wot/tree/66bae6e0cecc77c73248702931e5feb2851ccf13/protocol-bindings/protocols/mqtt
[mqtt-316]: https://github.com/yushun1990/clinkz-wot/tree/c0534c3647c128204a13d11d84cd78bf3c03081d
[mqtt-leaf]: https://github.com/yushun1990/clinkz-wot/blob/66bae6e0cecc77c73248702931e5feb2851ccf13/protocol-bindings/protocols/mqtt/tests/property_observation.rs
[mqtt-structured]: https://github.com/yushun1990/clinkz-wot/blob/66bae6e0cecc77c73248702931e5feb2851ccf13/protocol-bindings/protocols/mqtt/tests/structured_notifications.rs
[mqtt-maps]: https://github.com/yushun1990/clinkz-wot/blob/66bae6e0cecc77c73248702931e5feb2851ccf13/protocol-bindings/protocols/mqtt/tests/observe_all_properties.rs
[mqtt-events]: https://github.com/yushun1990/clinkz-wot/blob/66bae6e0cecc77c73248702931e5feb2851ccf13/protocol-bindings/protocols/mqtt/tests/subscribe_all_events.rs
[mqtt-consumer]: https://github.com/yushun1990/clinkz-wot/blob/66bae6e0cecc77c73248702931e5feb2851ccf13/protocol-bindings/protocols/mqtt/tests/support/consumer_notifications.rs
[mqtt-commands]: https://github.com/yushun1990/clinkz-wot/blob/c0534c3647c128204a13d11d84cd78bf3c03081d/protocol-bindings/protocols/mqtt/tests/support/consumer_notifications.rs#L855-L1034
[mqtt-producer]: https://github.com/yushun1990/clinkz-wot/blob/66bae6e0cecc77c73248702931e5feb2851ccf13/protocol-bindings/protocols/mqtt/tests/producer_events.rs
[mqtt-replacement]: https://github.com/yushun1990/clinkz-wot/pull/316#discussion_r4725858725
[mqtt-probes]: https://github.com/yushun1990/clinkz-wot/pull/316#pullrequestreview-6097782438
[mqtt-spec]: https://docs.oasis-open.org/mqtt/mqtt/v3.1.1/os/mqtt-v3.1.1-os.html

## Deferred bindings and removal boundary

Zenoh/pico production and real embedded protocol/hardware qualification have
separate horizons. The two withdrawn MQTT runtimes and their peer fixtures
remain in Git. Earlier optional HTTP SSE, finite, Action and fleet studies
remain available with their exact mapping assumptions and limitations. [Earlier package record](https://github.com/yushun1990/clinkz-wot/blob/5435168bb8dc02b6382ff865a0474a9cf1356156/docs/work-packages/WP-600-protocol-bindings.md)
