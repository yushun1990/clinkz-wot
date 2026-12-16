# Engine architectural necessity and overhead

**Topic 0138 · MIGRATED** · Engine and generic Binding SPI

[ADR-0029](../docs/ADRs/0029-application-trust-and-interaction-lifetimes.org)
records the decisions under ADR-0028. Follow the [current domain owners](../docs/spec/authority.toml)
and [implementation migration](../docs/work-packages/WP-400-servient.md).
The discussion and experiments below preserve the reasoning at the
[independently reviewed revision](https://github.com/yushun1990/clinkz-wot/pull/352#pullrequestreview-6367951987).
Implementation suggestions are illustrative. The [remaining questions](#remaining-open-questions)
belong to the capabilities and deployments making those promises.

A controller consumes a pump once and can choose later to read pressure, start
calibration or subscribe to alarms. A gateway can hold an incoming reply while
it reads that pump. A board can serve one typed request in one cell. Each
needs the correct operation, data direction, original rights, attributable
outcome and a way to finish locally. Their coordination costs depend on what
each actually shares or retains.

After the [independent review][review], the investigation proposed three changes.

* [Remove general Read × Action pairing](#qualify-shared-facilities-where-they-can-block-progress).
* [Exclude fully detached outcomes from live capacity and drain](#let-the-caller-keep-a-result-without-keeping-a-live-call).
* [Separate Producer retirement from business Cancel](#separate-producer-retirement-from-authorized-business-cancellation).

The [evidence](#evidence-and-limits-of-inference) covers two Host revisions
under [ADR-0028][adr] and the [then-registered contracts][map].

## Owner decisions

### Admit the complete supplied interface

Retain the boundary established by [ADR-0026][admission-decision] and carried
forward by [ADR-0028][adr]. The Engine must never implicitly narrow a TD.
**Partial consumption and a separate API to admit a named operation from the
unchanged TD are declined.** Neither is a future work item.

[Coverage][coverage] includes effective named and root operations, actual
members, both data directions, security, response branches and all applicable
later choices on the original work. A Consumer can select a sufficient
alternative Form and a permitted security alternative. A redundant unsupported
Form can be harmless. A missing alarm, a Query that cannot address the issued
job or a missing reciprocal reply path defeats coverage. A Producer owes
[every alternative it advertises][producer-cover].

**Cost accepted by the Owner.** A dashboard can no longer admit the vendor's
new TD after the vendor adds an [unsupported alarm][alarm], even though the
Read still works. Inspection can explain the refusal but grants no executable
access. An application needing a narrower interface must supply a truthful
revised TD upstream of admission, using a trusted author where needed.
Preserve provenance, inherited facts, security and coupled effects. Hiding a
writable member cannot narrow an unchanged root `writeallproperties` effect.
Without an authoritative revision or support for the added capability, the
dashboard cannot consume that TD. An application can expose just a pressure
function after full admission.

### Trust the integrating application

ClinkZ-WoT is an embeddable Rust library. The application owns identity,
tenancy, business authorization, delegation and redistribution. It can keep
the manager, [scope-wide lookup and listing][listing] and even the full Thing
view private. A bound method can convey a fixed grant. Original registration,
job, occurrence and reply identity still matter on a single-user board.

**Remove independently revocable `ConsumerClient` authority from the target.**
Remove `revoke()`, `revoke_sends()` and `revoke_disclosure()`, the independent
rights minted on [lookup][clients], clone-wide [access locks][gates], pins,
send-withdrawal timestamps, broadcasts, client subscriptions, wakeups and race
bookkeeping used solely for those rights. Do not retain them as an optional
feature or introduce a general-purpose authorization SPI. Fixed grants need no
mandatory principal, policy callback or credential lookup.

This gives up a single library call that fences all clones of one client while
other callers keep using the Thing. The application can keep handles private,
stop accepting that caller's work and cancel its own outstanding waits. That
alone cannot stop an independently queued send. Removing the Thing to log out
one operator would also disrupt the others.

Keep Thing removal and replacement, Servient shutdown, interaction
abandonment, local cancellation and close, explicitly requested mapped
controls, deadlines and cleanup under peer silence. Keep [TD
security][td-security], credential confinement, external Producer
authorization and actual deployment restrictions.

## Consequences for application and Engine handoffs

The [two operators][operators] use different credentials on one registration.
This demonstrates request isolation. It does not require every caller to have
a revocation channel.

| Flow | Who controls the effect and the next handoff |
| --- | --- |
| Service-owned sample | The gateway reads with its own device credential. Alice loses portal access during the wait. The Engine can still hand the checked sample to the trusted gateway. The portal withholds Alice's response and can serve Bob. If the Engine sends the external Producer reply, it enforces the application's decision at that handoff. |
| Delegated request | The application binds Alice's delegation to this outbound request. The actual credential owner confines use to Alice's permitted device and purpose. Bob's concurrent call cannot overwrite that choice. A restricted handoff to Alice, including from cache, must still be eligible when made. A send restriction alone need not prevent an otherwise permitted local handoff. |
| External Producer request | The Binding gives native peer evidence. Check the selected security branch in full and integrate the application's decision for this caller, original exposure, operation and members before behavior entry and for the actual recipient before delivery. Invalid evidence cannot fall back to anonymous access. A `nosec` Form confers no business permission. |

**Capability limit for Owner consideration.** Suppose Alice's delegation must
remain valid until send. A gateway checks it, queues a reversible request and
loses the delegation before the SDK transmits. Dropping an application waiter
cannot guarantee that the queue stops. The smallest sufficient arrangement is
to let the application order withdrawal and irreversible submission at its own
queue, or use a credential or transport facility that enforces the restriction
at actual dispatch, including any remaining reversible writes. If neither can
do this, refuse that delegated path. A deployment that needs prompt local stop
also needs a way to drive cancellation of that work. A disclosure veto can
wait for delivery. It cannot release a silent exchange.

Preserve effective Form security, including conjunctions and scopes, transport
trust, actual destination, next hop and credential audience. A redirect,
challenge, callback or reply-derived control target can introduce a new
audience. Apply the [actual restriction][destination] before use or decline
the effect. Leave secrets with the credential owner. Recheck only facts that
can change across a wait or callback, or pin them through the decision. The
Engine owns its [handoff][security] of pending or cached results, receipts and
descriptions. Subsequent sharing by an authorized application is that
application's decision. A later retrieval from the Engine is a new handoff. No
Engine check can retract an application copy.

## Recommendations

### Qualify shared facilities where they can block progress

**Remove the general Read × Action requirement.** Retire
[`MixedPair`][mixed-pair] and the need for `with_pair` or
`ConsumerWorkers::pair` in the target. The mixed Host experiment allows one
pair per worker set. [Installation][install] crosses every Read and Action,
looks up both workers and calls a predicate that sees only those workers.
Caching distinct pairs would save calls but would still inspect the wrong
relationships.

* A third independent Binding should require zero adapters to its unrelated
  neighbors. Distinct Rust types alone prove no isolation. The Binding must
  stand behind its actual handoff, loans, progress, controls and retirement.
* A [shared Read cell][shared-cell] can hold Cancel's frame across two Thing
  names. An independently releasable loan can cause pre-send backpressure if
  overlap was never promised. A Query holding the sole lane until Cancel
  arrives makes that schedule impossible. Refuse an [explicit overlap
  promise][explicit] on a facility that cannot honor it.
* Three operations can hold X, Y and Z while each needs the next cell to
  finish. Every pair can finish alone. A pool shared across registrations or
  Servients must limit starts, release before waiting, refuse without blocking
  or reserve a path for the promised control. The composer must establish a
  viable schedule for promised dependencies spanning pools. Neither splitting
  a TD nor enumerating worker pairs solves the cycle. No global dependency
  graph is required.

For [promised forwarding][gateway], qualify the held parent reply and the
actual child together. A pool of one can be unusable if the parent must hold
its only cell until the child finishes. Pin the assignment or requalify when a
replacement changes the child. Fence incompatible forwarding while independent
use remains possible. Refuse a blocked child before accepting or sending it.
Leave the parent able to answer or retire on its original reply. Release the
drive turn while suspended. Each accepted leg keeps its own authority,
outcome, deadline and cleanup even if the parent times out. The application
owns progress of other workflows it assembles.

**Admission test.** Reject the assignment if a required operation can never
run even alone. Examples include a fixed limit of zero for Read, Invoke or a
required control, and a nonzero pool whose sole cell the parent must retain.
Try an eligible alternative where selection permits. Refuse the whole Thing if
no complete assignment remains. Keep policy denial, temporary occupancy and
unknown quantitative fit separate. Ordinary admission need not reserve every
future call or prove a numerical idle fit.

### Let the caller keep a result without keeping a live call

With one Query slot, a polling loop can block itself evaluating
`last = job.query().await?` while it still holds the previous answer.
Optimizing only terminal cache hits leaves this failure intact.

**Define detachment by ownership.** Once authorized handoff transfers the
complete value, stable metadata, provenance and evidence, the caller can use
and drop that snapshot without consulting the original registration, job,
worker, loan or release path. It holds **no live slot and no drain token**.
Apply this to owned success and declared error bodies, cached results, a live
Query's `Pending` answer, acknowledgements and final failures, including a
timeout known to precede submission. An unread Engine result still needs its
own backing.

| What survives settlement | What should remain charged |
| --- | --- |
| A freely transferred body, status or failure | The application owns the bytes. Keep the original ID and disposition by value or as independent immutable data. No right to act on a successor follows from the ID. |
| A buffer loan, exclusive reply, retained record, pending callback or retryable cleanup | Its owner keeps that backing and original participation until last possible access or acknowledged transfer of the whole obligation. A loan can occupy a cell after the exchange lane is free. A dropped value cannot release someone else's callback. |
| A continuing job or promised late evidence | Preserve original correlation, the usable receipt, retention window and a bounded way to retrieve new evidence under the applicable restrictions. A timed-out Invoke may acquire its **only** receipt during retirement. Release the exchange charge when its work ends. Retain the job or retrieval right for its own lifetime. |

For a cache hit decide original registration validity, job state, deadline and
permitted handoff together. Return the snapshot directly with no exchange,
waiter or Query permit. For a live call, separate the first immutable
disposition from later observations. A late terminal can change job state
without rewriting an earlier reply. [Both control results and accepted
failures][results] currently retain the [exchange][exchange] and [original
job][job]. Do not detach a failure by losing `continuing()` or its promised
late evidence. Separate those capabilities from the snapshot. A final failure
with no such dependency needs neither.

**Proposed breaking change.** Supersede the [held-result drain
guarantee][drain] and the corresponding [mixed Host guarantee][mixed-drain]
for fully transferred outcomes. Removal and replacement immediately fence new
use and drain what can still use the displaced instance or its resources.
Shutdown also covers qualifying candidates and previously displaced work. A
detached log entry cannot delay any of these. This relinquishes the old bound
on outstanding wrappers. That bound never limited application copies or
retracted disclosure. Preserve existing charges through their promised release
or explicit transfer during any migration under [RES-OWNER-001][resources].

### Separate Producer retirement from authorized business cancellation

The current raw Producer [copies the invoker's ID][principal], [rejects
another ID][raw] before handler policy and [filters root status][all]
similarly. Bob has the [scope][caller] accepted by the [test policy][policy]
but his [routed Query fails][bob]. Equal local names from different issuers
and anonymous requests also cannot establish a right. Give the application the
**original job** context to decide Query, Cancel and visibility of each
`QueryAllActions` entry for the actual caller. Listing grants no control
right. Keep the restrictive default until this decision is available. Simply
removing equality would expose jobs through today's coarse policy.

[Explicit Cancel, abandonment and close][raw-stop] and [loss of exposure
authority][raw-revoke] can all reach one argument-free
[`request_cancel()`][raw-work]. A gateway mapping that signal directly to an
upstream Cancel could stop calibration just because the old exposure was
removed.

* **Retire locally.** Fence new entry, controls and delivery as applicable.
  Dispose of local continuations, replies and loans or transfer them to an
  acknowledging owner. Bound this path under saturation and silence even
  without a usable credential or codec. An application can keep calibration
  running upstream. Continued local business work needs its own owner.
* **Cancel the job.** Preserve a distinct, explicitly authorized request on
  the original invocation. The application decides delegation, whether it can
  enact Cancel and whether its own retirement policy calls for a separately
  authorized effect. Closing must neither invent that request nor erase one
  already accepted. Preserve possible effects and any refusal or failure
  independently of local cleanup.

Compare two otherwise identical gateway jobs. Remove one exposure and
explicitly cancel the other before removal. If the application lets jobs
continue on removal, expect zero upstream Cancels for the first and one
authorized attempt for the second on an eligible path. Observe wire effects
separately from local callbacks. Both must retire locally even with no peer
reply. A request, acceptance, confirmed remote termination and local release
each need their own evidence.

### Bound each resource at its owner

Use a limit when a named owner can exhaust a resource or has made a separate
capacity promise. Bound both count and bytes where either grows. A fixed cell
of known shape may establish both. Secure rollback before acquiring resources
and [secure irreplaceable rights before effects][handoff]. A numeric debit
cannot supply a missing buffer. For each configurable limit identify the unit,
sharing scope, finite default, zero behavior, refusal and release.

| Resource at risk | Owner and release rule |
| --- | --- |
| Installed names, definitions and simultaneous candidates | A dynamic scope bounds directory entries and name storage separately from private staging, which ends on commit or rollback. Removed entries still in use need backing outside the vacant name slot. A fixed table with no concurrent construction needs no dynamic counters for those populations. |
| Input, resolution, candidate search, reports and validation | TD, Preparation and codecs bound expansion, scratch and work where incurred. A forward-only bounded walk can suffice. Carry a cumulative allowance across costly retries, rewinds and alternatives. Inspection pays for its own extra report storage. |
| Accepted Reads, invocations and controls | Charge retained Engine records, jobs and receipts for their actual lifetimes. A caller-owned future alone requires no second Engine count. Separate Query and Cancel pools only when they supply distinct storage or progress. A scope counter cannot guarantee a native lane. |
| Ingress, queues, fan-out, frames, payloads and loans | The Binding, SDK or buffering recipient bounds accumulation and expansion before growth, and releases at last use. Each actual delivery and reply needs backing. Shared immutable bytes have one backing owner. A post-receive cap can only bound subsequent handoff. |
| Cleanup and original dispositions | Reserve the means to finish accepted work when starts are disabled. Bound synchronous calls, traversal and destruction. Retain failed cleanup until resolved or fully transferred. |
| A deployment promise across callers | Its supplier conserves the last unit across concurrent use. Partition for isolation if promised. One global count lets unrelated callers consume a tenant's share. A separate retained-value limit can charge wrappers or require caller storage. It need not hold a live call or registration. |

The [manual Consumer][manual] reserves body, scratch, cleanup and outstanding
work together. Preserve backing for promised complete handoff. Release
temporary scratch when its last use ends. Keep an additional instance count
only for a distinct ceiling. The [Host defaults][limits] describe one
deployment. Keep directory and staging bounds where dynamic. Derive each live
limit from the storage or commitment it protects. No workload here establishes
universal counts or byte budgets.

[Producer staging][composition] adds the [16,384 B description
limit][td-limit] × 512 to an allowance against [two ceilings][banks]. Its
[stage][stage] retains that 8 MiB component even for a small TD. The charge
can cause refusal without allocating 8 MiB. Replace the multiplier with
bounded expansion and simultaneous scratch at the supplying owners.
[Retries][retry] repay [comparison allowances][work] before readiness. Carry
forward established immutable coverage and pay for actual repeated work.
Preserve any separately promised aggregate ceiling, rollback and final
readiness.

A [reserved record][close] supplies storage. Appending it currently walks the
FIFO and costs [length plus one][queue-cost]. The [precheck][credit] protects
that bound. Removing it alone would hide linear work at close. Prefer
constant-time insertion funded in the cleanup turn where FIFO order matters.
Alternatively finish in the reserved cell and drain ready records later within
budget, preserving any promised order. Test the smallest promised cleanup turn
with a nearly full queue, no new starts and no extra queue credit. A small
fixed deployment can bound the entire walk directly.

### Trust linked code and check what can actually differ

A linked Binding already controls [wire interpretation, correlation and native
effects][native]. Assume it conforms to its SPI. Asking it to attest twice
cannot detect consistently wrong correlation. Test conformance with malformed
inputs, competing observations, stale tokens and delayed callbacks. Keep safe,
fallible Rust boundaries for independent inputs and untrusted peer data. Trust
in the implementation supplies no facts about a different worker, a newly
received value or an expired credential.

**Construction and installation.** Under the [module boundaries][boundaries],
TD resolves meaning. Preparation establishes complete coverage and chooses
among genuine alternatives. Core defines the operation and its outcomes.
Servient commits the actual assignment. A trusted static or fleet definition
can carry that decision for the exact variant and target. A typed pairing can
establish the worker match. Skip registry search, runtime compilation and
repeat validation where construction suffices. Independently supplied [erased
workers][erased] still need a safe match and [actual assignment
checks][assignment] for codecs, facilities, loans and progress. A [later
callback can invalidate an earlier worker][invalidation]. Hold mutable
dependencies valid together at the [publication commit][commit]. A
[Producer][publication] stages with dispatch closed, secures rollback and
publishes routes, behavior and description facts together. On failure unwind
the candidate while preserving any coexisting incumbent. Check independently
authored Forms, collisions and changed operands. Generating Forms from the
same committed facts needs no second search.

When one Form covers Invoke, Query and Cancel, [lowering][lower] independently
[resolves its index][form] three times. Borrow the common target and security
facts once per distinct Form in that context. Preserve role-specific data,
control compatibility and error locations. [Preparation][ordered] traverses
[ordered unique TD maps][td-map] whose entries [Core sorts and checks
again][author]. Let checked ordered construction bypass that pass. Keep early
bounds and checks for arbitrary author vectors.

**Read results.** Let the [Binding][read-spi] validate actual bytes,
direction, media and coding. Resolve a [new branch selection][classify] safely
once, including [status][status]. Preserve established classification through
allocation, decoding or presentation failure. Leave a body-dependent branch
unknown until it can be established. A declared failure can carry a valid
body. The [branch table][media] owns `Box<str>` while the result exposes
`&'static str`. Use fixed typed metadata or share just immutable metadata
prepared in advance. Avoid a fallible copy after receipt and a reference that
keeps the assignment alive. Keep the comparison when a separately chosen codec
or negotiation can change the representation.

A loan must expose the exact stable bytes checked through its promised
lifetime. `AsRef<[u8]>` alone permits different slices across calls. Bind the
validated view to its backing or transfer owned bytes. On the [borrowed result
path][borrowed], three [currentness checks][current] reach [definition
checks][definition] six times. Establish invariant shape and support once.
Retain current availability, relevant checks after callbacks and validation of
[views that can change][view].

**Service changes.** Notification [attachment][bind] checks NoSec support. The
[access revision][access] covers this answer. Remove the [repeat
probe][support] while that same dependency is current. It says nothing about
the codec. [Preparation][data-sample] samples the data service revision, but
the [persisted definition][notification] retains resource policy and checks
schema support again. The [association revision][association] belongs to
access. Keep the schema probes until construction fixes support or
qualification carries the [actual data service revision][data-revision] for
the selected media and roles through use. Check availability separately. On
relevant change requalify before new use or fence affected work. An observed
loss of required continuity ends that conversation even if support returns.
Still dispose of accepted replies and check fresh payloads and applicable live
permission.

The older Producer can [verify ingress twice][ingress] around policy and
[twice at delivery][delivery]. Reuse a verified fact within one decision only
if the same evidence and [verifier revision][verify] cover every relevant
change. Time-dependent validity, changed claims and policy callbacks can
require a fresh check. Preserve separate behavior entry and delivery
decisions.

### Coordinate only competing transitions

**Management.** On [the Read path][old-lookup] and [the mixed path][lookup],
held views lock the directory and resolve the key again. Keep names for scoped
management, recovery and conditional replacement. A Host view can hold a weak
reference to its original entry. Check the [live gate][pin] before exposing
members or accepting a Read or [Invoke][invoke]. Upgrade alone can reach a
displaced entry. Weak references keep allocation storage until last drop. An
idle view should not hold a worker or delay drain. A static borrow can
establish identity without a directory lock or generation counter where reuse
cannot race. Delayed wire replies still need native attribution, isolation or
quiescence before reuse.

**Ready and pending work.** Return an immediate checked result directly. Omit
[watches and timers][watches], boxing and the [observation record][call] when
a direct return suffices. For pending work register the relevant wakes and
recheck the conditions before parking. Test removal in that gap. Wake or drive
on readiness, applicable deadlines, local cancellation, close, removal,
replacement and shutdown even under peer silence. A job close sends no
implicit remote Cancel. Preserve unaffected siblings on shared facilities. A
Host executor must poll or drop the future. A manual owner must continue its
bounded turns. Dispose synchronously on a borrowed path or secure acknowledged
custody for anything that can outlive it. A rejected transfer leaves the
original owner responsible. Scope the [thread-wide reentry guard][turn] to the
driver or state actually borrowed. Bound nested work and keep callbacks
outside exclusive registry access.

**Providers and receipts.** Select per Action. The [single provider][provider]
restriction excludes independent calibration and diagnostics implementations.
An immediate final Action needs no continuing job. For a continuing Action the
issued receipt can own the controls. If another provider handles Query, two
providers may use ID 7 for different jobs. Qualify the [explicit
transfer][transfer] of original correlation, issuer, peer, authority,
evidence, remaining controls and release responsibility before admission or
refuse that combination. Validate reply-supplied operands when known. A
serviceable serial schedule can suffice. [Integer roles, mandatory overlap,
one send, ACK and conflicting-terminal rules][controls] belong to the #350
convention.

Invoke can [publish and return a receipt][receipt]. Servient [republishes
it][accept] and [checks pointer equality and callback variants][observe]. Give
the receipt one publication path, inline or late. Type the control replies
where possible. Check the returned integer's domain unless a checked type
already guarantees it. Keep [callback custody][role] through last access. The
[sole waiter][finish] and [abandonment guard][abandon] store a cause with no
subsequent reader in this implementation. Let return or drop settle once when
sufficient. Retain the cause wherever a report or cleanup still consumes it.

**Submission races.** One owner must order competing [job evidence and control
eligibility][semantic] at the last reversible effect. A terminal that forbids
Cancel and wins first suppresses the queued send. If submission wins, keep its
possible effect even if the waiter disappears. Queue entry counts only when it
transfers the irrevocable right. Otherwise check at dispatch. Would-block
leaves the send right unspent. Recheck on retry. The [locked
primitive][submit] works for this bounded, non-reentrant send. A receipt owner
or single driver can order the same decisions for an SDK that completes
inline. Establish callback custody before entry, avoid holding a lock needed
by the callback and test both orders plus completion before return. Omit a
duplicate Engine flag where the owner already preserves submission evidence.
Never replay an Invoke on uncertainty.

**Deadlines.** Dropping a wait ends local interest. A deadline on submission
requires a clock check by the actual submitter even if the timer is late. A
deadline on settlement determines the local result. Preserve the original
monotonic limit across waits and retries, [expiry at equality][time], an
earlier committed success or [first stop][safety], and subsequent evidence
separately. A timeout cannot establish absence of effect.

**Keep first-stop ordering.** Ranking reasons at repoll loses information.
Under [the tested contract][precedence], take an unsent call with deadline 10,
close at 11 and repoll at 12. Send withdrawal at 9 wins, while withdrawal at
11 loses to expiry. The flags at 12 are identical. Keep [enough ordering
evidence][stops] where promised. Removing client withdrawal eliminates that
contender in the target. [Close before versus after expiry][stopcase] still
changes the result. A one-time decision or the relevant instant suffices
without a permanent log.

### Distinguish Event coverage, publication and replies

Current [composition captures mappings by Form][routes] and [publication takes
a supplied Binding][publish]. Apply [ADR-0028's emission decision][events].
The Binding identifies which Forms one submission satisfies for the actual
source, representation, destination, security and reply obligations. Two
aliases of one facility plus a Form on another require two submissions. Two
routes on one client can also require two. Submit once per distinct applicable
committed outward facility. Preserve mixed outcomes through reporting failure
without redispatch. Let a ready independent facility progress while another
stalls. For exclusive input qualify a serviceable serial schedule, supply a
copy or refuse before commitment.

A one-way Event needs its own publication outcome and release. For a replying
Event, emit equal values twice, drop both publication handles and return
replies in reverse order. Each opportunity needs surviving correlation to its
original emission, recipient, member, behavior and disposal owner. Retain the
[driver and backing][event-reply] for late replies and retirement under
silence. Do not infer peer delivery from publication or require a
per-subscriber Engine record, automatic expiry or universal scheduler.

On the Consumer side, make the [existing prefetch queue][fifo] optional.
Transfer on demand. Report [attributable local gaps][gap] before the next
affected handoff. A [native count][native-loss] alone cannot locate a wire
gap. Expose uncertainty where evidence ends. Preserve equal occurrences and
exclusive replies. Isolate malformed items and individual reply failures while
continuing authority, framing and correlation survive. Fence affected
conversations on real loss of those dependencies.

## Remaining open questions

* Which receipt or job should expose late evidence after an unsuccessful
  Invoke, and for how long? Compare retaining just the original receipt with a
  separately bounded retrieval record. Test abandonment, late acceptance,
  replacement and last release without replay.
* Does a concrete deployment require an aggregate retained-value limit or
  guaranteed overlap beyond a serviceable schedule? Identify the exact
  workload and supplier before adding a counter or reserving a lane.
* Can the first forwarding deployment enforce a changing delegated audience
  through its actual queue and still retire each leg under silence? Compare a
  service-owned request with a delegated one and replace the child while the
  parent holds its reply. Refuse any unsupported restriction.

The [management rules][management], [Host contract][drain] and
[mixed experiment][mixed-contract] cited here belong to the examined
revisions. Their tests describe the earlier client and held-result behavior.
Migration of the decision confers no implementation acceptance.

## Evidence and limits of inference

[The reviewed tree][reviewed] at `3b62b6a7` has the same code as
[8d6c1590][base] after [#347][reads], [#348][api] and [#349][rev349]. Its
[ordinary Host path][host] prepares and installs Reads. Mixed Host Actions
below use [#350][rev350] at [6f55609d][mixed]. [#351][rev351] at
[4ae4e36a][history] revisits workspace history. Producer, Notification and
caller-driven paths are separate. The integrated gateway, three-pool cycle,
cross-provider collision and reverse-order Event replies are design tests. The
observations below do not establish those capabilities.

### Focused release tests

| Snapshot | Passing tests rerun for this assessment |
| --- | --- |
| `3b62b6a7` | Downstream `host_thing` 35 and `notification` 14. Finite Servient `action_lifecycle` 16, `consumer_action_callbacks` 28, `native_ingress` 27 and `notification` 48. |
| `6f55609d` | Downstream `host_thing` 64. Finite Servient `consumer_action_callbacks` 28, `native_ingress` 27 and `notification` 48. Constrained Consumer fixture 48 with `host-meaning,prepare`. |

Use `cargo test --locked --offline --release` with the [downstream
manifest][fixture], package `clinkz-wot-servient-finite` or
`clinkz-wot-constrained-consumer-fixture`, the named tests or features and
`-- --test-threads=1`. The independent review reports its own runs separately.

### Additional experiments on unchanged libraries

These are disposable downstream variations, excluded from the suite counts.
The setup and observations below describe current behavior. None measures an
implemented replacement.

* **Parked Read.** On each snapshot, use one Read slot, two clients on one
  Thing, an HTTP and a UDP worker. Count polls after the HTTP request parks
  without a deadline. Withhold its reply and revoke that client with the
  executor running. In 100 ms the [Read-only path][old-wait] recorded zero
  additional polls. The other client's UDP Read saw backpressure until task
  abort, then returned 24. The [mixed path][wait] recorded one poll, settled
  with `Security` and allowed 24 without abort. Independently, abort without
  revocation and removal by name both released the silent socket on both
  builds. This isolates the need to drive a promised stop. The poll counts are
  observations from a single run.
* **Held values.** With one slot, hold [HTTP 200][http-body], a [declared 422
  error body][declared] or a [UDP loan][loan] carrying `9`. On both builds
  removal stayed undrained and a sibling Read was refused until wrapper drop.
  A caller copy survived and the sibling then returned 7. In a separate
  source-free install on `3b62b6a7`, drop the worker set, remove the entry and
  drop the view. Neither weak worker reference could be upgraded in any case.
  Media and body were still readable. The [slot and
  participation][resultValue] outlived both workers. The loan separately
  retained its [receive cell][cell].
* **Live Query.** On `6f55609d` use the [UDP job fixture][udp-job] with
  `controls_per_kind = 1`. Retain a `WAIT` reply, a 100 ms pre-send timeout
  paused at `BeforeSend` with `submitted == false`, or a `BROKEN` reply
  yielding a Binding error. In each case the lane was idle and the local
  address could be rebound. The next Query on that job failed with
  `Query limit reached` without a packet. Dropping the outcome or setting the
  limit to two with the first outcome still held allowed `Completed(23)`. In
  the latter runs that first outcome delayed removal after job drop.
  Conversely, hold [retirement][retirement] after `WAIT` and drop the answer
  and job. The socket stayed bound and drain waited until callback release
  under silence.
* **Shared cell.** On `6f55609d`, alias the UDP Read frame and Cancel frame.
  The mixed installation refused. Supply two separately authored TDs with
  distinct IDs on the same Servient and workers. Both installed. A loan of
  `44` caused Cancel backpressure before submission. Dropping the loan allowed
  an acknowledged retry. This demonstrates releasable contention and the
  effect of grouping. It does not demonstrate deadlock.
* **Producer.** On `3b62b6a7`, vary the [continuing job fixture][close-case]
  across Cancel, local close alone, abandonment and exposure withdrawal. Drive
  pending work, then finish local close. Only Cancel recorded `CancelAction`
  authorization. Each trace recorded one `request_cancel`, one close and one
  drop. [Withdrawal during Query authorization][query-case] also refused Query
  and still signalled continuing work. These are local observations. No
  upstream effect was exercised.
* **Codec change.** Adapt the [response validation fixture][codec-case] on
  `3b62b6a7` to integer Event data and string responses. During validation
  advance the data revision from 1 to 2 and lose only string support. Keep
  resource policy and NoSec unchanged. Valid and malformed attempts returned
  the input, sent nothing and entered closing. Restoration at revision 3 did
  not reopen the conversation. The original reply released once. This
  exercises the existing support probes.
* **Cleanup.** The [short-budget case][closure] eventually completes. In a
  [capacity fixture][queue-case] variation on `3b62b6a7`, leave 31 unread
  settlements in 32 cells, admit the last reply, begin close and mark it
  ready. With one cleanup unit and zero native polls, queue allowances of 0, 1
  and 31 each deferred the close poll. With 32 units it ran once, leaving zero
  active and 32 retained. All 32 drained in sequence.
* **Loss.** On `6f55609d` use two slots and `DropNewest`. Inject a native loss
  indication before A or between A and B. Read after all three inputs. Both
  histories exposed A at sequence 0, B at 1 and [cumulative loss][loss] 1. A
  driver observing each turn could see when the count changed. The final count
  alone could not distinguish the histories.

### Mixed Host counts and timings

On `6f55609d` the original synthetic counts reproduced in release mode on
Linux x86-64 with Rust 1.95.0. Use authored definitions, one worker of each
kind and an installation callback counter. For execution use one Read and one
continuing Action per Thing. Return an empty owned octet stream on the primary
branch, Invoke with 2 and complete the first Query inline with 7. Count
requested layouts separately from timing, excluding allocator metadata.

| Probe | Observed |
| --- | --- |
| Same worker pair at 1×1, 8×8 and 64×64 entries | 1, 64 and 4,096 callbacks. Two Read program types using one worker type plus one Action failed whichever pair was selected. |
| [Read / Invoke / per-kind control limits][zero] | 0/1/1 and 1/0/1 installed and refused the disabled call. 1/1/0 refused installation. |
| One slot per kind | A held empty Read blocked another Thing's Read. A held [cached Query][query] blocked another cache hit and another Thing's live Query. Alone it kept the unused Read worker alive after removal until drop. |
| Same NoSec Form for all three Action operations, integer ranges 0–10 | One resolution requested [two buffers][buffers] totaling 14,080 B. Three simultaneous resolutions requested 42,240 B. |
| Lookup and [send withdrawal][revoke] | `ConsumerScope::get` requested 448 B in two allocations. `ConsumerClient::get` requested none. Three withdrawals with repoll between them each woke eight parked Reads that had already sent. |
| Ready Read and cached Query | Boxed `ready` requested 280 B directly and end to end. A zero-sized future requested zero. The outer Read future occupied 1,712 B inline. A cache hit requested 352 B. The settlement cell layout was 288 B. |

These are the original measurements on an i5-10400F. Only the counts above
were rerun.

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
references together. The contribution of each remains unknown. State
inspection has fewer obligations than a Query. Neither comparison predicts a
removal's speedup, network throughput or embedded fit.

[review]: https://github.com/yushun1990/clinkz-wot/pull/352#pullrequestreview-6365956108
[adr]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/ADRs/0028-capability-oriented-engine-composition.org#L5-L42
[map]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/authority.toml#L1-L57
[admission-decision]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/ADRs/0026-complete-interface-admission.org#L120-L125
[coverage]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/planning.md#L5-L43
[producer-cover]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/planning.md#L186-L211
[alarm]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/tools/architecture-fixtures/open-consumer/tests/host_thing.rs#L545-L578
[listing]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L633-L663
[clients]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L255-L281
[gates]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L530-L581
[td-security]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/td.md#L25-L34
[operators]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/host_thing.rs#L2433-L2518
[destination]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/binding-spi.md#L136-L153
[security]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/interaction-core.md#L78-L92
[mixed-pair]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L211-L267
[install]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L424-L456
[shared-cell]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/support/host_action.rs#L1010-L1087
[explicit]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/work-packages/WP-400-servient.md#L52-L82
[gateway]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/runtime-safety.md#L90-L132
[results]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L285-L366
[exchange]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L85-L103
[job]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L36-L64
[drain]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/work-packages/WP-400-servient.md#L9-L35
[mixed-drain]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/work-packages/WP-400-servient.md#L94-L114
[resources]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/foundation.md#L9-L49
[principal]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/action.rs#L946-L963
[raw]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/action.rs#L1029-L1071
[all]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/action.rs#L1166-L1192
[caller]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/tests/action_lifecycle.rs#L41-L49
[policy]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/tests/action_lifecycle.rs#L105-L125
[bob]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/tests/action_lifecycle.rs#L553-L615
[raw-stop]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/action.rs#L1200-L1259
[raw-revoke]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/action.rs#L1381-L1421
[raw-work]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/core/src/action.rs#L109-L149
[handoff]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/foundation.md#L51-L69
[manual]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/consumer.rs#L932-L1029
[limits]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L27-L130
[composition]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/src/producer_composition.rs#L564-L612
[td-limit]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/planning/src/finite_producer.rs#L15
[banks]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/src/producer.rs#L45-L64
[stage]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/src/producer_composition.rs#L697-L708
[retry]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/src/producer_composition.rs#L771-L808
[work]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/src/producer_composition.rs#L247-L282
[close]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/producer_capacity.rs#L191-L210
[queue-cost]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/producer_capacity.rs#L18-L24
[credit]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/host.rs#L1441-L1456
[native]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/binding-spi.md#L53-L69
[boundaries]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/architecture/20-module-boundaries.md#L3-L13
[erased]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L317-L341
[assignment]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/planning.md#L68-L89
[invalidation]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/support/host_action.rs#L724-L762
[commit]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L490-L516
[publication]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/runtime-safety.md#L66-L88
[lower]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/planning/src/host_consumer/continuing.rs#L108-L180
[form]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/td/src/individual.rs#L215-L235
[ordered]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/planning/src/host_consumer.rs#L347-L451
[td-map]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/td/src/thing.rs#L89-L96
[author]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L399-L439
[read-spi]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L185-L209
[classify]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L824-L883
[status]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L504-L521
[media]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L33-L120
[borrowed]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/borrowed_consumer.rs#L312-L353
[current]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/borrowed_consumer.rs#L428-L446
[definition]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/borrowed_consumer.rs#L62-L86
[view]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/core/src/execution/read.rs#L89-L94
[bind]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/consumer_notification.rs#L267-L297
[access]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/core/src/consumer.rs#L147-L166
[support]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/consumer_notification.rs#L65-L95
[data-sample]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/planning/src/open_consumer/notification/provider.rs#L139-L178
[notification]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/core/src/consumer.rs#L617-L644
[association]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/consumer_notification.rs#L11-L19
[data-revision]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/core/src/consumer.rs#L28-L35
[ingress]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/host.rs#L775-L841
[delivery]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/host.rs#L1531-L1596
[verify]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/core/src/finite.rs#L213-L234
[old-lookup]: https://github.com/yushun1990/clinkz-wot/blob/8d6c15903f542ba32afc599e542defd1ce9b45fa/servient/finite/src/host_consumer.rs#L623-L650
[lookup]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L763-L795
[pin]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L460-L501
[invoke]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L412-L455
[watches]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L679-L720
[call]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L658-L736
[turn]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/host.rs#L53-L86
[provider]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/planning/src/host_consumer/continuing.rs#L72-L135
[transfer]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/binding-spi.md#L87-L100
[controls]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer/action.rs#L7-L24
[receipt]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/support/host_action.rs#L1157-L1164
[accept]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L458-L481
[observe]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L200-L268
[role]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer/action.rs#L86-L101
[finish]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L133-L159
[abandon]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L271-L283
[semantic]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/interaction-core.md#L114-L182
[submit]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer/action.rs#L148-L211
[time]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/amendments/WP-100-time-domain-v1.md#L46-L56
[safety]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/runtime-safety.md#L134-L159
[precedence]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/work-packages/WP-400-servient.md#L86-L99
[stops]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L539-L655
[stopcase]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/support/host_action.rs#L1447-L1588
[routes]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/src/producer_composition.rs#L109-L165
[publish]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/notification_publication.rs#L241-L329
[events]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/ADRs/0028-capability-oriented-engine-composition.org#L69-L97
[event-reply]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/binding-spi.md#L225-L276
[fifo]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/notification.rs#L595-L678
[gap]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/interaction-core.md#L266-L276
[native-loss]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/core/src/notification.rs#L394-L399
[management]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/docs/spec/runtime-safety.md#L5-L64
[mixed-contract]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/docs/work-packages/WP-400-servient.md#L9-L66
[reviewed]: https://github.com/yushun1990/clinkz-wot/tree/3b62b6a7ebbb987df883aac9848d3d724ac6f230
[base]: https://github.com/yushun1990/clinkz-wot/tree/8d6c15903f542ba32afc599e542defd1ce9b45fa
[reads]: https://github.com/yushun1990/clinkz-wot/pull/347
[api]: https://github.com/yushun1990/clinkz-wot/pull/348
[rev349]: https://github.com/yushun1990/clinkz-wot/pull/349
[host]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/clinkz-wot/src/host.rs#L60-L90
[rev350]: https://github.com/yushun1990/clinkz-wot/pull/350
[mixed]: https://github.com/yushun1990/clinkz-wot/tree/6f55609d6acd366cf4eed44c2e0ea68ba103d497
[rev351]: https://github.com/yushun1990/clinkz-wot/pull/351
[history]: https://github.com/yushun1990/clinkz-wot/tree/4ae4e36ac954feaba7bdcb1f24a40054d45e2f64
[fixture]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/tools/architecture-fixtures/open-consumer/Cargo.toml#L1-L26
[old-wait]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/host_consumer.rs#L680-L713
[wait]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/host_thing.rs#L1133-L1174
[http-body]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/protocol-bindings/protocols/http/src/host_read.rs#L143-L174
[declared]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/tools/architecture-fixtures/open-consumer/tests/host_thing.rs#L2434-L2467
[loan]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/tools/architecture-fixtures/open-consumer/src/async_read.rs#L421-L432
[resultValue]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/host_consumer.rs#L759-L795
[cell]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/tools/architecture-fixtures/open-consumer/src/async_read.rs#L150-L166
[udp-job]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/support/host_action.rs#L118-L157
[retirement]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/src/async_action.rs#L272-L330
[close-case]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/tests/action_lifecycle.rs#L1207-L1264
[query-case]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/tests/action_lifecycle.rs#L445-L538
[codec-case]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/tools/architecture-fixtures/open-consumer/tests/notification.rs#L1971-L2048
[closure]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/tests/native_ingress/capacity.rs#L374-L398
[queue-case]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/tests/native_ingress/capacity.rs#L197-L262
[loss]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/servient/finite/src/notification.rs#L1530-L1564
[zero]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L440-L451
[query]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer/continuing.rs#L531-L614
[buffers]: https://github.com/yushun1990/clinkz-wot/blob/3b62b6a7ebbb987df883aac9848d3d724ac6f230/td/src/semantic.rs#L374-L393
[revoke]: https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L596-L615
