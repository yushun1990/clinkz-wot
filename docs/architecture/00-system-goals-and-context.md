# System Goals and Context

## Purpose

`clinkz-wot` is a Rust Web of Things engine for producing, consuming, and
discovering Things through replaceable Protocol Bindings. It provides a shared
semantic core and application runtime without turning one transport, executor,
or deployment topology into the WoT model itself.

This document is the single authoritative home for enduring product goals.
Architecture and ADRs choose how to pursue them; `PLAN.md` bounds delivery;
code, tests and scoped evidence establish current availability. None of those
silently redefines the mission. Existing code is evidence about migration cost
and defects, not the limit of the intended product.

Changing a product goal requires an explicit Owner decision, presented with
rationale and trade-offs. API removal, an accepted ADR, a v1 exclusion or a
failed implementation attempt is not such a decision.

## Compatibility baseline

- W3C WoT Thing Description 1.1 is the default compliance target.
- Preserve unknown extension associations through document round trips.
  [ADR-0020](../ADRs/0020-strict-json-value-decoding.org) specifies current
  ordinary-serde Value/RawValue exceptions and future literal strict ingestion;
  typed admission inspects its supplied immutable value. Those input contracts
  do not justify rejecting arbitrary extension vocabularies as a product limit.
- `base` and relative form `href` values retain consistent TD semantics across
  bindings; the current architecture assigns resolution to TD.
- Clinkz-specific metadata uses a Clinkz JSON-LD namespace and never masquerades
  as W3C vocabulary.
- Future TD 2.0 additions require an explicit reviewed capability/revision.
  The obsolete `td2-preview` gate for TD 1.1 Action `synchronous` is removed.

## Goals

The enduring objectives are:

- **Produce and consume Things:** expose application capabilities and interact
  with remote Things through Properties, Actions and Events. This includes
  Property read/write/observation, Action invocation and its described
  query/cancellation lifecycle, Event emission/subscription/unsubscription,
  and described collection operations.
- **Discover Things:** find Things and retrieve their descriptions, including
  interaction with Directory services as a client. Removing implicit Directory
  composition does not remove discovery from the product.
- **Secure interactions:** apply TD-described security and application policy,
  including authentication, authorization, credentials, scopes and transport
  trust where applicable. Unsupported selected security must refuse rather
  than silently downgrade. Preserving extension security data is distinct from
  being able to execute that scheme.
- **Preserve interoperability and extensibility:** provide protocol-neutral
  application semantics, deterministic and explainable form/operation/security/
  binding selection, and a practical third-party binding integration path.
  One transport's request shape must not define the WoT interaction model.
- **Support long-lived and collection interactions:** provide controllable
  observation/subscription, flow control, cancellation and terminal cleanup,
  and preserve protocol-native collection capabilities where available.
- **Make resource and lifecycle behavior dependable:** bound memory, work,
  fan-out, cleanup and diagnostics; keep activation, teardown and replacement
  under explicit ownership; prevent stale handles or late results from
  affecting a successor. Measure useful interaction performance on real workloads.
- **Serve host and constrained/embedded applications:** preserve equivalent
  WoT semantics for supported interactions while allowing different storage,
  progress, capacities and protocol backends. Host-first delivery does not
  withdraw embedded execution as an objective.
- **Make capability claims truthful:** identify unsupported combinations and
  validate interoperability, conformance, resource and performance claims with
  evidence appropriate to the advertised capability and environment.

These are capability-family objectives, not a claim that every binding or
device implements every operation, security scheme or deployment combination.

## Architectural decisions serving the goals

[ADR-0028](../ADRs/0028-capability-oriented-engine-composition.org) records the target
decision, as amended by [ADR-0029](../ADRs/0029-application-trust-and-interaction-lifetimes.org).
The [module boundaries](20-module-boundaries.md) assign its
responsibilities. [Project governance](../../PROJECT_GOVERNANCE.md) owns
implementation admission and evidence policy.

## v1 delivery scope

[PLAN.md](../../PLAN.md) owns release scope and ordering. It selects Host
HTTP/1.1, the public Producer/Consumer loop and HTTPS/security qualification,
with portable shared layers and client-side Directory/Discovery work. Zenoh/
pico production and real embedded protocol/hardware qualification are deferred
separately. This scope neither reduces the goals above to Property Read nor
grants completion of the remaining interaction families.

## Non-goals for v1

The following are deliberately outside the v1 engine contract:

- a Directory service, storage topology, or server-side query engine;
- a durable message broker or append log in core;
- implicit per-affordance lowering of collection subscriptions;
- runtime discovery or loading of arbitrary Rust dynamic libraries;
- hot unloading of binding code with live routes or calls;
- a universal async executor or transport reactor;
- hidden unbounded task, queue, cache, or retry ownership; and
- transparent migration of a live handle to a new binding registration.

These exclusions delimit v1, without deciding future product scope. The
enduring resource and lifecycle goals still apply to later designs. In particular,
excluding a Directory service does not exclude Directory clients, and excluding
a durable broker in Core does not exclude bindings to broker/session protocols.

## Deployments and evidence

Deployment selects Binding code, actual execution facilities and its progress
environment. A Rust crate can supply a linked extension, and a process,
container or firmware image can be the rollout unit. Supported Host and
constrained interactions have the same semantic guarantees. Allocation, thread
mobility, pointer atomics, progress and native SDK or hardware capabilities
are independent deployment choices. Environment failure and restart belong to
the deployment. [Execution environments](../spec/runtime-safety.md#concurrency-and-execution-environments)

Code, tests and [scoped evidence](../evidence) establish availability at
particular revisions. [PLAN.md](../../PLAN.md) records delivery scope and
milestones.
