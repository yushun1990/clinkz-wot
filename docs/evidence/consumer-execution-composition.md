# Managed Host Consumer execution composition

The recorded measurements and API examples apply to their original revisions.
The [independent finite preparation evidence](independent-finite-preparation.md)
covers the current preparation and installation boundary.

This increment establishes optional execution composition for the supported Host
Consumer subsets. It does not claim independent acceptance, package/milestone
closure or production qualification. The exact contract is
[Runtime Safety](https://github.com/yushun1990/clinkz-wot/blob/e38521a7fd1c7b4ef3707abcbe0315c12d584ad1/docs/spec/runtime-safety.md#host-consumer-execution-turns);
[topic 0125](../../workspace/0125-consumer-execution-composition.md) records the
problem boundary and rejected alternatives.

## Archived Host composition

The pre-cutover run joined finite HTTP, continuing HTTP Actions and MQTT
notifications under managed Consumer authority. A deployment-supplied turn
exercised independent progress, deadlines, replacement, abandonment and
release. The archived example illustrates the caller-owned deployment loop.
[Original mixed cases and example](https://github.com/yushun1990/clinkz-wot/blob/66bae6e0cecc77c73248702931e5feb2851ccf13/docs/evidence/consumer-execution-composition.md#executable-managed-httpmqtt-composition)

The retained HTTP test holds a finite result through a continuing Action
admission refusal, recovers the original Action input, then holds the Action
result through a finite Read refusal. Disposal releases the shared outstanding
quota in both directions. [HTTP Consumer quota regression](../../protocol-bindings/protocols/http/tests/action_consumer.rs)

An HTTP Read authorization callback also attempts to drive a continuing
Action, and an Action callback attempts to drive the Read. Both nested drives
return a lifecycle error before invoking the other operation's policy. The
original Read and Action complete on their own turns.
[HTTP callback regression](../../protocol-bindings/protocols/http/tests/action_consumer.rs)

## Finite Read paths

The Host HTTP Read, semantic compilation, parser and pressure workloads now
submit through `ConsumerCalls`. They retain the result while driving native
retirement, exercise last-unit refusal on the shared outstanding account and
check reuse after disposal. Local file descriptor and allocation probes observe
the migrated execution path.

The downstream application uses `ConsumerRegistry` with preparation enabled to
prepare qualified HTTP and UDP mappings. It drops the TD and registry, then
executes the same mappings over real sockets through `ConsumerCalls`.
[Downstream handoff test](../../tools/architecture-fixtures/open-consumer/tests/integration.rs)

With the HTTP `prepare` feature disabled, the Binding's test builds the native
program using private HTTP types. It supplies the execution-only registration to
`ConsumerDefinition`, binds the definition and executes a real TCP Read through
`ConsumerCalls`. It also checks stale Binding generation and changed configuration
before call admission. [HTTP execution-only test](../../protocol-bindings/protocols/http/src/identity_tests.rs)

```sh
cargo test --locked -p clinkz-wot-binding-http --test repeated_reads --test lifecycle_races --test fd_pressure --test allocation_trace --test producer_serving
cargo test --locked --manifest-path tools/architecture-fixtures/open-consumer/Cargo.toml --test integration
cargo test --locked -p clinkz-wot-binding-http --no-default-features --lib --test execution_only
```

## Notification aggregation and retained regression evidence

The [notification owner tests](../../servient/finite/tests/notification.rs) add
three aggregate-turn counterexamples: rotating one-poll credit between a stalled
and healthy conversation; blocked/failed reply retirement after cursor abandonment
while a stop view survives; and zero-credit observation of passive parent loss.
Sibling delivery continues under failed cleanup. Live cursors keep their terminal
reports until explicit handoff. No response is fabricated, and prepaid backing
cannot be released before complete original response/participant retirement.

The downstream observation Binding attempts a finite Read from its receive
callback and from final service release by a report or idle view. Each attempt
returns a lifecycle error. The UDP peer has received zero bytes when the
callback returns, then receives the request and answers the independently
driven Read. [Downstream composition fixture](../../tools/architecture-fixtures/open-consumer/tests/support/composition.rs)

Aggregate driving intentionally discards a fully retired abandoned cursor's report.
Keep the cursor for a required report, or use the existing manual cleanup/report
API when collecting reports after cursor loss. Existing per-handle/per-conversation
polling remains supported. Existing Action callback/late-output/retirement tests,
notification occurrence/response/loss tests and original F1/F2/F3 service/declaration
regressions remain applicable; the helper delegates those original transitions.
The new HTTP replacement test preserves unread original native output; it does
not claim that the stock HTTP mapping can retrieve output after dropping its
socket during local close.
