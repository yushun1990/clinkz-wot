# Logical subscriptions versus physical Broker subscriptions

Status: OPEN — fleet deployment only

The [logical contract](../docs/spec/interaction-core.md#notification-conversations)
and [native sharing boundary](../docs/spec/binding-spi.md#notification-reception-and-control)
are settled. Each subscription keeps its demand, permission, gaps, stop and
original replies. A Binding can share compatible interests. Already assigned
items stay assigned. Only genuinely unassigned traffic can use eligibility
at the declared handoff. A wake transfers nothing. No per-subscriber Engine
queue, shared pool or particular ratio of Things to sessions follows.

The remaining question arises when a real fleet needs independent meter
identity behind a wildcard. Can its described members or source operands
and authenticated native evidence distinguish the intended recipients across
overlap, reconnect and replacement? Which partitioning meets that workload?
The counts below illustrate the question. They set no Engine admission target.

[WP-400](../docs/work-packages/WP-400-servient.md#raw-consumer-notification-conversation)
owns demand and isolated retirement. [WP-600](../docs/work-packages/WP-600-protocol-bindings.md#mqtt-withdrawal-and-sdk-qualification)
owns SDK-backed MQTT qualification. The archived broker fixtures below
precede withdrawal of both handwritten roles. Neither qualification nor a
fleet topology choice blocks the generic handoff.

## Question and motivating counterexample

Can ClinkZ-WoT preserve independent WoT logical consumption while using a
bounded, potentially much smaller number of native Zenoh/MQTT subscriptions
for many compatible physical sources and/or independent consumed Things?

Consider 10 million homogeneous electricity meters that publish under
device-qualified Zenoh key expressions or MQTT topics. A cloud application
may expose a fleet-level virtual Thing, individual Things, or both. It may
need collection-level observations, independently authorized per-meter
observations, or application-defined fan-out. Neither the physical device
count nor the Thing/ConsumerHandle count should *by itself* prescribe
10 million Broker subscribe calls, transport sessions, retained drivers,
or delivery queues. Conversely, a single wildcard subscription or one
fleet Thing does not automatically preserve per-device WoT source meaning,
security, isolation, delivery guarantees, or sufficient throughput.

The question differs from [topic 0081](0081-reusable-plan-and-thing-identity.md):
0081 addresses cross-Thing reuse of immutable *execution definition* versus
per-Thing generation ownership. This topic addresses reuse, coalescing or
partitioning of *live transport subscriptions* versus the application's
logical subscription identities and delivery contracts. One can be solved
without solving the other.

## Existing authority and evidence boundary

A root Form retains its member set and original control. A loop over leaf
subscriptions cannot establish [root support](../docs/spec/interaction-core.md#described-collections).

[Topic 0003](0003-subscription-source-attribution.org) and
[topic 0011](0011-subscription-receiver-ownership.md) remain MIGRATED: raw topics
are not application device identity, and one move-only cursor does not acquire
implicit broadcast semantics. A native lease may share physical state only while
preserving each admitted logical obligation.

[Single-Property/Event broker evidence](https://github.com/yushun1990/clinkz-wot/blob/66bae6e0cecc77c73248702931e5feb2851ccf13/protocol-bindings/protocols/mqtt/tests/property_observation.rs)
and [Thing-root observation evidence](https://github.com/yushun1990/clinkz-wot/blob/66bae6e0cecc77c73248702931e5feb2851ccf13/protocol-bindings/protocols/mqtt/tests/observe_all_properties.rs)
show independent Consumers sharing one exact-topic subscription before
withdrawal. The root mapping used complete named Property maps. [Investigation 0103](0103-thing-root-observe-all-properties.md)
migrates that bounded increment's decisions into the domain contracts.

This evidence addresses independent stop, original attribution/schema, loss,
replacement, owned controls and final release for that topology. It does not
resolve fleet partitioning, tenant/credential compatibility, wildcard overlap,
shared-group semantics, per-device source identity, throughput or Host/static
parity. Even with one native registration, the Binding must bound the
cost of the complete map and any buffering it provides per recipient.

[Event collection evidence](https://github.com/yushun1990/clinkz-wot/blob/66bae6e0cecc77c73248702931e5feb2851ccf13/protocol-bindings/protocols/mqtt/tests/subscribe_all_events.rs)
exercised one terminal single-level wildcard and exact TD Event attribution with
independent schemas, permissions, cursors and native release. Distinct overlapping
filters refuse; no deduplication, shared-group, tenant, general extraction or
scalability policy follows. [Investigation 0104](0104-thing-root-subscribe-all-events.md)
records that bounded correction.

## Identity and cost dimensions that must not be conflated

- Physical devices and authenticated protocol sources.
- Logical WoT Things, affordance targets, and per-source application meaning.
- Scoped registrations and original work, independent of reuse of
  immutable definitions (topic 0081).
- Admitted logical subscriptions, their independent receive cursors,
  delivery semantics, authorization, cancellations and cleanup.
- Native transport sessions/connections, Broker subscribe registrations,
  wildcard expressions, shared groups/partitions and binding receive state.
- Concurrent application processing, bytes/items in flight, fan-out,
  backpressure, work, CPU and memory costs.

The number of native subscriptions is not simply the number of Things,
handles, devices or concurrent handlers. It is constrained by protocol and
Broker capabilities, matching rules, tenant/security boundaries,
throughput, scheduling and configured limits.

## Original candidate responsibilities

1. **Application/platform user** specifies which logical sources/interactions
   to consume, isolation and delivery requirements, application processing
   and deployment policy/limits. It should not have to implement routine
   protocol-specific subscription pooling for ordinary WoT consumption.
2. **Planning** validates/compiles admitted matching and source-mapping facts,
   including URI/key/topic variable extraction where applicable, without
   creating sessions, subscribing to a Broker or assigning runtime cleanup.
   It must not invent a new application-visible protocol identifier.
3. **Servient** owns each logical subscription's admission, generation,
   lease/cursor, delivery and stop semantics; coordinates bounded scheduling,
   lifecycle/resource accounting and cleanup. It may govern shared capacity
   without owning protocol-specific matching or network calls.
4. **Concrete Binding** owns native subscribe/unsubscribe, sessions, protocol
   matching and multiplexing/coalescing, local routing/correlation and bounded
   receive resources. Any physical sharing must preserve the separately
   admitted logical obligations; protocol I/O never grants hidden permission
   to dispatch an application handler.
5. **Broker/network** determines which wildcard/group/partition and delivery
   behaviors actually exist. MQTT wildcard matching and MQTT shared
   subscription groups have distinct fan-out/load-balancing semantics;
   Zenoh key-expression matches do not inherit MQTT group semantics.
   Do not infer one transport subscription is safe, sufficient or desirable
   merely because one pattern covers every source.

These are investigation boundaries derived from existing owners, not
a selected subscription-pool type, mandatory global dispatcher, new public
facade, or active normative requirement.

## Concrete falsification scenarios

- **Independent logical stop:** two separately admitted Things/handles or
  logical subscriptions share one compatible physical source subscription.
  Dropping/stopping one cannot revoke the other's active delivery; stopping
  the last logical owner must eventually release or explicitly account for
  the physical resource. Test races with late messages, cancellation, drain
  and protocol unsubscribe/cleanup failure.
- **Accurate source attribution:** a message on
  `meters/123456/telemetry` or matching Zenoh key is parsed using bounded,
  compiled matching rules; source/instance variables are associated with
  the proper logical target. An unauthenticated topic string alone cannot
  authorize or identify a tenant or meter. Reject ambiguous, malformed,
  spoofed or stale-generation mappings; account for parsing work and memory.
- **Independent consumers vs broadcast:** two logical subscribers to the
  same source must receive the delivery semantics they requested. A binding
  must not silently translate MQTT shared-group competing-consumer delivery
  into broadcast (or vice versa), nor treat overlapping wildcards as
  exactly-once delivery without evidence. Each logical receive cursor,
  item/byte bound and loss/backpressure policy must remain explicit.
- **Tenant/security/config compatibility:** two identical meter models
  with different credentials, security policy, endpoint namespace,
  binding generation, subscriber options or delivery semantics must not
  share physical resources unless a checked compatibility proof permits it.
  No cross-tenant payload leaks or privilege escalation from merged routes.
- **One fleet target versus individual Things:** demonstrate when a single
  collection-level logical subscription with source attribution is sufficient,
  and when millions of independently addressable WoT targets genuinely
  require more logical state. The standard `AffordanceTarget` alone must not
  be presumed to carry arbitrary device instance identity; reconcile that
  gap with the migrated 0003 decision rather than silently exposing raw
  protocol topics in `SubscriptionItem`.
- **Bounded scaling:** compare 1, 1,000 and 100,000 logical sources/consumers
  and, where practical, a 10-million-identity simulated fleet. Record
  physical subscribe calls, sessions, routing table/wildcard costs,
  per-instance/cursor memory, callbacks, buffers, work, cleanup and
  throughput. State separately the counts that grow with device identities,
  logical subscriptions, physical subscriptions, partitions and delivered
  samples. Demonstrate backpressure/fairness under a hot source, idle peers,
  wildcard overlap and reconnect storms. Do not present simulated counts as
  actual deployed throughput evidence.
- **Profiles and reclamation:** challenge both Host and constrained/static
  capability projections to the extent that each profile claims support.
  No unbounded global pool, hidden side table, automatic worker, uncharged
  shared allocation, retained dangling subscriber or premature last-owner
  cleanup. A profile may explicitly reject unsupported topology.

## Alternatives to compare

- One physical subscription/driver per admitted logical subscription:
  baseline with straightforward lifetime semantics; measure unnecessary
  session/registration and duplicated receive costs.
- One native collection/wildcard subscription per compatible logical group:
  fewer Broker registrations but bounded route demultiplexing and source
  attribution are necessary.
- Binding-local refcounted/leased physical subscription with independently
  admitted logical drivers/cursors: potentially broad reuse, but requires
  exact ownership, compatibility, accounting, stop and residual-cleanup proofs.
- Sharded, partitioned or application-selected acquisition topology:
  may be necessary for throughput, distribution, security or protocol
  capability, even when one wildcard matches all devices.
- Explicit application fan-out from one logical subscription:
  legitimate application design, but not a substitute for independent engine
  logical subscription semantics when those are requested.

## Revisit trigger, scope and governance

Revisit the fleet question for an advertised sharing or scale claim.
If attribution cannot survive reuse, isolate the receiver, establish
quiescence or decline sharing. Escalate a demonstrated gap in the semantic
handoff at its owner. The historical topology options do not reopen
0003 or 0011.

Related: [0081 Plan reuse](0081-reusable-plan-and-thing-identity.md)
and [0076 runtime/product boundaries](0076-composable-capabilities-and-runtime-boundaries.md).
