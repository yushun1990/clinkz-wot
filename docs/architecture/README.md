# Architecture

| Document | What it explains |
| --- | --- |
| [Goals and context](00-system-goals-and-context.md) | Product objectives and delivery scope |
| [Module boundaries](20-module-boundaries.md) | Which components run in a Host application, fleet worker, commissioning device or fixed MCU, and who owns each handoff |
| [Primary flows](10-primary-data-flows.md) | Discovering a Thing, selecting a source, consuming it and exposing a virtual Thing |
| [Preparation and instance lifetime](30-compiled-plan-lifecycle.md) | What may be fixed, supplied, shared or acquired at different times |
| [Binding composition](40-protocol-binding-spi-and-deployment.md) | How a third party supplies a compiler and native execution |
| [Servient lifecycle](50-servient-runtime-lifecycle.md) | Addressing a Thing, replacing it and finishing original work |

The [design entry](../design.md) identifies the standards and architecture
decision. The [domain specifications](../spec/README.md) own exact contracts.
