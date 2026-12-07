# Production TD semantic join

This external crate exercises obligation 5 of the [WP-100 borrowed TD
contract](../../../docs/work-packages/WP-100-consumer-validated-thing-admission.md)
through production public APIs. It explicitly requests TD's `validated-thing`
capability. Its normal dependencies are production TD, Foundation, Core,
Planning's compiler/registration contracts and the existing concrete Property
Read binding fixture. No TD candidate, source
projection, private validator, copied semantic algorithm or production Planning/
Servient coordinator participates.

`Build::new` accepts only `ValidatedPropertyReadCursor`, obtained by driving
production inspection/Basic to its opaque proof. It cannot accept `&Thing` or
a synchronous-validation assertion. The production cursor provides effective
read operations, security, defaults and resolved targets. The fixture copies
each Ready event into up to eight owned rows and four scopes per row. Each
string copy has a size limit and can fail at its actual allocation. Empty
Property ranges and original Form indices survive the handoff.

After the validated traversal ends, the concrete registered compiler builds
one ConsumerCall artifact for each selected Form. Its cursor and output own
their data. The tests drop the TD and registration before reading the resulting
plans and native targets. The TD turn allowance applies to the validated
cursor alone. A finished traversal can be followed by native compilation
with zero TD credit. [Static registration](src/registration.rs)

The allocation observer checks release at each fallible TD and materialization
allocation. Its injection window ends before the concrete mock compiler's
infallible Box allocation. Cancellation and abandonment are exercised at every
public suspension, including a retained native cursor. Three compile-fail
cases exercise the trusted input and loan lifetimes. The independent UDP
fixture covers fallible allocation inside a native compiler.
[Join tests](tests/join.rs) · [Downstream allocator tests](../../../tools/architecture-fixtures/open-consumer/tests/allocation.rs)

Run from the repository root (CI uses Rust 1.95.0):

```sh
cargo test --locked --manifest-path td/tests/semantic-join/Cargo.toml
cargo test --locked --manifest-path td/tests/semantic-join/Cargo.toml --features order
cargo test --locked --manifest-path td/tests/semantic-join/Cargo.toml --no-default-features
cargo test --locked --manifest-path td/tests/semantic-join/Cargo.toml --no-default-features --features async
cargo check --locked --target thumbv7em-none-eabihf --manifest-path td/tests/semantic-join/Cargo.toml --no-default-features
cargo check --locked --target thumbv7em-none-eabihf --manifest-path td/tests/semantic-join/Cargo.toml --no-default-features --features async
```

The dependency graph is inspectable with `cargo tree --locked --manifest-path
td/tests/semantic-join/Cargo.toml --edges normal --no-default-features`.

The registered WP-100 evidence records the original acceptance scope. Complete
interface admission and interaction settlement belong to their current
work packages. [WP-100 evidence](../../../docs/evidence/WP-100-consumer-borrowed-td-admission.toml) · [Preparation](../../../docs/work-packages/WP-200-planning.md)
