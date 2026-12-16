# Engine architectural necessity and overhead

**Topic 0138 · DISCUSSING** · A proposal for the Engine and its generic Binding SPI.
[ADR-0028][adr] remains in force. Recommendations that change observable
guarantees need separate decisions before implementation.

**First remove obligations that make independent operations fail.** Holding a
cached integer can block another Thing's live Query. A single worker pair can
require 4,096 identical checks and still exclude a second compatible program.
Neither restriction follows from offering a complete Thing. Keep complete
admission, protect the original work and retire real resources. Ask what could
still go wrong at each handoff before adding another check or record.

The review covers [#347][reads], [#348][api] and [#349][rev349] through
[8d6c1590][base], plus [#350][rev350] at [6f55609d][mixed] and
[#351][rev351] at [4ae4e36a][history]. The latter revisits workspace proposals.
Source links and mixed Host experiments use the #350 snapshot unless specified.
The older caller-driven paths illustrate choices that could carry into new
capabilities. Concrete Binding optimization is outside this proposal.

## Which decisions belong to the application?

**Let the application define policy. Retain enforcement where the Engine
controls an effect or delivery.** The [module boundaries][boundaries] already
give the integrator trust, business state and access policy. Login, tenant
membership, delegation and who may stop a pump depend on that application.
The Engine needs to know which admission and invocation a call addresses.
Those identities remain necessary even on a single-user board that replaces
a pump under the same name. A fixed grant can be checked by construction.
Anything that can be withdrawn during a wait needs a live decision before use.

* **Local instrument.** Possession of a confined handle can convey a fixed
  grant. The Host already permits an absent principal. Yet [ordinary lookup][clients]
  mints an independent client with [three locks][gates] and a revocation
  channel. The resulting Thing view exposes no client revoker.
  `ConsumerScope::get` made two allocations requesting 448 B.
  `ConsumerClient::get` made none. **Simplify now.** Use a fixed scope grant
  for these views, retaining registration and shutdown fences. Keep independently revocable
  clients for callers who need them. Sharing a revoker would let one caller
  disable another. A [scope-wide client][listing] that can list every name is
  too broad to hand to a restricted tenant.
* **Gateway.** In the [two-operator test][operators] one Thing uses different
  credentials concurrently. Revoking Alice under peer silence leaves Bob's
  reply usable. An application check before queueing cannot prevent a later
  send after revocation, a changed destination receiving credentials, or
  disclosure to the wrong recipient. Bind the application's grant to the
  original request. Enforce applicable limits at the [last reversible effect][gateway]
  and [at disclosure][security], including cached data. The Binding supplies
  peer evidence and confines credential use. The application decides whether
  to delegate to the outbound leg. A `nosec` Form grants no business permission.
  No generic tenant directory or mandatory user ID is needed.
* **Producer controls.** The older finite Action owner [copies the invoker's
  ID][principal], [denies a different ID][raw] before the handler's policy
  and [filters QueryAllActions][all] the same way. Bob has the [allow
  scope][caller] accepted by the [test policy][policy] yet his [correctly
  routed Query fails][bob]. A delegated operator cannot inspect Alice's job.
  Conversely, equal local names across issuers or two anonymous callers cannot
  establish a shared right. **With Producer Action work**, keep the restrictive
  default until the application can authorize this caller for this original
  job and operation, including each listed job. Allow an explicit scoped grant
  to replace ID copying and comparison. Simply deleting equality would expose
  other jobs to callers passing today's coarse test policy.

## How much should a linked Binding have to prove?

**Trust implementation conformance. Qualify the actual assignment.** A linked
Binding already controls [wire interpretation, correlation and native
effects][native]. A second self-report cannot detect a consistently incorrect
correlation. Exercise violations in development and conformance tests. Keep
safe, fallible Rust boundaries while independently supplied values can
disagree. Three cases separate redundant checks from real dependencies.

1. **Stable support.** Notification [attachment][bind] checks NoSec support.
   [Each dependency check][support] asks again even though the
   [qualification revision][access] covers that answer. **Remove the repeat
   now.** Keep revision comparison, current authorization for the requested
   recipient and actual payload validation. A credential can expire while
   support stays constant. Similarly the older Producer can [verify ingress
   twice around policy][ingress] and [twice again at delivery][delivery].
   With Producer migration, reuse verified facts within a decision only where
   the [verifier's revision][verify] covers all relevant changes. Retain fresh
   verification for time-dependent evidence or changed claims and the separate
   disclosure decision. A callback can invalidate a real dependency.
2. **A new result.** The [Read SPI][read-spi] owns decoding and validation.
   Servient [checks reported media][classify] and [looks up the same branch
   for status][status]. **Simplify now.** Resolve the classified branch once
   and derive fixed media from it. Preserve evidence before body failure,
   declared application failures and validation of actual peer data once at
   its owner. A newly supplied branch index still needs a safe lookup.
3. **One receipt.** An Invoke can [publish and return the same receipt][receipt].
   Servient [publishes the return again][accept] and [checks pointer equality
   and callback variants][observe]. **Replace dual reporting now.** Give
   Invoke one way to publish a receipt inline or late. Distinguish Query and
   Cancel responses by type. Keep the new integer's domain check, first
   response and later authoritative job evidence. Preserve the [original
   callback right][role] through last native access. A timed-out Invoke may
   need its late receipt to recover the only usable control right.

## What should admission establish once?

**Retain [complete ordinary admission][coverage].** A valid TD can describe an
alarm the deployment cannot receive. A caller may choose it only after reading
pressure. Delaying qualification until first use would turn successful
consumption into a partial promise. Offer inspection or a truthful smaller
individual for narrower uses. TD owns effective meaning, Preparation owns
coverage, Core defines the interaction and Servient commits the [actual
assignment][assignment]. Each has a different failure to catch.

**Remove repeated work on immutable facts now.** When one Form supplies Invoke, Query and
Cancel, [Action lowering][lower] independently [resolves that index][form]
three times. Each resolution builds [two buffers][buffers]. The three live
resolutions requested 42,240 B against 14,080 B for one. Borrow common target
and security facts once per distinct index. Keep role-specific data and control
compatibility. [Preparation][ordered] also traverses [ordered, unique TD
maps][td-map] whose entries [Core sorts and checks again][author]. Preserve
early growth bounds and let checked ordered construction skip the extra pass.
Arbitrary author vectors still need checks.

A typed compiler and worker supplied together can convey their match directly.
Independently supplied [erased workers][erased] still require a safe match and
actual media, service and loan qualification. [A later callback invalidates an
earlier worker][invalidation] in the downstream fixture. Keep the [final pins
together at publication][commit] for mutable dependencies. Immutable facts
need no fresh callback.

### MixedPair repeats checks and misses sharing across Things

[One replaceable type pair][mixed-pair] governs the worker set. [Installation][install]
crosses every Read and Action, running two linear worker searches, reference
acquisitions, downcasts and a callback seeing only the workers. One unchanged
pair produced 1, 64 and 4,096 callbacks at 1×1, 8×8 and 64×64 entries.
Two Read program types using the same worker type plus one Action failed
whichever pair was selected. Dispatch already uses the installed assignment.

The [shared-cell case][shared-cell] rejects a mixed Thing when a Read loan can
occupy Cancel's frame. In a loopback variation, splitting the same TD into two IDs
with the same workers and one Servient allowed both to install. Holding the Read
loan caused Cancel backpressure before submission. Releasing it allowed an
acknowledged retry. This is releasable contention unless overlap was promised.
A Query retaining the sole lane until Cancel arrives would make Cancel
impossible. Splitting the registrations cannot fix that cycle either.

**Correct now.** Use construction where the assembler owns disjoint facilities.
Otherwise check each distinct combination of program types and actual workers
once while its structural facts hold. Allow multiple combinations. Keep
entry-specific conditions separate. Qualify progress at the owner of the
shared facility, even across registrations. Requalify changed dependencies.
Distinct types alone prove no separation. If a deployment offers [overlap][explicit],
it must still reject assignments unable to supply it.

## What should a held handle or finished call cost?

### Stop looking up a held Thing by name

On [8d6c1590][old-lookup] and [#350][lookup], a held view locks the directory,
looks up its key and compares the serial. Read and [Invoke][invoke] pin client
access again at acceptance. Every Thing competes with unrelated calls and
management. **Change now.** Keep lookup and conditional replacement by name. Give a view a
weak reference to its original registration. Upgrade and check its
[gate][pin] and client before exposing member information. An old registration
can survive replacement, so upgrading alone would allow stale use. Weak
references retain the allocation until the last view drops. Strong references
would also let idle views delay drain. Keep member lookup for new names
and recheck live dependencies across waits or callbacks.

[Repeated send withdrawal][revoke] woke all eight already-sent parked Reads
on each of three calls, with a repoll between calls. Suppress unchanged
broadcasts. Keep wakes for real transitions, including full revocation under
[silence][wait]. A partial write can still need a send. A completed submission
can still have permission to disclose its reply.

### End a cached Query at handoff

[Invocation::run][query] subscribes before finding a terminal hit. It skips
native polling but takes a Query slot, allocates an [exchange][exchange],
constructs a waiter and call, then locks the job again. [ControlResult][result]
retains the [job and registration][job]. With one slot, holding a cached
integer blocked both a cached Query and a live Query on another Thing.
After removal that result alone kept an unused Read worker alive until drop.

**Change now.** Decide under the job lock once, including terminal evidence, close,
deadline and authorized disclosure. Return the ID, evidence and value.
No native exchange remains. The hit requested 352 B. The settlement cell
alone has a 288 B layout. The [sole waiter][finish] writes a disposition
and [drop][abandon] fills it on abandonment. Nothing subsequently consumes
that stored cause. Use return or drop to settle once. Keep the cause wherever
a surviving report or cleanup needs it. Live calls still need their actual
callback, loan and late-evidence lifetimes.

### Tie limits to what remains owned

| Mechanism | Actual resource and proposed disposition |
| --- | --- |
| [Scope limits][limits] | **Retain** name and candidate bounds for directory and staging growth. Bound live Engine records and jobs. Reserve independent control capacity where necessary to avoid starvation by the jobs themselves. The Binding owns native lanes and buffers. Scope atomics count holders across Things and cannot measure that backing. |
| [Held results][resultValue] | **Reconsider now.** One empty owned Read consumed the only Read slot across Things. Once a value transfers completely, release active capacity. Keep real loans until release. The [current drain promise][drain] includes held results. Preserve a small participation token until explicitly changing that promise. Make any aggregate limit on detached values a named deployment policy. Removing it gives up that aggregate bound. |
| [Fixed zero limits][zero] | **Resolve now.** Read/Invoke/per-kind control limits of 0/1/1 and 1/0/1 admitted the mixed Thing then always refused the disabled operation. 1/1/0 failed installation. Reject permanent impossibility consistently or explicitly separate administrative denial from capability. Ordinary contention needs no reservation or numerical proof of idle fit. |

## Which guarantees justify coordination?

**Retain local ordering at the effect.** A valid terminal callback can make a
queued Cancel ineligible. [Bounded, non-reentrant submission][submit] under
the job lock orders that transition and the actual send. Keep arbitrary
callbacks outside the lock. A second submission after success would violate
this SPI. Test that invariant during Binding development. Retain the submission
flag as evidence across timeout or abandonment even if the duplicate-call
guard is removed.

[Local close, withdrawal, remote acknowledgement,
terminal evidence and physical release][safety] answer different questions.
Timing out and replaying an Invoke can duplicate its effect. Preserve the
[winning deadline][time], first committed disposition and separate disclosure
decision. Do not infer remote cancellation from local abandonment.

**Reconsider exact ordering of local reasons now.** [Timestamping][stops] the
first successful send withdrawal and local close lets a [delayed poll][stopcase]
distinguish which happened first. With both preceding expiry and no send,
the difference may be only the reported reason. An application might audit
that distinction. Without such a use, specify deterministic precedence among
still-unsettled local reasons at decision time. Keep the evidence needed to
resolve a deadline race. This would change [tested precedence][precedence]
and cannot rewrite an already settled cause.

**With the next control convention**, keep [single submission, mandatory
overlap, acknowledgement rules, equal standing of conflicting terminals and
integer roles][controls] local to that convention. [One Action provider][provider]
also excludes independent implementations for different Actions. Allow a
serviceable serial schedule or a different submission handoff when needed,
preserving [the receipt and each control's own result][semantic]. A schedule
that strands Cancel behind a held Query fails that test.

## What to remove as capabilities change

* **Immediate Read.** [Two watches and an optional timer][watches], a
  [mutex-backed observation record][call] and a boxed future serve pending
  exchanges. With the next Read SPI change, let a checked local result go
  straight to authorized handoff. If it can yield, register and recheck before
  parking to avoid lost withdrawal. Keep synchronous disposal on the borrowed
  path. A real callback outliving it requires acknowledged transfer of custody.
  A boxed ready Read requested 280 B both directly at the SPI and end to end.
  A zero-sized future requested zero. The outer Read future occupied 1,712 B
  inline. These sizes do not establish a universal heap charge.
* **Caller-driven execution.** A successful [borrowed result][borrowed]
  runs [currentness][current] three times, reaching [definition checks][definition]
  six times. Hoist stable shape and support, including [Notification schema
  checks][notification] covered by a [stable revision][data-revision].
  Keep availability, permission after callbacks and
  validation of [views that can change][view]. When composing a gateway, scope
  the [thread-local reentry guard][turn] to the driver or borrowed state it
  protects. It currently excludes independent nested drives. Keep recursion
  bounded.
* **Reservations and cleanup.** The [manual Consumer path][manual]
  charges peak body, scratch, cleanup and outstanding work, sometimes also an
  instance quota. Keep that second count only for an independently promised
  limit on outstanding calls. [Producer staging][composition] charges the [16,384 B TD limit][td-limit]
  × 512 against [global live and temporary ceilings][banks], retaining
  [8 MiB of logical allowance][stage]. This can reject a small description
  without allocating 8 MiB. [Retries][retry] repay
  [quadratic comparison allowances][work] before readiness. Bound real growth
  at its owner and charge repeated work only where it recurs. Keep explicit
  aggregate promises, rollback, independent Form checks and live readiness.
  [Queue credit][credit] can block a ready close with an [empty FIFO][closure]
  despite a [reserved record][close]. Use that record or fund completion with
  cleanup so the last reply can retire under load.
* **Events.** The [older path][fifo] requires a per-subscription queue. With
  demand-driven delivery make prefetch optional. Using two slots and
  `DropNewest`, inject one loss indication before A or between A and B.
  Drain after all three inputs. Both traces expose A at sequence 0, B at 1,
  [cumulative loss][loss] 1. A reader at that point cannot locate the gap.
  A driver observing every turn can see when the counter changes. Signal an
  [attributable gap][gap] before the affected handoff, isolate bad occurrences
  while dependencies hold and preserve distinct equal Events and exclusive
  replies. [Producer emission][events] needs independent progress per
  committed facility. A one-way emission needs no response wait, per-subscriber
  Engine receipt, automatic expiry or total order across Things.

## Evidence and limits of inference

On [6f55609d][mixed], release tests passed for downstream `host_thing` (64),
finite Servient `consumer_action_callbacks`, `native_ingress` and `notification`
(28, 27 and 48), and the constrained fixture with `host-meaning,prepare` (48).
The additional finite `action_lifecycle` suite passed all 16 on [8d6c1590][base].
The Producer Action code and test cited above are identical in both snapshots.
These results establish behavior in those cases. They do not justify the
policy choices.

The disposable downstream probes used Linux x86-64, an i5-10400F and Rust
1.95.0 in release mode. Install one authored Read and one continuing Action
per Thing. Classify a primary empty owned octet stream and return a boxed
`ready`. Invoke with 2, record submission and complete the first Query inline
with 7. Hold the next result with one slot per kind. Count pair callbacks at
installation and use a weak worker reference to observe retention. A separate
counting allocator recorded requested layouts, excluding allocator metadata.
The Form comparison isolates simultaneous resolutions of one fixed NoSec Form
with all three operations and integer inputs and outputs from 0 through 10.

| Timed operation | Median | Range |
| --- | ---: | ---: |
| Held Read, one registered Thing | 605 ns | 601–615 |
| Same key, 256 Things | 676 ns | 672–685 |
| Cached Query | 351 ns | 348–353 |
| Authorized `state()` inspection | 59 ns | 58–61 |
| Four independent Reads, shared scope | 3.37 million/s | 3.00–3.64 |
| Four independent Reads, separate scopes | 6.10 million/s | 5.36–6.39 |

Timings used the ordinary allocator on CPUs 0–3. After warmup, serial cases
rotated and parallel cases alternated over nine rounds of 100,000 calls per
worker. The timed loop included construction, immediate polling, `black_box`
and drop, excluding setup, deadlines and I/O. Each thread had a distinct
client, key and Thing, with four names per directory. No quota was exhausted
during timing. Splitting scopes changes the directory, counters and shared
references together. The contribution of
each remains unknown. State inspection has fewer obligations than a Query.
Neither comparison predicts a removal's speedup, network throughput or
embedded fit.

[adr]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/ADRs/0028-capability-oriented-engine-composition.org#L14-L39
[reads]: https://github.com/yushun1990/clinkz-wot/pull/347
[api]: https://github.com/yushun1990/clinkz-wot/pull/348
[rev349]: https://github.com/yushun1990/clinkz-wot/pull/349
[base]: https://github.com/yushun1990/clinkz-wot/tree/8d6c15903f542ba32afc599e542defd1ce9b45fa
[rev350]: https://github.com/yushun1990/clinkz-wot/pull/350
[mixed]: https://github.com/yushun1990/clinkz-wot/tree/6f55609d6acd366cf4eed44c2e0ea68ba103d497
[rev351]: https://github.com/yushun1990/clinkz-wot/pull/351
[history]: https://github.com/yushun1990/clinkz-wot/tree/4ae4e36ac954feaba7bdcb1f24a40054d45e2f64
[boundaries]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/architecture/20-module-boundaries.md#L3-L13
[clients]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L255-L281
[gates]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L530-L581
[listing]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L633-L663
[operators]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/host_thing.rs#L2433-L2518
[gateway]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/spec/runtime-safety.md#L94-L118
[security]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/spec/interaction-core.md#L78-L92
[principal]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/action.rs#L946-L963
[raw]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/action.rs#L1029-L1071
[all]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/action.rs#L1166-L1192
[caller]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/tests/action_lifecycle.rs#L41-L49
[policy]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/tests/action_lifecycle.rs#L105-L125
[bob]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/tests/action_lifecycle.rs#L553-L615
[native]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/spec/binding-spi.md#L53-L69
[bind]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/consumer_notification.rs#L267-L297
[support]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/consumer_notification.rs#L65-L95
[access]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/consumer.rs#L147-L166
[ingress]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host.rs#L775-L841
[delivery]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host.rs#L1531-L1596
[verify]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/finite.rs#L213-L234
[read-spi]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L185-L209
[classify]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L824-L883
[status]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L504-L521
[receipt]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/support/host_action.rs#L1157-L1164
[accept]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L458-L481
[observe]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L200-L268
[role]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer/action.rs#L86-L101
[coverage]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/spec/planning.md#L5-L36
[assignment]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/spec/planning.md#L68-L89
[lower]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/planning/src/host_consumer/continuing.rs#L108-L180
[form]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/td/src/individual.rs#L215-L235
[buffers]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/td/src/semantic.rs#L374-L393
[ordered]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/planning/src/host_consumer.rs#L347-L451
[td-map]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/td/src/thing.rs#L89-L96
[author]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L399-L439
[erased]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L317-L341
[invalidation]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/support/host_action.rs#L724-L762
[commit]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L490-L516
[mixed-pair]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L211-L267
[install]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L424-L456
[shared-cell]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/support/host_action.rs#L1010-L1087
[explicit]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/work-packages/WP-400-servient.md#L52-L82
[old-lookup]: https://github.com/yushun1990/clinkz-wot/blob/8d6c15903f542ba32afc599e542defd1ce9b45fa/servient/finite/src/host_consumer.rs#L623-L650
[lookup]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L763-L795
[invoke]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L412-L455
[pin]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L460-L501
[revoke]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L596-L615
[wait]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/host_thing.rs#L1133-L1174
[query]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L531-L614
[exchange]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L85-L103
[result]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L285-L302
[job]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L36-L64
[finish]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L133-L159
[abandon]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L271-L283
[limits]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L27-L130
[resultValue]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L857-L874
[drain]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/work-packages/WP-400-servient.md#L9-L29
[zero]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L440-L451
[submit]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer/action.rs#L148-L211
[safety]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/spec/runtime-safety.md#L134-L153
[time]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/amendments/WP-100-time-domain-v1.md#L46-L56
[stops]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L539-L655
[stopcase]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/support/host_action.rs#L1447-L1588
[precedence]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/work-packages/WP-400-servient.md#L86-L99
[controls]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer/action.rs#L7-L24
[provider]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/planning/src/host_consumer/continuing.rs#L72-L135
[semantic]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/spec/interaction-core.md#L114-L136
[watches]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L679-L720
[call]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L658-L736
[borrowed]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/borrowed_consumer.rs#L312-L353
[current]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/borrowed_consumer.rs#L428-L446
[definition]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/borrowed_consumer.rs#L62-L86
[notification]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/consumer.rs#L617-L644
[data-revision]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/consumer.rs#L28-L35
[view]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/execution/read.rs#L89-L94
[turn]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host.rs#L53-L86
[manual]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/consumer.rs#L932-L1029
[composition]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/src/producer_composition.rs#L564-L612
[td-limit]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/planning/src/finite_producer.rs#L15
[banks]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/src/producer.rs#L45-L64
[stage]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/src/producer_composition.rs#L697-L708
[retry]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/src/producer_composition.rs#L771-L808
[work]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/src/producer_composition.rs#L247-L282
[credit]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host.rs#L1441-L1456
[closure]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/tests/native_ingress/capacity.rs#L374-L398
[close]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/producer_capacity.rs#L191-L210
[fifo]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/notification.rs#L595-L678
[loss]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/notification.rs#L1530-L1564
[gap]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/spec/interaction-core.md#L266-L276
[events]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/ADRs/0028-capability-oriented-engine-composition.org#L69-L97
