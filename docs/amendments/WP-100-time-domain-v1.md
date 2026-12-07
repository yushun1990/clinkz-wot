# Logical time, deadlines and cleanup timing

This amendment owns the observable time contracts retained from ADR-0016.
A deployment can use its native clock and representation. The existing Rust
implementation uses `RuntimeClock`, `ClockId`, `MonotonicInstant`, `Deadline`
and `SourceTimestamp`. Code using those interfaces keeps their checked
behavior. Other deployments may establish the same comparisons and failure
dispositions directly. [ADR-0028](../ADRs/0028-capability-oriented-engine-composition.org) · [Original API and tranche evidence](https://github.com/yushun1990/clinkz-wot/blob/c5e43064fae3280f6d46273dd5d520d5d33f9d06/docs/amendments/WP-100-time-domain-v1.md)

## Logical monotonic domain

Each live domain has an identifiable epoch and a fixed positive tick rate.
Expose nondecreasing logical time. Extend a finite raw counter before
comparison. Elapsed time, subtraction, addition and conversion are checked.
A duration converted to a deadline rounds toward earlier expiry. Ordering
instants requires the same live clock domain. Core never infers an epoch or
an interaction deadline from civil time. A raw wrap period is at most
diagnostic. Extending a raw counter by successive samples is valid only if
the supplier guarantees an interval that excludes missed wraps. A board
that can sleep across multiple wraps needs an independent epoch or must
invalidate that domain. [Clock implementation](../../foundation/src/time.rs)

## Reset and exhaustion

A reset, lost epoch, restart or change of scale retires the old clock identity.
Do not reuse it while any timestamp, deadline or cleanup may still refer to it.
A required duration that cannot be represented refuses before overflow.
An exhausted domain can saturate while its work expires and drains. A distinct
live epoch may admit independent work while the old epoch still has deadlines,
held timestamps or cleanup. Outstanding work keeps its original deadline,
first terminal cause and cleanup owner. Comparing across epochs cannot show
that a deadline elapsed or reset its budget. If the old clock becomes
unavailable, apply the incomparable-clock disposition below. A single-domain
adapter may drain before switching when its facilities require it.

## Source timestamps

`API-SOURCE-TIME-001`: Source retrieval, freshness and lease comparisons
distinguish monotonic time, Unix milliseconds and unknown time. Monotonic
values compare only for matching clock identity and scale. Two Unix-millisecond
values compare by their signed millisecond values. Unknown values, mixed kinds,
different clock identities or conflicting scales are incomparable. Extracting
raw ticks cannot bypass the scale check. A private native representation must
carry or otherwise establish the facts its comparison requires.

## Deadline

`TIME-001`: Every interaction, admission, retention and cleanup deadline uses
its supplied monotonic domain. A missing deadline never expires. A finite
deadline expires at or after its instant on the same clock. A retry or
capacity wait retains the original deadline. At the operation's linearization
point, published terminal success wins if it precedes timeout cancellation.
If timeout wins, settle with `TimedOut` even if native success arrives later.
Retain that evidence on the original work. Clock incomparability fences
successful delivery and cannot establish elapsed time.
[Cancellation and late results](../spec/runtime-safety.md#cancellation-and-late-results)

## Incomparable-clock disposition

| Boundary | Error category and phase | Disposition |
| --- | --- | --- |
| Caller-supplied timing at admission | Validation, Admission | Refuse before publication or effects. |
| Live interaction deadline | InternalInvariant, Handler | Begin cancellation. |
| Live Binding/driver deadline | InternalInvariant, Binding | Begin native cancellation and cleanup. |
| Cleanup timing after acceptance | InternalInvariant, Cleanup | Retain or transfer original cleanup ownership. |

Each failure above has retry class `Never`. A runtime may project these
facts through local errors or the current `CoreError`. The current checked
comparison returns `None` for incomparable values.

## Cleanup timing

Validate both the earliest retry and the deadline against the supplied
cleanup clock. If both are present, the retry instant must be comparable
and at or before the deadline. Preserve the owner on failure.

Comparable before/equal/after values, missing deadlines, raw wraps and
delayed observations, reset, mismatched scales, exhaustion, timeout racing
a late result, and ordered cleanup are portable evidence cases. Hold an old
timestamp and cleanup across admission on a distinct live epoch. Check that
the observations are incomparable and the original owner finishes or transfers
cleanup without rebasing its deadline. The original tranches and exact Rust fixtures describe their own implementations.
