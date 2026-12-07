# Independent preparation and execution for the finite Consumer

The finite Host path exercises PREP-ISOLATION-001, PREP-SELECT-001 and
PREP-REUSE-001 through the same Servient used by ordinary applications.
Continuing Actions, observations, Events and Producer publication use the
applicable contracts in [Planning](../spec/planning.md). Existing Producer
regressions cover exact final TD coverage, closed setup and first dispatch.

| Case | Executable observation |
| --- | --- |
| Offline UDP preparation and reuse | The downstream compiler constructs an owned program before constructing any call or response facility. The TD and compiler are dropped before any Consumer executor or access service exists. Two independently funded executors with different identities install the same definition. A denied instance performs no native work. After permission changes it can execute while a sibling holds a result against its own outstanding-call quota. Revocation fences the original instance while the sibling still completes a real datagram exchange. The compiler starts once and the original program drops once. [Downstream integration](../../tools/architecture-fixtures/open-consumer/tests/integration.rs) |
| Static HTTPS Basic support and live credentials | Preparation supplies the Basic target profile before constructing an executor, trust owner or policy. Installation rejects a NoSec-only service and a scheme-compatible service that lacks the Binding's native grant type. A compatible provider with missing credentials installs, then call admission refuses. A fresh installation of the same definition can execute after credential provisioning. Rotation fences the original unread result. An instance with the wrong authority cannot use the original service. [HTTPS integration](../../protocol-bindings/protocols/http/tests/security_https.rs) |
| Actual executor compatibility | A long HTTPS target prepared with a 128-byte bound installs on a matching executor. The default 64-byte executor rejects the same definition. A program with incompatible native operands fails with matching metadata and program type. Checked installation on another compatible identity drives a real HTTP Read and preserves the original logical result and call quota. [HTTPS integration](../../protocol-bindings/protocols/http/tests/security_https.rs) · [Runtime-only unit fixture](../../protocol-bindings/protocols/http/src/identity_tests.rs) |
| Native program handoff | A vacant slot is returned to its caller in the original allocation. An occupied slot can carry an optional native value through a failed type match and subsequent extraction. [Runtime-only integration](../../protocol-bindings/protocols/http/tests/execution_only.rs) |
| Result media qualification | The same UDP integer Read refuses a one-byte media carrier at installation with a quiet peer. A 16-byte carrier installs and delivers the peer's JSON value. A body cap of one byte permits installation. Separate branch cases cover an empty Action, an explicit error value and inherited operation output. [UDP installation](../../tools/architecture-fixtures/open-consumer/tests/integration.rs) · [Branch cases](../../core/src/consumer/finite.rs) |
| Installed data and capacity | Static support can succeed while an actual validator lacks a required schema or collection facet. Full-set installation fails and releases provisional records. The unchanged definition can be retried or independently installed as a compatible subset. When the installation bank is saturated, the original program survives refusal and is destroyed once when its definition is dropped. [ReadMultipleProperties regressions](../../protocol-bindings/protocols/http/tests/read_multiple_properties.rs) · [Downstream integration](../../tools/architecture-fixtures/open-consumer/tests/integration.rs) |
| Operation selection and inspection | A UDP Read executes when two HTTP targets qualify a later Form or a different Property. Compiler job counts show when preparation skips the fallback and when inspection qualifies it. Named and required-set ambiguity is reported before dispatch. Separate inspection locates it by site, operation and Form, and drops each inspected candidate program. Form and provider pins select through the same rule. [Downstream selection regressions](../../tools/architecture-fixtures/open-consumer/tests/support/finite_selection.rs) |
| Bounded native progress and recovery | A byte-at-a-time downstream compiler yields its owned cursor. Cancellation, abandonment, and native step failure release it once. A stalled second provider exhausts the same search limit after the first produced a program. The first program and second cursor retire once, the peer receives no datagram, and a fresh pinned attempt succeeds. [Downstream integration](../../tools/architecture-fixtures/open-consumer/tests/integration.rs) |
| Allocation refusal | A second loan of the same deterministically refused Form makes zero allocator requests. The next Form can attempt resolution. The allocator rejects the real semantic arena, Host slot or native cursor allocation. The original cause survives and the compiler can be retried. [Allocator regressions](../../tools/architecture-fixtures/open-consumer/tests/allocation.rs) |
| Reusable HTTP instructions | HTTP instances share normalized instructions while retaining their own destination, policy and result. Weak references and allocator observations track the actual owners through cancellation, held results and final release. [HTTP definition reuse](../../protocol-bindings/protocols/http/tests/support/definition_reuse.rs) |

A subsequent loopback UDP probe exercised the caller-owned per-operation
Read. A receiver lent its only 64-byte cell to validation while the decoder
required exclusive scratch in the same cell. Both legal values, 41 and 42,
failed handoff. A constructor that knew the pairing refused before any
datagram. With separate scratch or a decoder reading the loan directly,
both values succeeded. This establishes a structural precondition for
whole-Thing admission. The existing per-operation API and this probe do not
demonstrate it at the public Thing boundary.
[Reviewed probes](https://github.com/yushun1990/clinkz-wot/blob/2143c95c57cc859a715e85fb1add569176c020ce/workspace/0135-engine-resource-ownership-capacity-admission.md#assessment-of-the-independent-review)

The execution graph is checked with normal Cargo dependency edges for
clinkz-wot-servient-finite, the downstream Binding without default features,
and HTTP without default features. The runtime-only HTTP test uses a native
program supplied directly to the same installer. The source-enabled UDP and
HTTPS tests also use that installer after the preparation owners have expired.
This evidence covers in-process reuse, including different executors and policy
owners. Cross-device transport of programs has separate deployment requirements.
