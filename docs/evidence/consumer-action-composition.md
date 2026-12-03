# Consumer Action composition evidence

Scope: continuing Host Consumer Actions with manual execution. Contracts remain
in [Planning](https://github.com/yushun1990/clinkz-wot/blob/e38521a7fd1c7b4ef3707abcbe0315c12d584ad1/docs/spec/planning.md#continuing-consumer-action-preparation),
[Core](../spec/interaction-core.md),
[Runtime Safety](https://github.com/yushun1990/clinkz-wot/blob/e38521a7fd1c7b4ef3707abcbe0315c12d584ad1/docs/spec/runtime-safety.md#continuing-action-associations-and-invocation-capacity)
and [Binding SPI](../spec/binding-spi.md). Alternatives are recorded in
[0124](../../workspace/0124-consumer-action-association-capacity.md).
This is implementation evidence for Owner-directed acceptance, not independent
review, architecture/package/milestone closure or production qualification.

The [composition fixture](../../protocol-bindings/protocols/http/tests/support/action_composition.rs)
wraps the actual HTTP compiler, executor and services, with real additional
service backing and mutable qualification revisions. It delegates native tokens,
control destinations, framing and I/O to the production Binding. The existing
[Consumer-to-Producer suite](../../protocol-bindings/protocols/http/tests/action_consumer.rs)
continues to exercise acceptance, pending/query/completion, distinct selected
control registrations/Forms, cancellation acknowledgement and uncertainty, both
role replacements, late results, resource refusal and original cleanup ownership.

For automatic selection, a live HTTP Producer returns the same completed value
as a pinned compatible Query in either Query Form order. Pinning the incompatible
listener refuses before Invoke, and that listener receives zero connections.
The external Consumer fixture registers HTTP alongside independent datagram Invoke
and control implementations. With either registration order, it sends the original
HTTP token to the HTTP Query and receives `42`. Removing that Query selects the
datagram pair, whose Query receives its own token and returns `24`. Two Invoke
providers qualify on that datagram Form. Only one returns the numeric continuation
accepted by its control.
[HTTP integration](../../protocol-bindings/protocols/http/tests/action_consumer.rs) · [Mixed-Binding fixture](../../tools/architecture-fixtures/open-consumer/tests/support/action_selection.rs)

Two datagram Forms isolate the unit of qualification. Form 0 offers Invoke and
Form 1 offers Invoke and Query. Pinning Invoke to Form 0 and selecting
automatically both choose Invoke 0 and Query 1 with 128 compiler units. With
127 units preparation refuses before I/O and releases its reservations. The
automatically selected Query sends the original token `7` and returns `24`.
Automatic selection also fits the minimum temporary capacity measured for the
pinned choice and refuses one byte below that boundary. In a second case, both
Forms offer Cancel. Form 1's Cancel compiler fails.
Automatic selection uses Query 1 with Cancel 0, and pinning Cancel 1 exposes
the original Binding error. All three regression checks failed on `005ac0b6`.
[Downstream qualification tests](../../tools/architecture-fixtures/open-consumer/tests/support/action_selection.rs)

With three single-operation Forms, two Invoke providers offer distinct native
tokens. Query 1 accepts only the numeric token. Query 2's compiler fails. On
`6baed041` pinning Query 1 succeeds and automatic preparation returns the later
error. In either registration order, the corrected automatic choice sends
`QUERY 7` and receives `24` with exactly 192 compiler units. With 191 it refuses
before I/O and refunds its reservations. Pinning Query 2 still returns its error.

A second datagram TD has an earlier Query with a later compatible Cancel and a
later Query with an earlier Cancel. The selected Invoke returns an ASCII token.
The selected Cancel and Query send it to the peer. A hard failure compiling
that required Cancel propagates even when pinning the later Query succeeds.
Competing Invoke providers and competing controls for one Invoke both produce
ambiguity at the preferred complete combination. Multiple Query providers for
an Invoke that cannot use any Cancel leave a unique complete assignment usable.
[Provider preference and ambiguity fixtures](../../tools/architecture-fixtures/open-consumer/tests/support/action_selection.rs)

An exhausted Invoke offering an ASCII token releases its cleanup slot before
the next Invoke offers a numeric token. With two cleanup slots, automatic
preparation retains the numeric Invoke
and the cached Query. Their UDP exchange returns `24`. Pinning Query to an
Invoke-only Form or to an unregistered Binding spends zero compiler credit.
With Invoke 0, Query 1 and Invoke 2, a definitive empty Query stops automatic
selection at 64 compiler units, even if Invoke 2 would fail. A second case
exhausts two Cancel Forms before reporting the same result. With three Invoke registrations,
two successful 32-unit compilers establish ambiguity at 64 units. At 63 units
the outcome is still undecided and preparation returns backpressure. The
fixture also checks early ambiguity when Query or Cancel completes the tuple.
[Selection resource and ambiguity regressions](../../tools/architecture-fixtures/open-consumer/tests/support/action_selection.rs)

With two Invoke Forms and eight declined Forms before each usable Query and
Cancel, twenty native compiler calls cover the twenty Form/operation pairs.
The second Invoke reuses the first Invoke's Query probes. Its numeric token
completes Cancel and Query over UDP and returns `24`. Pinning one coordinate
in a 32-Form Action reduces temporary backing by at least the bytes of the 31
excluded targets.
[Selection storage regressions](../../tools/architecture-fixtures/open-consumer/tests/support/action_selection.rs)

A reload between two competing negative compiler observations refuses selection.
Stable competing providers report ambiguity, and short probe credit refuses before
native start. A pinned provider and a previously selected, still-authorized
association each complete a real datagram Invoke after a competitor becomes eligible.
Revoking another instance of that same definition starts no exchange. The fixture
also releases all original accounts. [Configuration and instance fixture](../../tools/architecture-fixtures/open-consumer/tests/support/action_selection.rs)

One retained data owner and one access owner serve three operations in two
independent installations. Their two definitions are prepared at separate banks
before either service is created. Adding 60,000 bytes of backing to either
service increases only the service bank's reservation by 60,000 bytes. The
installations keep the original service funded after the caller drops its
references.

The [preparation accounting regression](../../planning/tests/consumer_action_ownership.rs)
prepares with different Form media lengths. Each definition reserves the
difference in media bytes at its own bank. Funding that fits the short media
can refuse the larger copy before entering the compiler and refunds its
provisional owners. With each admission
temporary or peak limit set to 64 KiB in turn, the compiler allocates scratch
at its exact remaining allowance. One extra byte refuses before compiler entry
and identifies the limiting resource. Final owner disposal returns the
preparation bank to zero. A 1 KiB independent charge in a 64 KiB shared peak bank survives
preparation. Raising the local temporary ceiling from 48 KiB to 1 MiB gives
the same measured Engine peak and still admits the mapping.

In the downstream UDP fixture each native mapping allocates 36 KiB. One mapping
fits a 64 KiB admission peak. A pair is refused before the second allocation
under either peak ceiling, with the original bank fully released. At 192 KiB
the pair retains 72 KiB of native buffers after preparation and returns `24`
using its original continuation. A separate case discards an incompatible
36 KiB Invoke, reuses the funded Query and completes with the later Invoke.
[UDP selection and accounting tests](../../tools/architecture-fixtures/open-consumer/tests/support/action_selection.rs)

Three provisional programs and a structured output schema stay funded through
the closing revision observation. The programs share one 32 KiB rollback
allowance. A changed or unavailable revision makes each native destructor use
that scratch before release. A separate ambiguity case disposes two rejected
programs under the same shared allowance. Successful handoff releases
preparation scratch and retains the original definition backing.
[Rollback and revision tests](../../tools/architecture-fixtures/open-consumer/tests/support/action_selection.rs)

An unavailable security branch uses no target work. A two- or three-operation
tuple fits its exact lowering allowance when its first compatible branches settle
selection. A later Invoke origin resumes a paused Query branch while retaining
its cached program. A useful later Invoke branch can also expose another binding
assignment or complete an earlier control Form. The HTTP compiler declines an
unsupported Invoke template so automatic selection reaches the same literal
Form as an explicit pin.
[Planning regressions](../../planning/tests/consumer_action_ownership.rs) · [HTTP regression](../../protocol-bindings/protocols/http/tests/action_consumer.rs)

A Query-only tuple fits two cleanup slots when the first Invoke branch is
incompatible and the next one can complete it. The Invoke, Query and Cancel
case fits three slots when Cancel rules out the first origin. A four-branch
Invoke reaches the preferred Query with twelve provider credits, including
one compatibility check per original pair, final construction and both
revision observations. When every origin declines that Query, the later
Query still selects the original preferred Invoke branch.
[Resumption accounting tests](../../planning/tests/consumer_action_ownership.rs)

With competing Invoke Bindings, a sole Query can rule out an origin before
Cancel is lowered, fitting the tuple into three cleanup slots. A sole Cancel
can rule out an origin before a later Query is lowered, fitting the search into
four slots while keeping the first Query cached. Both registration orders
preserve the compatible origin. The rejected Invoke's destructor uses its
funded scratch and cleanup slot before the next control compiler runs.
[Control Form rollback tests](../../planning/tests/consumer_action_ownership.rs)

Changing an installed data policy, native revision or access backing refuses
new work through the old installation. Refusal returns the original input
and leaves invocation capacity available. Explicit installation qualifies a
fresh compatible configuration. Incompatible program, service or backing
returns the exact definition and participants. Changing the static capability
or compiler configuration during preparation releases its provisional
definition.

The real HTTP fixture prepares one Invoke/Query/Cancel tuple before creating
execution services, drops TD and compiler ownership, and installs the same
definition for three Consumers on different actual registrations. The total
lowering count stays at three. The two one-slot capacities admit independent
invocations. Revoking the first owner fences its work. The second still
cancels and queries its original invocation using the registration identities
attached to its installation. A third association later uses that same
capacity. [HTTP installation and authority tests](../../protocol-bindings/protocols/http/tests/support/action_composition.rs)

With HTTP preparation disabled, a runtime-only test refuses an incompatible
native target bound and an incompatible access configuration before opening an
exchange. The compatible installation drives POST, DELETE and GET against an
independent TCP peer. All three use the supplied source-free definition and
the controls carry the original continuation. [Runtime-only HTTP test](../../protocol-bindings/protocols/http/tests/execution_only.rs)

A downstream UDP Action declares an anonymous Invoke branch first. Its token
format cannot reach the described controls. The same Invoke target's declared
API-key branch completes the tuple with a different Binding for Query and
Cancel. Installation refuses either control's mismatched actual token contract
and a service that cannot issue the expected native grant. A successful
installation requires zero permission and credential calls. A missing grant
and live denial refuse before any socket opens. A subsequent Invoke, Cancel
and Query deliver three separately issued credentials to their actual targets.
[Security and transfer test](../../tools/architecture-fixtures/open-consumer/tests/action.rs)

Service, definition, three instance and two execution banks remain separate.
Outstanding instance quotas survive settlement handoff until each original
result is disposed. A one-outstanding-work instance refuses admission through
another empty capacity while either its invocation or handed-off result remains
retained; disposal permits that same association to use the other capacity.
After all public definition/association/capacity/handle views
are dropped, settlements retain their original services, definition and account
owners. Final result disposal releases every account; physical service destructors
observe original funding. Result access lends existing Core slice views, with
compile-fail examples rejecting detached normal/native/input body Arcs and escaped
loans. The bytes lent by a shared settlement have the same backing address as
the original HTTP value checked by its validator. The original shared result
quota remains held through disposal. HTTP still allows only one unretired finite exchange
per actual registration. Independent Engine capacity does not increase that
native allowance or imply one connection per Consumer.

Additional real HTTP cases change an access or data qualification revision,
service backing or native bounds after unread completion. Another changes the
qualification revision during actual Query output validation. Each observed violation of the relevant original native/authority or retained Query data dependencies
irreversibly fences its own invocation. Restoring declarations cannot enable query or successful handoff;
original identity and native output remain in the failed settlement. A fenced invocation retains late output as raw evidence independently of the
availability of the returning validator.

The operation-scope HTTP counterexample uses three independent operation data/
access services and native mappings. Changing only unused Cancel access revision,
retained backing or native backing limits leaves pending Invoke and its
independently authorized Query result usable. Per-instance Cancel denial likewise
refuses before effects. Cases cover both never-used Cancel and an acknowledged,
fully retired cancellation: a failed later request preserves original identity,
continuation and known cancellation status. No refused request starts native work.
Metadata changes still refuse admission through the original association.
A new installation qualifies compatible revisions and declarations. Unfunded
service backing refuses installation.

This counterexample fails against `306d3d9` with Closed instead of Pending after
only the unused Cancel revision changes. No funding is released because a control
becomes unavailable; the original complete definition/services remain retained.
A raw immediate Invoke completion similarly survives an independent unused Query
revision change before completion or handoff, without entering Query/Cancel policy.
The access-callback regression uses independent control codecs: losing the
retired Invoke codec during control access leaves the selected Query/Cancel
usable, while full qualification still refuses new invocation admission. Losing
Query's actual codec before Query admission refuses without native effects or
revoking pending Invoke; an independently authorized Cancel remains usable.
Negative cases change the actually admitted Query/Cancel revision with native work
owned: the invocation stays irreversibly fenced through pending or failed
retirement, preserves raw late Query output and uncertain Cancel status,
and releases only its original owners. The unread-result HTTP cases use independent
Query services to ensure narrowing cannot bypass its selected grant/bounds.

The [raw callback suite](../../servient/finite/tests/consumer_action_callbacks.rs)
retains deterministic occupied-slot/reentry, time, wake, unwind, cancellation,
late-result and bounded disposal cases. The independent
[downstream datagram fixture](../../tools/architecture-fixtures/open-consumer/tests/action.rs)
continues to use different actual invoke/control Binding types and blocked/error
retirement with retained raw evidence.

The HTTP body-allowance counterexample fails against `485b5e5`: Invoke accepts
input `12` under a two-byte body policy, then a Query with an eight-byte policy
returns valid integer `2400`. Invoke-centered validation closes it. The corrected
path completes with exactly one Invoke input validation and one Query output
validation. Conversely, Invoke's 32-byte policy cannot grant Query permission to
validate two-byte `24` under Query's one-byte allowance: the native output remains
retained, validation fails before codec entry, and settlement cannot succeed.
Independent service, definition, association and execution banks all reach zero
only after original settlement disposal.

The downstream representation tests use integer JSON Invoke input and a
five-character string output schema. The Query Form declares application/json with a text/plain response and
uses a plain-text service with a 64-byte body limit and 1024-byte scratch allowance. Invoke uses a separate
JSON service. The two services can both support the schemas, and an output-only
Query service qualifies the role it serves. Real datagrams retain `ready` as
`text/plain`. A too-small body limit or failed string constraint prevents
validated delivery and leaves the native value with the settlement. Query's
scratch claim begins at Query admission and is released after validation.
Cancel uses its native backing. The test never enters the unused Cancel codec.

A close that follows native poll failure can return late text after blocked
and failed cleanup, cancellation, Consumer revocation and root loss.
Retirement releases the exchange and preserves the original text/media and
first cause without calling the codecs. The settlement holds the original
failure, native evidence and shared claims through their respective releases.

The
[root QueryAllActions integration](../../protocol-bindings/protocols/http/tests/query_all_actions.rs)
uses two continuing associations and independent continuing/finite capacity under
one original Consumer authority against the actual HTTP Producer.

Validation commands and exact tested revisions belong in the PR. Focused checks
cover Core, Planning, Servient finite, HTTP and the independent downstream fixture,
with design projections and applicable no-default compilation. Required GitHub
`validation` establishes diff hygiene only.

The prepared programs specialize their original endpoints and native
configuration. Each installation owns its execution dependencies. Live access
and instance authority continue to govern original work. The archived Host turn fixture later exercised mixed HTTP/MQTT execution.
[Host turn evidence](consumer-execution-composition.md)

TD-driven Action preparation here runs on Host. The
[caller-owned continuing Action contract](https://github.com/yushun1990/clinkz-wot/blob/e38521a7fd1c7b4ef3707abcbe0315c12d584ad1/docs/spec/runtime-safety.md#caller-owned-continuing-action)
covers its separate execution path. Reusable qualified Producer exposures and
production qualification remain open.
Review 10's retained probe is historical against its
recorded API; the corrected live counterexamples are these executable fixtures.
