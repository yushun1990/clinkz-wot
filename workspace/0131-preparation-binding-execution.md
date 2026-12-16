# Preparation, instance binding and interaction execution

Status: MIGRATED

[Independent preparation](../docs/spec/planning.md#independent-preparation-and-execution)
separates target support, actual assignment and current permission at use.
The three responsibilities need no mandatory Definition → Installation →
Association object chain. [#314](https://github.com/yushun1990/clinkz-wot/issues/314)
covers outstanding Notification and Producer handoffs. The bank and
fixed-destination handle below describe earlier finite callers.

## Reconstructed question

Baseline: `090e26c` (after #287). PREP-SELECT-001/PREP-REUSE-001 place
complete actual capability qualification in preparation; SAFE-AUTH-001 and
EXEC-SECURITY-001 retain live instance and policy checks. Reusable meaning alone
does not separate those responsibilities. This investigation uses source paths
and correctness counterexamples, without benchmark evidence.

| Path | Actual preparation and binding | Execution before this correction | Necessary dynamic work / misplaced invariant work |
| --- | --- | --- | --- |
| Finite Consumer | `planning/src/open_consumer.rs::prepare_inner` interprets Forms and selects actual compiler, schemas, media, security and execution; `core/src/consumer.rs::ConsumerDefinition::try_new` qualifies the mapping; `bind` captures access revision/work and bank; `StandaloneConsumerAssociation::try_new` attaches original logical authority | `consumer.rs::start_with_variables` searches mappings, checks declarations, resolves destination, authorizes, validates actual input, issues credentials and starts the sealed native call; `FiniteCallState` and `CallWork` recheck through progress, validation and unread handoff | Name selection is necessary when the caller supplies a name, but need not recur for a retained selection. Fixed-target resolution and complete `supports_data`/operation/URI eligibility scans are already-known facts. Actual variables, payload/selection, capacity, time, authority, dependency validity, permission, credential issuance and native result identity/shape stay live. |
| Continuing Consumer Action | `planning/src/open_consumer/action.rs` prepares independent Invoke/Query/Cancel mappings and data roles; `ConsumerActionDefinition::check_dependencies` qualifies schema roles and continuation compatibility; `ConsumerActionAssociation::try_new` captures per-operation access owners | `consumer_action.rs::Association::check_dependencies/check_operation`, `Selected::check_services/check_data` repeat support; `Selected::check` resolves the destination for the actual continuation and calls policy; the common Action kernel retains original invocation and exchange ownership | Rechecking the whole sibling inventory and asking schema/continuation compatibility again is invariant qualification. A new Query/Cancel selects its original mapping, but accepted work must not depend on unused siblings. Actual continuation destination, control intent, authority, operation-specific live dependencies and each returned output loan's validation remain necessary. |
| Consumer Notification | `planning/src/open_consumer/notification.rs` prepares owned program/configuration and schema roles; `ConsumerNotificationDefinition` qualifies schema support/native support; association captures access and bank | `consumer_notification.rs::CapturedServices::check_dependencies` calls the definition's complete schema/native support check around subscription, codec and policy callbacks; raw conversations independently authorize establishment, queued delivery, response and stop | Program/kind/schema support and unchanged security requirements need not be requalified for every delivery. Actual occurrence identity/member, payload, source proof when supported, recipient, permission, loss/capacity and original dependency validity do. A topic is no substitute for provenance. |
| Producer | `planning/src/producer_composition.rs::check_final_thing`, concrete providers and `publication.rs` qualify the entire final retained TD, actual routes/behaviors/services and closed native participation before local publication | `host.rs::poll_dispatch` resolves native candidates to a current instance/behavior, verifies ingress, validates actual input, authorizes, captures behavior and validates output; `pair_is_current` checks original identity/configuration/work; continuing Actions and notifications keep separate stores and emission authority | Final-TD coverage/readiness/collision qualification belongs before publication. Native candidates are per-ingress facts: resolving one to current semantic authority is necessary, as are authentication, payload validation and policy. Once accepted, the captured behavior must remain original. Publication inventories are not executable dispatch permission. No evidence here justifies eliminating those live checks or redesigning native matching. |

The caller-owned Read/Action paths also separate qualification from common
state transitions, but prove different storage representations. Their existence
does not make Host `check_dependencies` a cheap or properly scoped operation.
The Producer trace also exposes a concrete static traversal:
`HttpFiniteBinding::additional_validation_work` walks all mappings and their
schema/response roles whenever `host.rs::pair_is_current` asks for the declaration.
The declaration's validity must stay live, but recomputing its immutable
inventory is not required by that check. `program_for(candidate)` is separately
repeated for input validation, response-contract access and output validation.
Initial selection from actual ingress is necessary; its accepted mapping can
then be retained with the original work. Final publication cannot preselect an
unknown incoming recipient, and a raw caller's supplied candidate still needs
validation. Notification's per-subscription search for any unsupported named
subscription role is likewise invariant for an unchanged prepared collection.
HTTP's own artifact parsing/address verification remains concrete Binding work;
this task does not optimize it or prescribe a universal native artifact.

## Decision and alternatives

Retain the result of qualification with an explicit invalidation contract,
instead of repeating the qualification algorithm. Finite data/native capability
answers are stable within a non-reused qualification revision. Availability and
original resource declarations remain separate passive checks. Access requires
an explicitly adopted qualification revision covering security support and live
security dependencies. Changed
support invalidates the old definition; binding cannot refresh it. A revision
is dependency evidence, never permission or a cache key.

Add one finite Property Read binding that retains the selected mapping,
original association authority, instance bank and fixed resolved destination.
Its calls use the existing finite admission, native sealing, progress, result
and cleanup implementation. Variable destinations are resolved per interaction.
Name-based convenience calls still perform name selection. Dropping the handle
does not revoke; removing/replacing its association or parent does.

| Alternative | Disposition |
| --- | --- |
| Keep rescanning because callbacks can invalidate dependencies | Conflates detecting change with proving capability again, and repeatedly traverses immutable schemas. Revisions plus original declaration checks preserve invalidation. |
| Delete checks and declare everything permanently immutable | Cannot represent actual service revocation or changing supported capabilities. Fixed services can use revision zero; mutable providers must propagate change. |
| Cache answers keyed by TD/name/configuration | Adds lookup, eviction and lifetime questions; does not itself establish live dependency validity or original authority. |
| Prebind all names/eagerly prepare all families | Unnecessary for one selected operation and may retain unused owners. |
| Universal executable plan/VM/Runtime or scheduler | No missing execution instruction model is established by this defect. The existing call kernel and actual Binding artifacts suffice. |
| Migrate Action/Notification/Producer together | Adds continuation, occurrence and publication boundaries without improving the finite counterexample. Their traced defects remain follow-up scope, not an inferred all-family acceptance. |

## Migration and falsifiable boundary

The detailed contracts migrate to Planning, Binding SPI and Runtime Safety.
WP-200/WP-400 record the focused implementation/evidence. Qualification counters
and zero lookup-credit calls must prove no repeated support/selection work;
real HTTP and independent datagram calls must preserve actual Binding execution.
Changed revisions/declarations, callback-time invalidation, denial, replacement,
short work/funding, late/unread results and final release must still be checked.
No milestone/gate status or general runtime/profile/reuse claim follows.

## Required adoption and destination ownership reassessment

At `5d7796e`, the data/native qualification methods default to zero, and the
existing optional access `security_revision` is repurposed to cover security
support. Source-compatible mutable providers can therefore withdraw support
without invalidating a prepared definition. This weakens the old execution
support checks. Three minimal providers in
`http/tests/support/qualification_adoption.rs` demonstrate native admission after
schema, operation or NoSec security support withdrawal. The failing reproduction
is retained at `4d8d120`; migrated tests also exercise unread-result refusal.

Require explicit `qualification_revision` methods on all three provider facets.
Access's required method replaces its optional `security_revision`, so even an
old credential-only override cannot silently adopt the additional support
contract. Explicit zero is appropriate for fixed providers; wrappers must retain
actual invalidation. Compiler-enforced adoption is preferable here to a fallback
full support walk, silent trust or runtime rejection of previously supported
providers. The necessary implementation migrations change no operation meaning.
This remains a trusted provider contract, not enforcement against an implementer
that deliberately reports a false revision.

The fixed destination originally had three separate byte owners: the bound
handle's Box, `start_selected`'s per-call Box, and `Definition::start`'s native
request Box. Distinct lifetimes require owners, not byte copies:

| Owner | Required retention |
| --- | --- |
| Bound Read | Selected fixed destination, with no call slot or permission grant |
| Accepted finite work | Original destination for later authorization, cleanup and settlement after handle/configuration loss |
| Native request | Stable owned operand independent of the construction borrow, including cancellation and rejection |
| Settlement | Original destination after native retirement and association/capacity-root disposal |
| Physical reservation | The original bank's charge until the final reference, independently of native retirement or logical revocation |

One immutable `OutboundDestination` shares the bytes and original reservation
through those lifetimes. A fixed operand is funded once at binding; per-call
capacity pays its reference/control/request/result obligations, not another copy
of fixed bytes. Dynamic resolution still creates one per-interaction operand and
shares it between work and native request under original call funding. Reference
count operations, call/capacity admission, fresh policy/credentials, actual
payload validation and native serialization/I/O remain real costs. Bindings may
retain their own parsed/encoded/security representations; this correction does
not optimize or standardize them. Pointer-identity and final-reservation-release
regressions establish ownership without benchmark measurements.

The initial shared-owner constructor at `ca0d687` trusts arbitrary funding,
including an unrelated resource kind or less than the owner/header/value backing.
A safe public constructor must enforce this transfer contract rather than rely
on caller documentation. Replace it with `try_with_funding`: inspect the existing
lease's kind and amount before shared-owner allocation; return both unchanged
inputs on refusal. The accepted lease keeps its complete original amount and
bank through final-owner disposal. This needs only Core-visible kind metadata,
not a new reservation type, accounting mechanism or funding-source replacement.


## Independent target qualification

At `0be2d8fb`, finite preparation still constructed outputs through the
executor and access registry. This could classify the same valid Form as
unsupported when destination permission changed, and retaining the definition
kept native and validation owners alive. Even an otherwise complete offline
compiler therefore could not use the normal Consumer entry point by itself.

The finite successor keeps the existing bounded compiler jobs and resolved
meaning, with a caller-supplied target profile. It places actual program and
service compatibility at the install edge, and retains revisions on the
installed mapping. A profile can describe Basic over HTTPS without holding a
trust or credential owner. Installation can then distinguish a service for
another native grant representation from a compatible service with temporarily
missing credentials. Only a current call answers the latter question.

Keeping a live pairing and bypassing its permission callback would still
require executor and codec ownership during preparation. Treating a Form or
an artifact digest as complete support would miss a response validator, security
placement or control relationship. Defining a uniform program or transferring
artifact bytes would add a representation contract to an in-process ownership
problem. The selected seam preserves family-specific programs and the complete
final Producer qualification obligation.
[Planning](../docs/spec/planning.md) · [Binding SPI](../docs/spec/binding-spi.md)
