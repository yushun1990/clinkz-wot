# Servient authority, settlement and retirement

## Scoped Thing addressing

`SAFE-AUTH-001`: The Servient owns the current registration of a consumed or
exposed Thing, its admission policy and its accepted obligations. A public
Thing address consists of an owning scope and a key. The scope may be implicit
in the receiver, such as the consumed or exposed side of one Servient. Ordinary
registration rejects an occupied key in that scope. Identified physical and
virtual Things can be found, used and managed by their public ID within scope.
Dropping every application view of a managed Thing leaves authorized lookup,
listing, use, removal and replacement possible.

An anonymous TD can use a provisioning alias or an allocated scope-local key
recoverable by an authorized caller. Distinguish local aliases from descriptive
IDs and preserve the TD as supplied. Stable recovery after restart requires
a persisted assignment or reprovisioning. Identical anonymous TD bytes cannot
identify two physical units. A Directory's identifier for an anonymous record
has its own scope.

By-name management addresses the current entry. A command intended for a
particular admission can be conditioned on its original identity. A proxy
can consume and expose the same TD ID without routing an outbound call into
itself. Separate Thing admissions are needed only when the interface or
commitment to keep, replace or withdraw it must be independent.

The integrating application decides access to management, lookup, listing
and use. A lookup or copied view identifies an admission. It creates no
independently revocable Consumer authority. The Engine supplies no client
revocation mechanism or general authorization SPI. Private access to a
method can convey a fixed grant without a principal, policy callback
or credential lookup. When credentials depend on the caller, bind the
original request to its permitted credential and actual destination.
Concurrent callers must never overwrite one another's selection. Preserve
applicable restrictions and the intended recipient across waits.
[Effect and disclosure](interaction-core.md#data-and-security)

For registration or replacement on either side, qualify the candidate privately.
At one local commit, verify the expected entry (vacant or the specified
incumbent) and hold the complete assignment, operands, authority and required
readiness valid together, including after callbacks. A successful replacement
switches the public entry and fences the displaced admission for new use.
Operations on a held Thing view address that admission. Replacement or a
fresh authorized lookup can supply a view of its successor. Establish
currentness before exposing members or accepting work. Holding an idle
view cannot delay retirement of the displaced worker or registration.
A static borrow can establish identity when reuse cannot race.

Rejection, shortage, cancellation or a stale candidate unwinds only the
candidate and returns its protected inputs as loans end. Fresh authorized use
still reaches a coexisting incumbent while it is current. An independent
withdrawal or winning replacement remains effective. An exclusive route can
require authorized withdrawal before staging and therefore a service gap.
Uninterrupted replacement is an additional deployment guarantee. Its supplier
must qualify continuous service across the stated failure cases, including
endpoint exclusivity, overlap capacity, handoff and rollback. Ordinary
replacement preserves the coexisting incumbent until commit and accepted
work through retirement, including when no continuity guarantee is offered.
If a successor reuses an endpoint, the Binding and facility must qualify
[attribution of delayed native replies](binding-spi.md#native-execution).

Establish actual facility compatibility and bind instance operands wherever
their dependencies become known. Retain a distinct lease or lifetime for an
independently acquired route, expiring credential, replaceable service or
draining obligation when needed. Explicit removal, replacement or shutdown
fences new effects and disclosure under the original authority. Work already
accepted keeps its original registration, facilities, correlation and reply.
Changed relevant dependencies require qualification for new use. Adding an
unrelated provider grants no authority to migrate work.

## Producer publication

`SAFE-PUBLISH-001`: For a local exposure validate the intended interface and
behavior, and stage native resources with application ingress closed. Secure
rollback before each acquisition. The Binding reports the actual route facts
and checks native ownership and collisions. Deployment supplies the outward
address and public security policy, including an external reverse-proxy route
where applicable. Bind behavior, per-instance context, data and security
capabilities and establish every final advertised alternative. Generated Forms
may draw on the same facts as dispatch. An independently authored Form or a
late change to a public operand requires the corresponding coverage check.

Apply the [scoped commit rule](#scoped-thing-addressing) to the original native
memberships, ready dispatch gates and complete public facts. Finish fallible
staging before opening dispatch. Report any residual native effect on rollback.
A missing role or unqualified structural dependency at commit is a publication defect.
Fence affected acceptance on loss of a required capability. An isolated failed
reply can retire while its route and siblings continue.

This commit establishes local capabilities and the facts for describing that
exposure. A TD can remain an accurate description of an interface during an
outage. Local readiness, TD hosting and external Directory registration each
have independent outcomes. [Construction from publication facts](td.md#constructing-a-td-on-demand)

## Original effects and composed work

Before any irreversible effect or application entry, establish current
permission, applicable time limit and custody of the original obligation,
including its reply, continuing rights, settlement and retirement. Acquire
result backing at the commitment specified by Foundation. Bind lifecycle
withdrawal and applicable restrictions to the [last reversible handoff](binding-spi.md#native-execution),
including queued submissions. Use fixed facts directly. Pin or recheck facts
that can change before use.
If called code reenters, retain any native work it returns even when the
registration was withdrawn during the call. An effect beyond the authorized
scope needs its own decision. A denied second leg leaves the first leg with
its original custody and effect evidence. [Handoff](foundation.md)

A Producer behavior can suspend awaiting another Thing. Each leg has its own
instance, authority, deadline, reply or result, capacity and cleanup. Outbound
credentials require independent authority or explicit delegation. A parent's
timeout or loss of its caller cannot establish cancellation of an accepted
child. An application can abandon delivery while owners still settle and
retire both legs. [Intermediary example](../architecture/10-primary-data-flows.md#a-locally-exposed-intermediary)

An owner may refuse a child **before acceptance**, without a native effect.
The parent must still have a local path to settle the original reply with the
permitted result or failure and retire it. A queue waiting on a slot held
by that very same reply cannot supply progress. Wait only where an
independently progressing owner can release the dependency. A facility shared
by two Servients enforces the rule against its real aggregate capacity.
It must also avoid accepting a set of invocations that strands a promised
Query or Cancel behind the slots those same invocations hold. It can release
the initiating exchange while keeping correlation, reserve a control lane, or
limit starts.

For an explicitly offered forwarding capability, the composer qualifies the
parent's retained reply and mandatory child's facilities together. It can pin
the checked assignment and fence new forwards when it ceases to be current
or compatible. If the composer resolves the child by name, it must establish
the joint condition on the actual assignment before accepting or queueing a
new child. A replacement may need the same exclusive lane the parent holds.
Fence new forwarding on that pairing until compatible facilities are
established. An accepted parent can still settle on its
original reply, and an already accepted child keeps its original owner.
The child can remain usable independently, as can unrelated routes.
Independent contention can refuse a child even on its first call.
The application owns the dependencies and progress of workflows it assembles
itself. Their individual calls use ordinary admission and effect authority.

## Cancellation and late results

`SAFE-CANCEL-001`: Preserve the first terminal local cause. Identify which
commitment a deadline governs. Check a submission cutoff at the actual
submitter even if a timer is late. A winning settlement timeout yields
`TimedOut`. Keep the original monotonic limit across waits and retries,
expiry at equality and any earlier committed success or stop. A close before
expiry and one after expiry can owe different outcomes on the same delayed
poll. Preserve enough ordering evidence to decide the race. Retain subsequent
native evidence separately. Timeout alone establishes no absence of effect.
[Time domain](../amendments/WP-100-time-domain-v1.md#deadline)

Fence further effects and disclosure as required. Abandonment, local
cancellation, close, removal, replacement and shutdown never imply a
business Cancel. A separately authorized mapped request has its own
acceptance, dispatch evidence and disposition even if a subsequent stop
prevents dispatch. Local retirement must progress under saturation and
silence without credentials, a working codec or successful upstream
cancellation. [Producer controls](interaction-core.md#actions)

`SAFE-CLEANUP-001`: Back provisional rollback and accepted settlement at
their actual owners. After local settlement keep original native work, rights,
retryable cleanup failures and loans until quiescence or an acknowledged
transfer of the **complete** obligation to an available owner. On rejected
transfer, the original owner continues. A report of remote residue does not
release local backing. A caller who abandons a result may receive nothing.
Each promised disposition can settle only once.

`SAFE-DROP-001`: Explicit close, remove and shutdown initiate fencing and
report drain or remaining obligations under the documented driver contract.
A registration drain covers what can still use that admission or its
resources. Scope shutdown fences the namespace and also accounts for private
candidates and previously displaced work. Keep the original participation
for real dependencies through last use or acknowledged transfer. Neither
drain waits for [detached outcomes](foundation.md#detached-outcomes).
An authorized handoff already committed can finish on its original owner.

Dropping a view, waiter or final root must leave local settlement and disposal
owned. A destructor can withdraw local interest, perform bounded disposal
or hand the obligation to an acknowledging owner. It cannot wait for arbitrary
user code or a peer, or infer completed retirement from loss of a handle.

## Concurrency and execution environments

`SAFE-CONCUR-001`: Order admission, withdrawal, behavior entry, disclosure,
settlement and ownership transfer at explicit points for their original
owners. Coordinate only transitions that can compete over actual shared
state, custody or promised progress. A borrow, a single driver or an
immediate return can already establish the required ordering. Pin or
revalidate mutable dependencies across callbacks and waits. Run application
code, external policy and SDK callbacks outside exclusive registry access.
A suspended behavior releases the driver turn and any lock needed to make
progress on either leg.

Bound each supported turn and its synchronous reentry. Scope exclusion to
the state or driver that needs it. Establish custody before a possible inline
completion and keep locks needed by callbacks available. Retain ownership
across yield. A synchronous completion needs no parked waiter or timer.

Qualify the Binding and driver together for the promised progress. Under
Host async execution, ensure a parked wait becomes runnable on readiness,
applicable deadlines, cancellation, job close, removal, replacement and
shutdown even under peer silence. Cover changes while arranging to park,
for example by registering and rechecking. A disclosure veto alone cannot
drive retirement. The executor must poll or drop the future. A manual
owner must continue its bounded turns. A promised late response or deferred
cleanup still needs a driver after abandonment or application inactivity.
Preserve progress for independent siblings. Refuse assignments unable to
provide the required progress.

`SAFE-OVERFLOW-001`: Bound items and backing at the actual buffering owner.
Report its qualified refusal, backpressure, overflow, gap or loss policy.
An ingress bound must hold at or before the SDK accumulates the bytes, and
at expansion if it covers decoded data. Checking a completed native body can
bound its subsequent handoff only. Qualify a native limit or bounded frame
consumption for the promised scope.
Affected status and retirement must be serviceable even while that buffer is
full. A shared failure affects its actual dependents. Local receive demand
alone cannot guarantee native backpressure or losslessness.

`SAFE-PROFILE-001`: Host and constrained deployments offering an interaction
must provide equivalent semantic coverage, authority, data direction, original
ownership, refusal, cancellation, settlement and physical release. They may
use different native definitions, runtimes, storage, scheduling and driving
contracts. Judge equivalence on the common supported capability by observed
effects, authority, settlement, progress under the stated driver, and last
release. A common transition kernel, shared trace file and identical poll or
wake sequences are unnecessary. A Host may use asynchronous SDK work and
dynamic lookup. A board may use static entries, caller-owned slots, a borrowed driver and explicit
bounded steps, without heap-based tasks, pointer atomics or a shared executor.
Every managed Thing remains recoverable by name. A static table or management
service can provide that resolution. Direct typed calls need no string lookup. Each deployment
qualifies the facilities and progress assumptions on which its guarantees rely.
