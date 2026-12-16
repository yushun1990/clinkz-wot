# Domain specifications

| Owner | Contract |
| --- | --- |
| [TD / TM](td.md) | Effective description, model derivation, extensions and on-demand TD construction |
| [Preparation](planning.md) | Whole-interface admission, target support, alternatives, reuse and final Producer coverage |
| [Interaction Core](interaction-core.md) | Operation, identity, direction, security, Action, notification, collection and outcome semantics |
| [Binding SPI](binding-spi.md) | Linked conformance, Binding Compiler and Execution, native ingress, custody, delivery and physical release |
| [Servient safety](runtime-safety.md) | Scoped management, publication, composition, local stops and drain |
| [Foundation](foundation.md) | Backing, capacity, detached outcomes, bounded progress and environment limits |
| [Time domain](../amendments/WP-100-time-domain-v1.md) | Clock comparability, deadlines and source time |

The [authority map](authority.toml) registers each target requirement at its
owner. The [backbone](../architecture/README.md) describes their relationships.
Package records, code and tests describe particular implementations. The
[predecessor map](v5-authority-reset.toml) and scoped historical evidence retain
their original revision and meaning. The [API inventory](../api-ownership.csv) records ownership and migration of
concrete implementations. The [lifecycle graphs](../state-machines.toml)
project observable obligations. A graph edge can occur within one call, before
deployment, or on a native callback. Neither artifact prescribes a Rust API,
driver, common trace file or materialized state per edge. An active rule with
`all` in the build and execution columns applies whenever its capability is
offered under any build or driver. Historical rows and concrete API entries
retain the cells they described. [Requirement metadata](../requirements.csv)
