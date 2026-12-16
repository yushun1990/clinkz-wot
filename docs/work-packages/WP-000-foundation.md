# WP-000 — Foundation

Foundation supplies generation and monotonic time. The crate that grows a
buffer, admits work, acquires a route or promises a result owns its limit and
last release. [Foundation](../spec/foundation.md) · [Time domain](../amendments/WP-100-time-domain-v1.md)

## Capacity and progress at the enforcing owner

Migrate concrete users of the flat resource schema and work vector with the
operation they serve. A TD walk or Preparation search that delegates, retries
or rewinds needs a cumulative bound across turns. Discovery needs to tell a
resumable step from an I/O wait or exhausted job. A finite execution turn can
often be bounded by its native poll and supplied storage. Account for work
performed synchronously through callbacks. [Resource migration](https://github.com/yushun1990/clinkz-wot/issues/335)

Keep checked clock arithmetic and generation helpers for callers using them.
The [Host Read implementation](../../servient/finite/src/host_consumer.rs) bounds
installed names and private candidates and counts accepted Reads together
with retained values. Preserve directory and staging bounds where dynamic.
Migrate the Read limit to its actual resource or retire it with the
held-result rule. Require a real supplier and product need for additional
job, control, retained-value or overlap limits. Test refusal at zero,
last-unit races and release separately for the populations that remain.
[Host scope and results](WP-400-servient.md#manage-a-thing-by-name)

During cutover, hold a result that still counts against the last unit of an
existing shared limit. Dispose of it and race two callers for the released
unit. Ordinary acquisition secures rollback and backs accepted work through
retirement. For a deployment promising capacity under contention, exhaust
the ordinary pool and use the backed supply at each affected owner.
A stage, physical reply, outcome and held value can release at different
times. Exercise both a mapped success with no payload and an ordinary Read
whose body allocation fails after classification. Settle each on the original
work with its known effects and rights, then retire its actual resources.
Preserve cancellation, clock reset/wrap and exhaustion across migration.
[Time contract](../amendments/WP-100-time-domain-v1.md) ·
[Finite staging and held results](../evidence/finite-producer-publication.md) · [Caller-owned execution](../evidence/constrained-finite-execution.md)

In [composed Producer staging](../../servient/src/producer_composition.rs)
the description ceiling multiplied by 512 contributes 8 MiB of allowance
even for a small TD. Measure heap use separately. Replace it
with bounds on actual expansion and simultaneous scratch. Release scratch
at last use. Preserve real aggregate promises, rollback and readiness across
retry. Reuse valid coverage and cover the cost of any work repeated.

[`ProducerFiniteSettlement::complete`](../../servient/finite/src/producer_capacity.rs)
walks the unread FIFO. Storage reservation alone cannot pay for that walk.
Keep the work covered until the implementation changes. Options include a
bounded append or finishing in place and draining later in order. With a
nearly full queue and new starts disabled, exercise the smallest promised
cleanup turn without extra handoff credit. Verify eventual release under
the documented drive contract, first cause and order. A short turn that
defers progress does not by itself establish a permanent stall.
[Capacity fixture](../../servient/finite/tests/native_ingress/capacity.rs)

## Remaining callers of legacy accounting

| Live path | Mechanism and removal dependency |
| --- | --- |
| Caller-driven finite Consumer | HTTPS, variable destinations, structured Reads and Writes, native Thing-root operations and Discovery's separately authorized device calls use `ConsumerRegistry`, `ConsumerExecutionRegistry` and `ConsumerCalls`. The HTTP compiler adapter supplies bounded legacy preparation for these operations. The owned HTTP reuse compiler checks a shared definition against a new target. The downstream linked compiler also yields while constructing an owned program. The adapter, erasure and footprint-backed installation can retire when their successors cover the selected data and security roles, durable lowering and any actual resumable work. Migrate native occupancy, validation and cancellation with the actual result and loan owners. [Finite preparation](../../planning/src/open_consumer/finite.rs) · [HTTP compiler callers](../../protocol-bindings/protocols/http/src/lib.rs) · [HTTP definition reuse](../../protocol-bindings/protocols/http/src/definition/preparation.rs) · [Device authorization](../../discovery/examples/secure_discover_read.rs) |
| Continuing Consumer Actions and Notifications | Their operation-specific preparers and associations use budgeted TD walks, joint control/continuation checks, and account-backed storage through original settlement. Use the mixed Host registration for the supported Action cases. Preserve manual HTTP, wider data and split-provider execution until each has equivalent coverage. Migrate Notifications with demand, original reply ownership and isolated Stop/cleanup. The caller-owned Action driver and its qualified serial facility remain independently deployable. [Action preparation](../../planning/src/open_consumer/action.rs) · [Action execution](../../servient/finite/src/consumer_action.rs) · [Notification preparation](../../planning/src/open_consumer/notification.rs) · [Notification execution](../../servient/finite/src/consumer_notification.rs) |
| Producer publication and execution | The static route uses `PropertyReadPlanCompiler`, artifact and route footprints, `PollServerBinding` and its caller-owned work and reply slots. The finite Host Producer preparers still use a bounded TD cursor. The native installation, composed publication, and HTTP Binding still enforce actual ingress and retirement with declared allowances. Replace each projection with its native route, handler, reply or cleanup owner once that successor can preserve the original rollback and release. A supplied reply cell can implement custody directly. [Static owner](../../servient/src/property_read.rs) · [Host installation](../../servient/src/producer_installation.rs) · [Composed publication](../../servient/src/producer_composition.rs) · [HTTP preparation](../../protocol-bindings/protocols/http/src/finite_preparation.rs) |
| Discovery and field commissioning | Discovery bounds TD admission inside its own retrieval. The constrained preparer uses typed limits, a ledger and resumable semantic loans under its caller's budget. Replace these consumers with bounded owner-local jobs that preserve cumulative progress across refuses, retries and abandonment. Prepared-only and borrowed execution can omit those jobs. [Discovery TD admission](../../discovery/src/http/admission.rs) · [Field preparer](../../tools/architecture-fixtures/constrained-consumer/src/preparation.rs) |

The flat table and generated profiles still supply these implementations
through Foundation. Their compatibility check protects the live table.
Remove the corresponding limits, queries, footprints and work-vector
parameters as their real owners take over. A shared quota needs a stated
unit, enforcing owner and release point. The historical fixture generator
and its profile comparisons have retired to the recorded revision.
[Foundation generator](../../foundation/build.rs) ·
[Profile validation](../../tools/check-resource-limits.sh)
