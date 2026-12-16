# Servient lifecycle

The public management address resolves a **current registration** in its
owning scope. An accepted interaction retains its original owner for
its entire life. These two uses of identity lead to different behavior during
replacement. [Scoped addressing](../spec/runtime-safety.md#scoped-thing-addressing) ·
[Interaction identity](../spec/interaction-core.md#original-work)

## Consumed Thing lifecycle

A plant application can consume a pump, discard the returned view, find
the pump again, read its pressure and remove it by name. It decides who can
use these methods. Callers can share one registration while using different
device credentials. Independently replaceable interfaces have separate
admissions.

For example, a trusted service with a fixed grant could use these operations.
The receiver selects the owning scope. Method names are illustrative.

```text
plant.consumed.read_property("urn:plant:pump-7", "pressure")
plant.exposed.describe("urn:plant:pump-7")
plant.consumed.remove("urn:plant:pump-7")
```

Suppose two Actions are running when the pump is removed and another pump is
admitted at the same key. A new by-name request resolves the replacement.
An old Query, late reply or cleanup callback stays with its own invocation
on the removed registration. Surviving facilities can continue to serve
other Things. The authorized infrastructure owner controls their shutdown.
A checked pressure snapshot can stay in a log without delaying either drain.
A borrowed receive cell, an outstanding callback and a promised late receipt
each keep their own owner until release or acknowledged transfer.

On the original pump a Cancel can settle while a non-terminal Query still owns
acquired native work, if their Binding and facilities support that overlap.
Once authoritative terminal job evidence is known, subsequent and
still-reversible accepted controls follow the mapping's terminal rules at the
last reversible handoff even while earlier native work awaits physical release,
and a retained terminal outcome remains observable to an authorized mapped
status Query within its live retention window without reopening the job. A
serial worker can release its Query and reuse its slot to send Cancel for the
same job. For an Event subscription, an invalid but safely attributable item —
rejected inside the Binding or after transfer — or an isolated reply retirement
failure keeps its own cleanup owner and can retire while the same subscription
remains usable under intact continuity and authority. [Action controls](../spec/interaction-core.md#actions) · [Occurrence handoff](../spec/interaction-core.md#occurrence-handoff)

## Exposed Thing lifecycle

A local exposure acquires what it needs with application dispatch closed.
On commitment, the public Forms, security, routes and behavior describe one
admitted local capability. New requests can then reach the captured behavior.
An exclusive route can require withdrawal and a service gap before staging.
Continuous service during replacement requires a deployment-qualified handoff.
Withdrawal fences new acceptance first. A request already accepted may still
own an original reply, child call or result. Each releases its actual resources
at last use or by acknowledged transfer. Retiring an exposure does not request
business cancellation of a running calibration. An accepted Cancel on that
job still needs its own disposition. Continued application work needs an
owner independent of the retired exposure.

A TD describes the interface. Interaction availability, local rendering of a
TD and external distribution have separate outcomes. An external Directory can
retain a TD while the pump is offline. [Publication and retirement](../spec/runtime-safety.md)
