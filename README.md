<div align="center">

# ClinkZ-WOT

**A protocol-neutral Rust Web of Things runtime based on the W3C WoT programming model.**

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![W3C WoT](https://img.shields.io/badge/W3C-Web%20of%20Things-005A9C)](https://www.w3.org/WoT/)
[![Project Status](https://img.shields.io/badge/status-early%20development-yellow)](#current-status)

[Goals](docs/architecture/00-system-goals-and-context.md) ·
[Architecture](#architecture) ·
[Repository](Cargo.toml) ·
[Development Method](PROJECT_GOVERNANCE.md) ·
[Status](#current-status) ·
[Contributing](PROJECT_GOVERNANCE.md#git-and-pull-request-workflow)


</div>

---

## Overview

`clinkz-wot` provides a **protocol-neutral runtime layer** for building interoperable IoT systems.

The runtime separates:

- **Thing semantics**
- **interaction execution**
- **protocol communication**

A Thing Description (TD) defines **what a Thing provides**.

Protocol Bindings define **how communication happens**.

Applications interact with Things instead of depending on specific transports.

Descriptions can come from Discovery, the application or an authoritative
model constructor. Preparation can run on another machine. An execution-only
worker receives the checked definition and binds its deployment facilities.
[Module responsibilities and dependencies](docs/architecture/20-module-boundaries.md)

## Consume a Thing on Host

Configure the Servient once. Each admission checks all the operations in the
individual TD against the selected Bindings and their actual workers.

```rust
use clinkz_wot::{Servient, host::IndividualSource};

let site = Servient::new().with_binding(clinkz_wot_binding_http::client()?)?;
let pump = site.consume_as("inlet", IndividualSource::json(&td)).await?;
drop(pump);
let pump = site.consumed().get("inlet")?;
let pressure = pump.read_property("pressure").await?;
```

`consume` uses the TD ID or allocates a key for an anonymous Thing. The
supervisor can list, replace and remove registrations. The current Read
implementation counts held values in its retirement receipt. Under the
[revised contract](docs/spec/foundation.md#detached-outcomes), transferred
snapshots leave live capacity and drain while loans retain their backing.

A checked Read returns its value directly. Its error carries the permitted response and
effect evidence, including when a classified reply lost its body backing.
The executable example accepts `TD.json PROPERTY [ALIAS]`.
[Read example](protocol-bindings/protocols/http/examples/read_property.rs)

The Host increment accepts interfaces made up of supported fixed-destination
Property Reads. The HTTP example uses cleartext IP literals, anonymous transport
security and JSON. The downstream integration exercises an individual with one
HTTP Property and one UDP Property through the same API. See the
[HTTP example](protocol-bindings/protocols/http/examples/read_property.rs) and
[downstream integration](tools/architecture-fixtures/open-consumer/tests/host_thing.rs).

An execution-only application can use
`clinkz_wot_servient_finite::host_consumer::ConsumerScope` with the
`host-consumer` feature. It installs a complete prepared definition against the
actual workers. [Host preparation and installation](docs/work-packages/WP-200-planning.md#consumer-operation-composition)

The crate root and `clinkz_wot::prelude` export the same Host `Servient`.
Applications using manually driven Consumers, Host Producers or static
exposure import those capabilities from `clinkz-wot-servient-finite` or
`clinkz-wot-servient` directly.

---

# Architecture

## Servient-Orchestrated Runtime

The application owns business authorization, delegation and redistribution.
It can keep management private. The Servient enforces applicable restrictions
on effects and disclosure and manages the following responsibilities.

- logical recipient admission and behavior dispatch
- lifecycle management
- handler execution
- activation and cleanup
- runtime state

Protocol Bindings own native mapping, matching, correlation, distribution, I/O
and physical infrastructure. Native progress and logical acceptance have independent
authority and resource owners. A Thing does not imply one connection or listener.

```text
            Protocol Message
                    |
                    v
            Protocol Binding
                    |
                    v
            Servient Runtime
                    |
                    v
            Application Handler
```

Protocol Bindings do **not** directly dispatch application handlers.

---

# Design Principles

## Semantic First

The runtime is built around the W3C Thing Description model.

A TD describes:

- Properties
- Actions
- Events
- Data schemas
- Interaction forms

The runtime operates on semantic interactions rather than protocol messages.

## Protocol Neutrality

The core runtime does not depend on any transport protocol.

Protocol Bindings are responsible for:

- protocol addressing
- serialization and deserialization
- transport sessions
- message exchange
- protocol-specific flow control

## Compiled Execution Model

Ordinary consumption establishes complete local support for the described
Thing. Preparation can run separately and produce Binding-owned entries for
a source-free deployment. The Servient binds actual facilities, relying on the
linked Binding's SPI and established immutable coverage. Admission qualifies
the remaining dependencies of the assignment. Each facility bounds the
resources it owns. A call can settle with a resource failure after its peer
replies. A local Producer qualifies the whole interface it advertises and
can construct its TD on demand from authoritative facts. [Target architecture](docs/design.md)

---

# Protocol Binding SPI

Protocol Bindings extend the runtime with protocol capabilities.

``` text
            Protocol Payload
                    |
            Protocol Binding
                    |
            Protocol-neutral Interaction
                    |
            Servient Runtime
```

The optional HTTP Binding documents its implemented operations, security
envelopes and native restrictions. [HTTP Binding](protocol-bindings/protocols/http/README.md) ·
[Capability coverage](PLAN.md#capability-coverage)
Zenoh/pico implementations and historical prototypes have been withdrawn; Git
retains their source and results.

---

# Platform Targets

| Target | Status |
| --- | --- |
| Host | Narrow Property Read paths; concrete binding limits apply |
| Async syntax | Optional; does not select an executor |
| `no_std + alloc` | Scoped portable layers and static execution; caller-owned execution has separate no-atomics evidence |
| Embedded production | Requires separate backend, workload and hardware qualification |

---

# Current Status

`clinkz-wot` is under active architectural development.

The [system goals](docs/architecture/00-system-goals-and-context.md) own the
enduring mission, [PLAN.md](PLAN.md) owns v1 delivery scope, and code/tests plus
registered evidence establish current capabilities. The retained baseline includes:

- TD/TM models, builders, extension-preserving round trips, validation and bounded
  borrowed semantic preparation for Properties, Actions, Events and security data;
- Host HTTP Property Read Producer/Consumer execution and its real-I/O regressions;
- caller-owned Property Read with typed result storage and bounded native progress;
- explicitly composed HTTP/HTTPS TD-server and Directory clients, with bounded
  pagination, TD admission and separate Engine interaction authorization;
- payload codecs, logical clocks, legacy resource profiles and portable shared layers.

The optional Host Producer composition path now prepares all described Forms
against linked capabilities and publishes one qualified logical Thing across
independently ready native participants. Real HTTP Property and test-only UDP
continuing Action I/O exercise this boundary. The
[owned composition handoff](docs/work-packages/WP-400-servient.md#owned-composed-host-producer)
reserves controlled backing at a shared Host bank and retains the complete
original native set through acknowledged retirement. Production Action/Event Bindings,
general schema/security services and broad deployment qualification remain open.

Legacy Core event fan-out, queue/merge subscriptions, `SubscriptionAcceptance`,
`InteractionOptions`, the restricted Consumer Read runtime and inline compiler, and
the Zenoh transport/session/pico APIs are removed without compatibility wrappers.
General Property write/observation, Action and Event execution, subscriptions,
secure transport and embedded production remain product objectives; the removed
implementations are not claimed replaced. See [PLAN.md](PLAN.md) for scoped implementation evidence and delivery priorities.

---

# Build

```bash
git clone https://github.com/yushun1990/clinkz-wot.git
cd clinkz-wot
cargo test --workspace
```

---

# License

Apache License 2.0
