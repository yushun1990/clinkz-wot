# Foundation — ownership, capacity and bounded progress

Foundation supplies generation and monotonic time primitives. Resource limits belong
to the owner that can enforce them. Host and caller-owned deployments use the same
rules for acceptance, effects, handoff and retirement. They can supply different
storage, clocks and drivers. [Time domain](../amendments/WP-100-time-domain-v1.md) ·
[Resource decision](../ADRs/0027-resource-ownership-and-interaction-acceptance.org) · [Current composition](../ADRs/0028-capability-oriented-engine-composition.org)

`RES-OWNER-001`: Each owner MUST bound growth where it occurs. Servient bounds
candidates, instances, calls, continuations, accepted handoffs, draining work and
results it retains. A detached outcome belongs to the recipient. Bound both
item count and backing bytes where either can exhaust the owner. A fixed
number of slots of bounded shape can establish both. TD, Planning, codecs,
access services and Discovery bound the input, expansion, intermediate
storage and populations they control. Bindings own native buffers, ingress,
retry and last-user release. An idle mapping need not occupy a call slot.

Every limit must protect an exhaustible resource or a stated product
commitment at an owner that can enforce it. Bound simultaneous candidates
and installed names where those populations can grow. Vacating a name does
not free the displaced work. Use distinct call, job, Query or Cancel limits
only for real retained state, isolation or progress guarantees. A caller-owned
future alone creates no second Engine population to count. A fixed deployment
can establish a bound by construction.

Use a native queue, lease, receipt, allocator or supplied cell where its
ownership, bounds, failure and release meet the interaction contract. Each
layer manages what it retains. Document its supported progress and failure
conditions. Ordinary admission qualifies the actual composition and applicable
known restrictions. It requires no Engine resource account, transitive
footprint, or quantitative proof that even one call fits at idle. A first
call can encounter a limit and sustained contention can continue to refuse
work. Attribute refusal to the enforcing owner.
[Assignment qualification](planning.md#the-contract-of-ordinary-consumption)

A loan of usable storage excludes competing use for its lifetime. A shared
immutable allocation has one backing owner through its last reference. Any actual
recipient, queued record or independent association needs backing for the state
it actually retains. Dynamic growth enforces its bound at or before growth and
releases provisional claims if construction fails.
A byte debit alone cannot supply the promised storage. Measured heap, overlapping
logical allowances and native or kernel memory describe different quantities.

**Shared ceilings.** A deployment offering an aggregate limit MUST identify its
participants, the unit they compete for, its sharing policy and release point.
A shared pool, a native facility or an explicit permit can conserve the last
unit across concurrent and reentrant admissions. A permit can enforce a tenant limit
in addition to an exclusive native slot. Fixed partitions are valid only if their
sum respects the ceiling and the policy permits unused capacity to stay in one
partition. Independent pools imply only their local limits.

## Migration of existing limits

During migration, every counted holder, including an old result taken but still
held by its caller, keeps its unit through the promised release point. Coexisting
paths draw on the same remainder or account for each live claim in exactly one
permitted partition. To replace the pool outright, fence all old admissions and
drain every counted holder or transfer the outstanding claims and release duties
exactly once before opening the new capacity. A deployment can retire an obsolete
ceiling with its configuration and checks. Accepted work still owns its backing.

## Acceptance and handoff

`RES-HANDOFF-001`: Before acquiring a reversible resource, its owner MUST
secure the means to undo that acquisition and return the protected inputs.
At acceptance, secure the original identity, input or loan, any exclusive
reply or continuing right, and a way to settle once and retire or transfer
the actual obligation under the supported failure and drive conditions.
Before consuming a one-use input or allowing an effect to escape, secure the
means to retain any mapped evidence or right that the next step could lose.
An existing request record can carry a failure disposition. A required
reciprocal reply with no mapped failure, or an Invoke promising later control
through a single token, needs usable backing for that particular obligation.
Settlement, rollback and local retirement must work when ordinary pools fill.

Acquire payload storage and scratch as needed. Before reporting whole-value
success, validate the actual value, check disclosure and supply backing for
its promised lifetime. Keep a committed value or loan until disposal or
acknowledged transfer. A fallible Read can grow a response after sending the
request. A body cap is a rejection limit. It does not reserve that many
bytes. If growth fails, settle on the original work with the established
evidence and retain its rights. [Outcome](interaction-core.md#error-and-retry-contract)

## Detached outcomes

An outcome is **detached** when authorized handoff transfers the complete
snapshot and its stable metadata, provenance and evidence. The recipient
can use and drop it independently of the original registration, job,
worker, loan and release path. Immutable data can be shared with independent
backing. A retained ID conveys no capability to act on a successor.

A detached outcome MUST consume no live interaction, invocation or control
slot and participate in neither registration nor scope drain. This applies
to owned success and declared error bodies, cached values, Pending answers,
acknowledgements and final failures, including a proven pre-send timeout.
Do not retain an exchange or participation token through a wrapper. The
application owns transferred bytes. Only a separately justified retained-value
limit can constrain outstanding snapshots, independently of live work and drain.

Separate the snapshot from any surviving obligation. Unread Engine records,
exclusive replies, actual loans, callbacks, jobs, retryable cleanup and
promised late retrieval retain the resources and participation they still
need. A loan can keep a cell after its lane is free. Dropping a result
cannot release someone else's callback. Release each charge at the end of
the corresponding use or transfer the entire obligation to an acknowledging
owner. [Drain](runtime-safety.md#cancellation-and-late-results) · [Action evidence](interaction-core.md#actions)

## Deployment guarantees

A deployment may demonstrate fit under specified idle conditions,
guarantee delivery of valid in-range results after acceptance,
or protect an eligible start under contention. Name the operations, sizes,
concurrency, validity interval, drive assumptions, suppliers and release
points relevant to the claim. A lasting floor must survive later admissions
and changes to supply. A future availability commitment needs usable supply,
including temporary overlap, at every bottleneck when the commitment begins.
Backing can be dedicated, interchangeable or supplied by a native owner.
Refuse a guarantee its suppliers cannot honor.
[Publication](runtime-safety.md#producer-publication) · [Original handoff](binding-spi.md#producer-matching-and-custody)

## Bounded work and configuration

`RES-WORK-001`: A public drive MUST bound the work until it returns. Use a
bounded native or handler poll, a byte slice, or a cursor over a bounded number
of records or nodes. Include all synchronous callbacks and any sibling execution
the deployment explicitly supports in that bound. Refuse unsupported reentry
at the drive boundary. Split, restrict or decline callbacks whose inclusive
cost exceeds the supported turn. A passive observation or zero-sized batch invokes no linked
code. A direct operation may finish within its bound. On a real yield retain
only the state required to resume and the original owners. Distinguish advancement
or a runnable yield, waiting for an identified event, exhausted job limits and
terminal outcomes. Host and manual entry points take the operation they can
drive without a general `WorkBudget` or per-member credit factory.

Input size, fan-out and a forward-only algorithm may already bound a whole
job. Where repeated probes, fallback, nested scans or rewind could exceed its
promised total, the owning job enforces a nonrenewable allowance. Debit before
the visit or callback. Delegates draw from the same remaining balance across
resumption, rewind and alternatives. Exhaustion ends that job. A long-lived
conversation bounds each demanded handoff and its retirement. A Binding, SDK or
optional application buffer bounds the ingress it retains. A slow-reader or
later-receipt guarantee needs actual backing at its promising owner.
Closing existing work has its own bounded path under admission pressure,
including when new starts are disabled. Cover traversal, insertion,
callbacks and destruction within the promised drive bounds. Reserved
settlement storage alone supplies no execution time. Preserve any promised
ordering and progress with full queues.

`RES-SCHEMA-001`: An owner exposing a configurable limit MUST define its unit,
enforcing owner, protected resource or commitment, sharing scope, finite
default, zero or omission behavior, refusal and release point. A fixed slot or native
facility with qualified bounds needs no configurable field. An omitted setting
must still bound growth. Recheck changes only where the prepared definition or
actual assignment depends on them. At failure identify the enforcing scope and
phase, the applicable limit and amount where safely known, retry disposition
and effect certainty. A bounded fallback must work with diagnostic storage full.

The [flat numeric profiles](../resource-limits.csv) are restricted input to
the existing Foundation generator and historical performance fixtures.
New owners define only their applicable settings. Remove the table and its
compatibility checks with their last consumers. [Migration](../work-packages/WP-000-foundation.md)

## Host allocation and environment failure scope

`RES-ENV-001`: Ordinary saturation, cancellation and supported allocation failure
MUST preserve first cause, protected owners and release. Before acceptance return
original inputs, as soon as any rollback loan ends. After acceptance preserve late
evidence and retire in place or transfer to an available, acknowledging owner.
Process abort, a stopped driver and an opaque SDK have their own failure domains.
Allocator recovery, hard RAM, latency and hardware claims require evidence for the
actual target, including stack, allocator, callbacks, interrupts and native
infrastructure where applicable. A deadline on the supplied monotonic clock
fences an expired obligation when observed. Cooperative callbacks run until
they return.
