# Host execution across independent Consumer and Producer capabilities

Scoped Host integration evidence, not independent acceptance, architecture or
milestone closure, production qualification or a performance claim. The
[investigation](../../workspace/0129-host-producer-execution.md) records the
counterexample and alternatives; [Runtime Safety](https://github.com/yushun1990/clinkz-wot/blob/e38521a7fd1c7b4ef3707abcbe0315c12d584ad1/docs/spec/runtime-safety.md#host-producer-execution-turns)
owns the detailed contract.

## Architectural assessment

| Concern | Finding and disposition |
| --- | --- |
| Independently published Things | Existing complete final-TD qualification, independent authority, publication/replacement and exact native membership suffice; no new Thing executor or publication hierarchy is required. |
| Consumer/Producer coexistence | Existing capacities and native owners can run in one supplied loop. The missing end-to-end connection was integration evidence; sharing one global work owner or protocol router is unnecessary. |
| Producer execution after storage erasure | A genuine API gap: retaining publication metadata and `Any` forced applications to recover the typed inventory and repeat Servient orchestration. Retain the typed Servient operation with its native member instead. |
| Revoked continuing Action cleanup | A genuine aggregate execution gap: normal progress requests cancellation but cannot finish a job requiring local close without application handle enumeration. The opt-in turn now funds and closes only this participant's revoked original work. |
| Closed native Action polls | HTTP returned Unsupported during legitimate drain. Closed polling now supplies maintenance/no candidate while logical work and unread results retain their separate owners. |
| Result observation and decisions | Query/cancel cadence, emission, response, retention, acknowledgement and reaping are application policy. A turn cannot safely invent them or discard their evidence. |
| Native topology and reusable preparation | Existing explicit HTTP instruction reuse, shared listener and separate finite capacity suffice. Definition/instance/work lifetimes remain separate; no universal compiled program, shared result registry or scheduler is needed. |

`OwnedProducerParticipation` is replaced directly with an owned native member
and its typed Servient turn. Its family constructors invoke the existing public
execution capabilities in Servient. The custom bounded turn seam supports linked
capabilities; no native callback gains a dispatcher or logical registry. Existing
callers migrate to the appropriate constructor. This adds one operation pointer
inside the existing box, identity/error storage in the fixed member vector and
their actual admission charges, without a second native owner or work registry.

Each `ComposedProducerExposure::step` checks original membership and supplies
independent participant/lane credit. It visits siblings after short work/errors
and reconciles native evidence at Servient. Native Action ingress cannot consume
the continuation/cleanup allowance. Errors and Pending cleanup stay observable;
no turn automatically publishes, acknowledges, reaps, emits or returns a complete
drain claim. The existing exact `retire` boundary remains binding. Low-level
manual operations remain useful independently of the opt-in aggregate policy.

## Action progress under tight credit

The original `8e3593cad2b75880b5f0c7e6e728d48c59c0931a` implementation paid an
unconditional `close_revoked_actions` scan followed by `progress_actions` on the
same allowance. An independent probe, rerun during this correction, measured zero
continuation polls after 100 aggregate turns with four configured slots and four
Actions CleanupItems, despite direct manual progress completing with that same
allowance. The [repository HTTP regression](../../protocol-bindings/protocols/http/tests/action_producer/progress.rs)
also failed before the correction: its manual invocation completed, but the
aggregate invocation made no poll in 100 turns. This is unnecessary orchestration
cost, not merely a reason to demand more caller credit.

`progress_actions_closing_revoked` replaces the standalone marking helper. Both
it and manual `progress_actions` use one selection algorithm; optional marking
happens in the same prepaid traversal. The selected original index remains valid
under the exclusive store loan through progress and terminal bookkeeping. Calling
the handle-based step would scan again for information already established;
updating the timestamp through another handle lookup would repeat it again.
Direct handle APIs keep their lookup costs; the aggregate operation pays only its
actual selection and original callback envelopes. No cache, dirty flag, scheduler,
new runtime, native SPI change or work/result owner is introduced.

For the four-slot, type-only HTTP fixture, the tests check these actual allowances:

| Work | CleanupItems | HandlerSteps |
| --- | --- | --- |
| Normal selected work | 4 for selection | 4225 for its original output/media/poll envelope |
| First revoked cancel/close | 4 + 1 cancel + 1 close | 0 |
| Later revoked close | 4 + 1 close | 0 |
| Failed old cancel/close and a current participant's normal progress on one shared budget | 10 total | 4225 total |

The five qualified real-HTTP cases cover:

- Direct manual and aggregate normal completion under the same four-unit cleanup
  allowance, including 100 aggregate turns without re-polling an unread result.
- A scan allowance of three leaves both scan and callback credit untouched and
  makes no poll. Exactly four scan units with one short callback unit pays only
  the scan; the exact callback allowance then completes. Unread completed entries
  need no further callback credit; empty selection returns no work.
- Actual described HTTP DELETE requests cooperative cancellation of current
  work; aggregate turns still poll normal work and retain its successful result.
  Manual progress after logical revocation also retains normal late completion.
  Neither policy is silently converted into forced local close.
- Two current invocations in one participation share tight turns: the first
  remains Pending and the second completes on its next fair selection despite
  zero native credit. Native Backpressure remains reported, and both original
  results stay independently acknowledged and funded.
- Two revoked invocations and a current independent publication share one store.
  An actual shared ten-unit cleanup budget pays an old cancellation/close error
  and a live sibling's normal completion with no replenishment between them.
  The next six-unit turn closes the other revoked invocation; the failed one
  cannot monopolize selection. Three later five-unit Pending close turns and a
  scan-only short turn retain its original work and failures. Aggregate turns
  continue that cleanup while the independent publication returns actual finite
  HTTP 200. Release preserves original cancellation failure, first close failure,
  Cancelled result and PossiblyApplied effect. Native sockets can be rebound
  after retirement; caller-held results retain both original banks until disposal,
  after which every account is zero.

These are budget/ownership regressions, not throughput measurements. The existing
conservative configured-store scan bound remains; this correction does not supply
global scheduling fairness or refund unused by-value participant allowances.

```sh
cargo test --locked -p clinkz-wot-binding-http --test action_producer progress::
```

## Real execution and adversarial evidence

The archived Host run drove finite HTTP, continuing HTTP Actions and both
handwritten MQTT roles. It exercised independent publication, original
results through replacement, service failure and physical release.
[Original mixed-role run](https://github.com/yushun1990/clinkz-wot/blob/66bae6e0cecc77c73248702931e5feb2851ccf13/docs/evidence/host-execution-integration.md#real-execution-and-adversarial-evidence)

Two [focused real-HTTP cases](../../protocol-bindings/protocols/http/tests/composed_thing/execution.rs)
challenge the aggregate boundary. A busy original listener records startup
failure while the next member still installs closed; no partial publication
occurs. Replacing a typed loan with another same-owner/key/configuration runtime
cannot pass admission or give that new identity progress, while the valid sibling completes actual
TCP I/O in the same error-returning turns. Restoring the original member permits
complete retirement; the first turn error remains observable. Final listeners
and original account reservations release.

Existing native authority, publication qualification, finite work/retained result,
collection semantics, continuing callback/late-result, security and service
declaration regressions retain their prior scoped oracles. Qualification-only
linked fixtures supply explicit custom turns; their manual native tests retain
their original evidence scope and do not become aggregate execution claims.
The [Property server](../../protocol-bindings/protocols/http/examples/serve_properties.rs),
[Action server](../../protocol-bindings/protocols/http/examples/serve_action.rs)
use the same aggregate Producer operation. Action cleanup enumerates only
results to acknowledge, rather than implementing per-invocation close/progress.

Run the retained HTTP aggregate cases.

```sh
cargo test --locked -p clinkz-wot-binding-http --test composed_thing managed::execution
```

The PR records exact checked revisions and broader package, authority, feature
and example commands. Required GitHub `validation` proves diff hygiene only.

## Remaining architecture and product work

Concrete native setup and prepared-definition and instance assembly remain
verbose on the Host.
Further constructors/examples can improve that without changing semantic or
native ownership. Independently awaited result tasks still need a qualified wake
contract; the current single driving task/cyclic loop is usable. Logical deadlines
install no timer, per-member budgets promise no general scheduling fairness and
each deployment remains responsible for turns and result disposal.

Shared continuing Producer work capacity and broader Action/notification compiler
reuse need separate representation/evidence work; the finite capacity/HTTP reuse
claims cannot be inherited by them. Mixed authentication/HTTPS Actions and
notifications, evidence-bearing notification source verification, broader schema/
media support and shared secure infrastructure require real capability/security
work, not more NoSec examples. Client Discovery-to-execution usability remains
separate from the existing bounded retrieval capability. Constrained continuing
execution, supported-profile conformance/resource/performance, Host HTTP/HTTPS
production delivery and independent v1 qualification remain open. Nothing here
establishes remote receipt, rollback, exactly-once effects or fleet-scale behavior.
