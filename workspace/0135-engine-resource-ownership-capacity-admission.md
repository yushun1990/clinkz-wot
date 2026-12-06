# Engine Resource Ownership, Capacity and Admission Semantics

**Status** DISCUSSING. The ordinary product contract and any stronger deployment commitments remain Owner decisions.

A gateway can keep a pump addressable all day, use an HTTP connection for
one Read, and hand the application a pressure value that outlives both.
Each lifetime has a different end. I recommend that ClinkZ manage the
descriptions, registrations and original interaction obligations it creates.
It can use an existing SDK request, route, buffer or completion handle
where that handle already provides the required lifetime. A new limit is
justified where something else can accumulate or a deployment promises
a share of a scarce resource.

The accepted architecture is on master at `605edd57`. The earlier rounds
first proposed retaining an end-to-end feasibility test without a generic
ledger, then challenged that test as a condition of ordinary admission.
The starting point here is the work an application needs from a Consumer
and a Producer. [Product goals](../docs/architecture/00-system-goals-and-context.md#goals) ·
[Original proposal](https://github.com/yushun1990/clinkz-wot/blob/cd764e1dee1dd261740f72e6390a5a218f77d2be/workspace/0135-engine-resource-ownership-capacity-admission.md) ·
[Admission analysis](https://github.com/yushun1990/clinkz-wot/blob/7afc0382452ccc605ca7d9993d57d94b2757112b/workspace/0135-engine-resource-ownership-capacity-admission.md#alternative-admission-contracts)

## Follow a Read and an alarm through a gateway

On the Consumer side, the pump's TD tells the gateway which Property it
can read, the possible responses and which Forms can carry the operation.
After preparation the gateway needs the selected meaning, instance
operands, compatible client and local authority. Calling Read introduces
an original caller, deadline and result. A Binding may borrow a pooled
connection for that exchange. Once the response is validated and handed
off in independently owned storage, the connection can serve another
caller while the first one still holds the value. A value lent directly
from a native buffer keeps that particular buffer occupied through its
last permitted use. [Consumer flow](../docs/architecture/10-primary-data-flows.md#from-the-chosen-source-to-a-call) ·
[HTTP occupancy regression](../protocol-bindings/protocols/http/tests/support/native_occupancy.rs#L4)

On the Producer side, the gateway exposes pressure on a shared listener.
The physical listener already exists. ClinkZ adds a committed association
between this Thing, the public route, the behavior and the original
recipient. The inbound Read retains its own reply while the behavior
calls the pump. If the child refuses, the parent still owes a disposition
on that reply. If the pressure route is replaced, an earlier request
cannot reach the replacement behavior. For an alarm, the native interest
can be shared while two logical subscribers retain independent authority,
demand and stop. A broker can distribute a Producer emission even with
zero local subscriber records. [Intermediary flow](../docs/architecture/10-primary-data-flows.md#a-locally-exposed-intermediary) ·
[Producer sources](../docs/spec/interaction-core.md#producer-sources-and-subscriptions)

WoT supplies the affordances, Forms and data roles. It permits generic
protocol stacks and shared codecs. ClinkZ's complete-interface contract,
scoped management and promises about the fate of accepted work explain
the additional local state. Its physical representation can be an object,
borrow, database row, SDK handle or firmware constant. Several of the
lifetimes below can occupy one object. [WoT Architecture 1.1, protocol stacks](https://www.w3.org/TR/2023/REC-wot-architecture11-20231205/#protocol-stack-implementation) ·
[TD 1.1 Forms](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#form) · [ADR-0026](../docs/ADRs/0026-complete-interface-admission.org)

## Which resources need an owner

The last column gives the default enforcement for each lifetime. When an
existing owner already bounds the same population and size through the
same release point, that owner suffices. A separate counter or reservation
needs a reason of its own.

### Descriptions and registrations

| Resource and reason it exists | Who acquires it and what ends its lifetime | What can grow and the smallest sufficient limit |
| --- | --- | --- |
| Discovery or preparation in progress. Processing an individual TD is WoT work. Fetching pages, compiling Forms and producing an inspection report are separate, optional jobs. | Discovery owns the retrieval, visited links and page state until delivery, cancellation or exhaustion. TD, Preparation and the selected compiler own their input loans, scratch and partial output until transfer or unwind. Inspection owns its report until delivery or disposal. | Bound actual input and expanded output, nesting, members, visited links and simultaneous jobs as relevant. A bounded reader, forward cursor and bounded report can suffice. Directory pagination needs a cumulative byte or page limit across requests. Repeated alternatives or delegated callbacks may need a job-local visit limit. |
| Immutable meaning and prepared definitions. A source-free worker needs the selected rules and remaining operands. A Producer may also owe an accurate description on request. | TD, compiler or trusted author constructs the meaning and native entries. Instances and accepted work borrow or share them through their last use. Retain descriptive source or rendering inputs only where the deployment promises to supply the TD. | Share only across compatible dependencies. Bound independently supplied definitions, per-definition shape and any optional cache through their actual store. Static entries cost no per-instance allocation. An optional cache that promises a byte ceiling needs a bound at that cache. |
| Logical Thing registration. Independent lookup, authority and withdrawal are ClinkZ promises for the described Thing. | At registration the Servient takes the scoped key, individual operands, assignment and any bound context, including a Producer's behavior. Callers can supply distinct access contexts. Removal fences new use. Original work keeps its references until retirement. Dropping the last application view still leaves a managed Thing addressable. | Idle Things can exhaust keys, records or backing while call traffic is zero. A bounded table or provisioned store plus bounds on variable fields suffices. Identical definitions can share backing. A registration consumes a connection only when its selected facility actually requires one. |
| Candidate and publication membership. Coherent exposure or replacement introduces provisional work even when the listener is already running. | The Servient owns the candidate and expected incumbent. The Binding stages the actual route or subscription membership with ingress closed and secures the means to undo each acquisition. Commit transfers the membership to the publication. Refusal unwinds at its original owner. Physical release follows the last native user. | Concurrent staging or retiring candidates can exhaust slots independently of published Things. A serialized setup, bounded staging table, or exclusive native route claim covers its own population. Keep rollback with each acquired handle. A separate rollback budget buys nothing when the handle already carries it. |

An exact Directory-page boundary illustrates a legitimate use of bytes.
The Discovery client can accept the last legal page and refuse another
request after the session allowance is spent. The amount measured is the
body data permitted for that retrieval. The HTTP client's private memory
usage is immaterial to that decision. [Discovery contract](../docs/work-packages/WP-500-discovery.md) ·
[Session-byte tests](../discovery/tests/remote.rs#L663)

### Obligations created by actual interactions

| Resource and reason it exists | Who acquires it and what ends its lifetime | What can grow and the smallest sufficient limit |
| --- | --- | --- |
| Finite call, handler or child call. WoT supplies the operation. ClinkZ promises the original scope, authority, deadline and terminal disposition. | Before consuming an input or enabling an effect, the interaction owner takes custody of the operands and any owed reply. The Binding owns whatever native exchanges it starts. The logical outcome settles once. Each native exchange retires at its own last use. A suspended gateway parent retains its reply while an accepted child lives independently. | Bound actual outstanding work, including suspended handlers. A direct call frame, owned future, caller slot or SDK handle with the right identity and lifetime can suffice. A socket limit alone misses parked handlers and calls that use zero or several exchanges. |
| Continuing Action and its controls. The chosen mapping can make a job queryable or cancellable after Invoke returns. | The invocation owner establishes the original job, grant and receipt when Invoke takes effect, with correlation secured beforehand. Each accepted Query or Cancel owns its disposition and any native exchange. Release each control on retirement and retained job evidence at its promised retention end, subject to existing loans. | Long-lived jobs accumulate after sockets return. Bound actual jobs and retention where offered. An SDK job handle may supply correlation. If all available slots could be held by jobs waiting on Cancel, release the initiating exchange, preserve a control path or refuse the start that would strand it. |
| Logical subscription, demand and recipients. Observe and Subscribe introduce independent interests even when they share a physical session. | Servient holds each actual subscription's authority and demand from setup through stop, fencing and local disposition. Binding owns the native membership and any original setup or stop command through its own retirement. Removing one subscriber releases only its participation. | Bound actual local subscribers and fan-out work where these grow. Iterate committed recipients on demand. One shared broker send may need zero local recipients. An inbox, per-peer records and standing demand are costs only when that delivery contract requires them. |
| Occurrence, exclusive reply, value and retained result. A data role may promise an application-usable value or a reciprocal reply after the driving turn returns. | Unread items stay with the ingress owner. Transfer an item or loan with its original reply on demand and actual backing. Codec scratch ends when validation or conversion finishes. The reply retires after its mapped disposition or acknowledged transfer. The result or buffer loan ends on final disposal, possibly after Thing removal. | Bound actual input, decoded size, expansion, outstanding values and loans wherever each can grow. Fixed-size cells, a bounded copy or a real SDK loan can cover these. A promised complete value needs usable backing. A wire-length limit alone cannot bound decoded output, and a count of results alone leaves variable-size results unbounded. |
| Rollback, pending retirement and failure evidence. These are phases of original work, introduced by the possibility of reversal, late callbacks or a held loan. | The candidate or work owner retains its record, first local cause and late native evidence through local quiescence or acknowledged transfer of the complete obligation. A rejected transfer leaves the original owner responsible. Bound and redact the evidence presented to callers. | An in-place closing state holds its existing slot and needs a runnable close path under saturation. If cleanup outlives that slot, the pending work may grow independently. Secure space at the receiving owner before moving the obligation, or keep it in place. |
| Work per drive and across a finite job. ClinkZ promises progress for siblings and retirement even when caller-controlled input or callbacks can multiply work. | The driver owns a bounded step until return. A yielding job retains its cursor and original work. Completion, cancellation and exhaustion release its temporary state. Deployment supplies wakeups, clocks or manual drive. | A bounded native poll, byte slice, member batch or finite forward traversal often suffices. Charge actual visits at the job only if repeated probes, retries or reentry can exceed its promised total. Include synchronous callbacks. A clock deadline alone cannot bound a callback that never yields. |

Host and caller-driven deployments owe the same dispositions for the work
they accept. [Original work, Actions and Notifications](../docs/spec/interaction-core.md) ·
[Servient settlement and retirement](../docs/spec/runtime-safety.md) ·
[Binding delivery and release](../docs/spec/binding-spi.md#producer-matching-and-custody)

### Resources already owned outside the semantic engine

| Resource and origin | Who acquires it and what releases it | Where a limit or adapter is justified |
| --- | --- | --- |
| Connections, TLS state, packet IDs, protocol acknowledgements, retries, buffers, threads and broker queues. These exist in an ordinary protocol application. | The SDK, OS, broker or facility operator acquires and retires them under its native contract. A Binding takes only the client, route, request or loan it actually uses and returns it at last use. Independently owned shared infrastructure survives an individual Thing's removal. | Use the stack's pool, flow control, queue limit and release notification when they cover the same unit and lifetime. Convey native refusal, pending work, observed loss and effect evidence. A downstream Engine counter cannot cap an SDK's internal queue, broker or kernel. |
| Adapter-owned correlation, staging or copying. These arise only where the SDK contract falls short of a promised WoT handoff. | A Binding can attach original membership to an SDK callback or take a bounded copy before a borrowed callback buffer expires. It owns the extra state from capture through final consumption, callback quiescence or acknowledged transfer. | Use an existing request context, bounded map or handoff buffer when needed. If attribution, reply exclusivity or timely release cannot be established, isolate the facility or decline the affected sharing or capability. Private feasibility checks can report fit, a concrete incompatibility or pressure without exposing an internal memory inventory. |
| Domain state, credentials, application copies and whole-deployment capacity. These come from the application, platform or service contract. | The application owns its business state and releases its own copies at disposal. The Servient holds a behavior reference from exposure through last use by original work. A credential service owns the keys. An operation releases its scoped lease at last use and checks revocation before an effect or disclosure. The platform supplies allocations, stacks and scheduling under its own limits. | Use the enforcing service's limits. Whole-device RAM, process RSS, tenant isolation or latency require named owners and evidence for that deployment. A shared quota needs accounting only if independently admitted work competes for that particular ceiling and no existing facility enforces it. |

A useful test for adding a limit is whether the proposed population can
grow while the existing one stays fixed. A native connection cap cannot
bound idle registrations or unread results. Conversely, if a single
outstanding request already owns a bounded reply cell until disposal, its
occupancy bounds that cell as well. Adding another permit for the same
cell creates two release paths that can disagree. Ordinary object ownership
handles lifetime. A finite parent, slot count or enforced shape handles
growth. The two facts must both hold. [Capacity and handoff](../docs/spec/foundation.md) ·
[Caller-owned Producer acceptance](../servient/finite/src/borrowed_producer.rs#L380)

## When assessment, accounting or reservation earns its cost

| Decision | Evidence sufficient for that decision | Example and limit of the claim |
| --- | --- | --- |
| Assess suitability | A Binding may compare assigned buffer sizes, construct a native entry, measure a representative job or estimate likely demand. A sound bound can establish fit or a hard contradiction for the domain it covers. An estimate states its assumptions. | A firmware Binding can privately reject a mandatory encoded target larger than its fixed frame. A Host can use observed sizes to plan capacity. Neither action takes storage from a competing caller. A conservative deployment policy can decline an uncertain case and say why. |
| Enforce a limit or account for use | The owner checks actual length, container capacity, available slots or a native submission result at growth. A counter is useful when usage spans independently held objects and the owner has promised an aggregate limit. | A 64 KiB decoded-value cap belongs at decoding, including expansion. A tenant limit of eight unsettled calls across HTTP and MQTT needs one authority that claims and returns those eight units across both. The permit ends at settlement if that is the unit sold. A retained-value quota would end at disposal. |
| Acquire or reserve usable backing | Ownership of an actual cell, native loan or guaranteed supply excludes competing use for the necessary interval. Acquire on demand for current work. Reserve earlier only when a later failure would lose an accepted right or violate a stronger promise. | An exclusive inbound reply needs a settlement destination before behavior can escape. Its existing request record may provide one. A numerical debit with no buffer or acknowledging recipient cannot deliver the result. |
| Guarantee future availability | A deployment names the caller, operations, sizes, concurrency, interval, progress assumptions, suppliers and release point. Each bottleneck must protect sufficient interchangeable or dedicated capacity. | Guaranteeing one tenant Read while peers saturate the service requires usable supply at the Servient and each necessary facility. A free-slot snapshot or a successful test of an idle deployment leaves competitors free to take the slot. |

The historical Host bank stores limits, usage, peaks and coordinates across
all resource kinds. In the pinned 10,000-instance HTTP workload, provisioning
independent account domains took 62.973 MB against 0.019 MB with a common
domain at one call slot per instance. Both choices preserved independent
authorization. Only the former provided per-instance quotas. This measures
the price of that choice on that implementation. It gives no per-Thing
footprint requirement. [Host accounts](../core/src/host_accounts.rs#L8) ·
[Fleet measurements and scope](../docs/evidence/consumer-multi-instance-scaling.md#idle-active-and-physical-storage)

I would retire the following abstractions as their live callers migrate.

- **Generic byte budgets, footprint projections and banks.** Keep exact
  byte limits on things whose size matters, such as a retrieval body, decoded
  value or named arena. A count of fixed-shape elements may already bound
  the bytes. Memory estimates can guide commissioning and profiling. Remove
  the requirement to project every compiler, codec and SDK allocation into
  a common budget. Splitting that bookkeeping into one bank per layer
  still duplicates ownership and still misses opaque allocations.
- **Generic cleanup tickets and cross-layer reservations.** Keep rollback
  with each provisional acquisition and retirement with the original work.
  If native close itself needs a command slot, secure a usable close path
  before accepting work that could fill the last slot. If cleanup moves
  to a separate queue, the original owner retains the obligation until the
  queue takes it. Both cases need actual supply. A generic cleanup credit
  provides neither. A tenant quota and native exchange slot can both be
  real when their scopes or release points differ.
- **Universal work vectors and public resource reports.** An ordinary
  application names the Thing and operation. A Binding must say which
  mapping it supports, whether it took the offer, what pressure or effect
  it observed, and how the original work completes or retires. Its queue
  sizes, allocator layout and scheduler can stay private.
  Replace unrelated work-class credits with bounded native operations or
  the particular traversal limit a job needs. Report the enforcing scope,
  phase, retry conditions and effect certainty as far as observed. A full
  diagnostic buffer still permits a small, redacted failure outcome.

Where an existing deployment actually promises a shared ceiling, conserve
the outstanding claims across a cutover, drain them, or explicitly retire
the promise. A caller-held old value may still occupy its last unit.
[Current work vector](../foundation/src/budget.rs) · [Capacity work package](../docs/work-packages/WP-000-foundation.md) ·
[Earlier resource investigation](0133-resource-management-proposal.md)

## Cloud, gateway and MCU counterexamples

**Cloud.** Millions of named Things can share definitions and demand-driven
clients. Native connection pressure belongs at the client pool. A tenant
can hold thousands of result loans after every socket is free. The loan
owner can enforce a retained-data ceiling through disposal. An application
copy made from a loan belongs to the application. If the operator needs
at most a fixed number of bounded values, the container supplies that
limit. A tenant entitlement spanning independent owners gives a reason
to count their combined usage.

Consider an independent Host MQTT Binding using Eclipse Paho C. Paho can
buffer publications while disconnected, bound the message count and
identify outstanding submissions. A Binding can use that facility directly.
Acceptance into the native queue can precede wire transmission. Once an
authorized submission is irrevocable, keep its original evidence through
completion or an uncertain effect. Closing the Thing cannot retract that
submission. A mapping that must still fence or reauthorize a later send
needs a controllable handoff, a different SDK configuration, or a narrower
claim. Adding an Engine send queue cannot confer that authority.
[Paho offline publishing](https://eclipse-paho.github.io/paho.mqtt.c/MQTTAsync/html/offline_publish.html) ·
[Paho queue options](https://eclipse-paho.github.io/paho.mqtt.c/MQTTAsync/html/struct_m_q_t_t_async__create_options.html)

**Gateway.** Two Servients can share a listener or client. Let a published
pressure handler hold the only exchange slot until its mandatory child
returns. Queuing the child for that slot can never complete the forward.
Release the parent turn while retaining its reply and use a compatible
child facility, or rule out this assignment for an advertised forwarding
service. A child refused under independent pressure can settle the parent
with its mapped failure. A parent timeout leaves an accepted child to settle
and retire under its own authority. A session-wide SDK close to withdraw
one Thing would also tear down a sibling. A logical membership, or separate
native facilities where isolation requires them, is necessary even with
a mature stack. [Composed work](../docs/spec/runtime-safety.md#original-effects-and-composed-work) ·
[Original HTTP ingress across replacement](../protocol-bindings/protocols/http/tests/composed_thing/shared_listener.rs#L472)

**MCU.** A separately authored MQTT Binding could use Zephyr's client with
caller-supplied receive and transmit buffers and periodic `mqtt_input` and
`mqtt_live` calls. It can bound actual frames and drive work on the board's
schedule. A board receiving an alarm into storage reusable on callback
return must finish a synchronous handoff, obtain a valid loan, or copy into
bounded owned storage before offering a value the application can hold.
If none works, it must decline that promised handoff. Dropping a sample
under pressure is valid only for a delivery contract that permits loss.
An exclusive Event reply already consumed still needs its mapped
disposition, even when no recipient will take the value. A packet
acknowledgement alone cannot supply it.
Hard total RAM or deadline claims would also need the board, stack and
driver assumptions. [Zephyr MQTT client example](https://github.com/zephyrproject-rtos/zephyr/blob/v4.2.0/doc/connectivity/networking/api/mqtt.rst) ·
[Notification handoff](../docs/spec/interaction-core.md#occurrence-handoff)

A board Binding could support a simple mapped alarm and omit a mapping
with a required `dataResponse`. A cloud Binding for the same protocol
could support both. Each deployment can select its implementation. For an
individual TD requiring that reply, the board needs another complete
compatible realization or must refuse the Thing. Two same-protocol
implementations on one Host can also be legitimate alternatives. A pin
or deterministic deployment preference can choose between eligible
implementations of the same convention. A wire ambiguity or incompatible
continuation still prevents that assignment. The common contract covers
the semantics each deployment offers. It requires neither identical
capability sets nor a common allocator, executor, SDK or Binding binary.
Paho and Zephyr illustrate native interfaces. ClinkZ's MQTT successor still
requires broker and independent-peer qualification. [Third-party Binding contract](../docs/spec/binding-spi.md#composing-a-third-party-binding) ·
[Same-protocol control selection](../tools/architecture-fixtures/open-consumer/tests/support/action_selection.rs#L826) ·
[MQTT qualification scope](../docs/work-packages/WP-600-protocol-bindings.md#mqtt-withdrawal-and-sdk-qualification)

### What the existing implementations demonstrate

In the Host HTTP fixture a retained result survives while a sibling starts
on the released native lane. Disposing of the old result cannot release the
sibling's exchange. In the caller-owned UDP fixture the peer is already
released, yet a second Read into the *same result cell* refuses until the
first result is dropped. Each is correct about the resource it actually
holds. On shared HTTP ingress a partial request captured before route
replacement cannot invoke either the successor or the retired behavior,
while a different route continues to reply. Peer responses, result-cell
reuse and handler call counts distinguish those lifetimes. The Host
fixtures also check their existing accounts.
[Host native occupancy](../protocol-bindings/protocols/http/tests/support/native_occupancy.rs#L4) ·
[Caller-owned result cell](../tools/architecture-fixtures/constrained-consumer/src/tests.rs#L675) ·
[Shared listener across replacement](../protocol-bindings/protocols/http/tests/composed_thing/shared_listener.rs#L472)

For two proposed MQTT Bindings the discriminating case would be to hold
an alarm value across the next native receive, withdraw one logical
subscriber while a sibling continues, and deliver a late completion after
replacement. Each Binding would need original attribution, an honest
disposition of any exclusive reply and evidence of its own last release.
One could supply an SDK loan and the other a bounded copy. A Binding that
can offer only synchronous consumption must qualify that narrower capability.
[Notification qualification cases](../docs/work-packages/WP-600-protocol-bindings.md#mqtt-withdrawal-and-sdk-qualification)

## What admission has to establish

**Ordinary Consumer admission.** Acquire the registration and its actual
backing. Establish the complete interface of the effective individual
TD, including every named and root operation, data direction and permitted
response, security requirements and legal later choices on the same job or
subscription. Select compatible Forms, qualify actual implementation,
instance operands and facilities, and establish how each obligation can
settle and retire. A missing alarm receiver or an incompatible Invoke/Cancel
token disqualifies the assignment. Bounded inspection can report partial
support. Only a complete assignment yields a managed Thing.
[Preparation](../docs/spec/planning.md#the-contract-of-ordinary-consumption) ·
[Original Action controls](../docs/spec/interaction-core.md#actions)

A Binding can establish suitability by construction, by checking its private
limits against the actual operands, or through a compatible facility that
can acquire a request on demand. The integrated coordinator can act on a
known hard limit while a legal fallback is still available. A strict pin
must succeed as specified. The source-free worker checks remaining conditions
and returns the intact assignment on refusal. Exhausting search before
semantic coverage or ownership is known is an inconclusive assessment.
An unknown quantitative peak alone leaves an otherwise supported assignment
eligible under the proposed ordinary contract. Transient pool pressure and
live permission have their own outcomes at use.
[Independent preparation and selection](../docs/spec/planning.md#independent-preparation-and-execution)

**Ordinary Producer admission.** Back the candidate and its actual local
publication. Stage native acquisition with ingress closed and rollback
available before each step. Commit only with the final public facts,
membership, behavior, expected incumbent, readiness and support for every
advertised alternative together. Order capability change against commit,
including rechecks after callbacks. A failed coexisting replacement
returns protected inputs and preserves the incumbent. Registering a ready
route need not set aside reply space for every hypothetical inbound caller.
[Producer publication](../docs/spec/runtime-safety.md#producer-publication)

### When the Engine accepts an interaction

Acceptance begins when an owner undertakes to return a disposition for
this interaction. A queue can make that commitment before it dispatches
the call. Before acceptance a refusal returns the intact offer, input,
deadline and unused reply or control. Consuming a one-pass input, retaining
an exclusive reply or allowing application behavior to run already requires
an accountable owner, even if the SDK reports an error before sending any
bytes. At acceptance secure the original identity and rights, input or
loan, usable backing for the promised value or reply, its handoff, a
bounded failure outcome and runnable local retirement. A native request
context may supply all of these. An error cell alone cannot deliver a
promised value. [Handoff](../docs/spec/foundation.md) ·
[Delivery and native custody](../docs/spec/binding-spi.md#producer-matching-and-custody)

For a continuing Action, preserve a legal subsequent Query or Cancel on
the original job, including while earlier controls retire. Each new
control has its own acceptance and can meet independent contention. For a
Notification, ready a required callback before setup escapes. Transfer a
demanded occurrence with its original reciprocal right. Keep an isolated
required-reply failure with that item while a still-valid subscription
and its siblings continue. For a group or multi-facility emission, retain
actual member, delivery and partial-effect evidence. Retrying a refused
path cannot duplicate a completed Event.

Check current permission and the deadline before entering behavior, at the
last reversible handoff for each new effect, and before disclosure.
Preserve the first local cause, late evidence and
effect uncertainty. An oversized reply discovered after a Write can leave a
remote effect. Local stop or timeout fences future work under the original
authority. The Binding keeps the native right until quiescence or
acknowledged transfer, even when permission is withdrawn or new admissions
are full. Disposal of a separately held result has its own release point.
[Settlement and late results](../docs/spec/runtime-safety.md#cancellation-and-late-results) ·
[Required-reply retirement fixture](../servient/finite/tests/notification.rs#L2874)

### Counterexamples to an ordinary capacity promise

With 100 illustrative units in one shared allocator, let durable Things
and workers hold 95 and an incumbent Read require four more at its peak.
A new Thing retains two units and its own smallest call needs one. It
fits, yet only three units remain for the incumbent after every active
exchange drains. More durable growth can prevent even the one-unit start.
A proof at registration expires with a material change. Preserving an
idle floor would require an owner able to protect capacity against later
allocations, grow supply, or requalify or withdraw affected commitments.
One shared floor can serve many Things. A protected idle start still gives
a particular caller no right to win a race for the last unit. Under the
ordinary proposal pressure can persist indefinitely. A changed codec,
route or control contract does require requalification or fencing for
affected new uses. Heap occupancy alone calls for an outcome at the owner
enforcing the limit. [Earlier fleet analysis](https://github.com/yushun1990/clinkz-wot/blob/7afc0382452ccc605ca7d9993d57d94b2757112b/workspace/0135-engine-resource-ownership-capacity-admission.md#what-a-growing-fleet-would-have-to-preserve)

A fixed 64-byte target with a 23-byte literal prefix cannot accept a
required component whose every legal encoding adds at least 42 bytes.
Reject that known contradiction. An integer decoder confined to `i64`
also cannot cover an unrestricted integer role. In another case a sizing
routine rejected a legal 4,096-byte object because it missed the accepted
encoding `1e18`. A failed witness does not establish that every encoding
fails. A whole-path certificate would have to reconcile the same legal
operands, URI escaping, header framing, encoding, backing and control
schedule at all owners. Moving those calculations into each compiler would
preserve that cost. If later evidence establishes a fixed incompatibility
for an entire required branch, fence that assignment for new use pending
correction. One oversized value or a busy SDK cannot establish that.
[URI target counterexample](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890311) ·
[UDP decoder](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4797122896) ·
[Valid encoding refused by sizing](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890313)

## Alternative admission contracts

| Contract | What the caller gains | Cost, limit or counterexample |
| --- | --- | --- |
| Require positive end-to-end feasibility at admission | Within stated idle conditions at commit, each branch has at least one locally fitting execution. Useful when commissioning firmware with stable memory and native facilities. | Even a correct existential witness says little about the caller's particular value or tomorrow's fleet. Independent Bindings must establish joint fit or decline workloads they could serve. One oversize example can falsely exclude a usable Form. |
| Maintain that feasibility for every registered Thing | While the registration and conditions hold, draining independent work leaves a possible start for each promised branch. | Later Thing admissions, SDK allocations and configuration changes must respect the incumbent floor. A pool sized for a single idle call still allows a competing caller to take it first. |
| **Require complete semantic, implementation and structural qualification. Reject known deterministic incompatibilities.** | Every described choice has an assigned implementation, including later controls. A third-party Binding can supply a behavioral contract for refusal, custody and release while keeping its allocator private. | An unrecognized fit problem may first appear at execution. An otherwise qualified Thing may never serve a call under sustained pressure. A device whose commissioning contract requires evidence that its command fits needs the stronger qualification. |
| Add an explicit deployment feasibility or availability commitment | A fixed image can certify a request envelope at idle. A deployed service can separately promise one eligible tenant Read up to a stated size even while other tenants saturate it. Both use the ordinary semantic and lifecycle checks. | Name the operations, sizes, concurrency, workload, suppliers, validity and release or requalification conditions. Protected capacity can sit idle. Reserving a Servient record cannot secure the last exchange in a shared SDK. Decline the stronger promise when any required supplier cannot honor it. |
| Register a TD and discover support on first use | Cheap registration, even before any execution implementation is assigned. | A pressure Read can work while an alarm lacks a receiver, a permitted reply lacks a decoder, or Query consumes the only continuation for Cancel. Inspection can serve cataloguing. Exposing this as an ordinary Thing would undo the complete-interface decision. |

Both an ordinary application and a tenant with reserved capacity can
supply a TD and deployment once and choose an operation later. The party
offering the extra commitment supplies the resource model. A third-party
Binding can keep wire encoding and allocation policy private.

## Recommendation and Owner decision

Keep the shared architecture small. TD and Preparation own the work to
understand the interface. Servient owns registrations and the original
obligations it accepts. The Binding translates communication facts and
keeps custody of the native work and adapter state it actually takes on.
The SDK, platform and application each enforce the resources they supply.
A shared listener and a retained reply can require coordination even in
this design. It is the particular membership, reply or shared quota
that needs an owner. Independent ledgers for all four layers add no
guarantee.

I recommend qualifying the complete interface and its lifecycles against
the assigned implementation and facilities, and rejecting known
deterministic incompatibilities at ordinary Thing admission. A private
resource assessment is legitimate wherever it helps an owner decide what
it can support. A deployment can separately choose a verified idle
envelope or provision availability under load. The Owner trade-off is
whether an otherwise fully supported Thing may meet a capacity failure on
its first use, including a permanent sizing problem discovered after a
remote effect. A firmware commissioning contract that excludes that outcome
must name the required range of commands and responses. A cloud tenant
entitled to start a call during saturation must also name its competing
workload and secure real supply. Neither contract entails successful peer
behavior.

These are proposed changes to ordinary admission. Master currently requires
a feasible local path in `PREP-ADMIT-001`, `RES-OWNER-001` and the idle
forwarding provision. An Owner decision to change that contract would
also require aligning the actual-worker, selection and deferred-construction
rules and their evidence. Complete Producer coverage, effect authority,
backed handoff, settlement and retirement remain requirements for every
deployment offering the interaction. PR #343 stays suspended.
[Active authority](../docs/spec/authority.toml) · [Architecture change control](../ARCHITECTURE_GOVERNANCE.md#architecture-change-control)

## What the PR #343 findings establish

These are reported observations at the review revisions linked below. Later
repairs narrow some findings. The underlying resource questions survive
those repairs.

| Reported finding | Architectural significance |
| --- | --- |
| A one-Property Read retained 128 cleanup units and a 65,536-byte allowance for report rows. At 129 Forms, unused fallback rows could block coverage. A stage reserved the entire 8 MiB scratch allowance before requesting more from the same pool. | Waste and false refusal from coupling inspection and capacity estimates to ordinary coverage. Bound actual selected output, live stage overlap and inspection separately. These cases were present in the base path and became prerequisites for the ordinary façade. [Initial resource review](https://github.com/yushun1990/clinkz-wot/pull/343#pullrequestreview-6186648767) · [Verified sizing repair](https://github.com/yushun1990/clinkz-wot/pull/343#pullrequestreview-6200342566) |
| Identical advertised capacity could be enforced by different configurations. Form vectors, call tables and key snapshots exceeded advertised contiguous limits. Delegated scratch escaped a per-operation total. A cloned static definition outlived its debit. | Real violations of the specific limits offered. Generic charging makes enforcement depend on every allocation and last reference being discovered by an outside ledger. An owner can enforce a narrower real limit directly. Shared limits that deployments still offer must hold across clones, callbacks and migration. [Capacity ownership](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4798010620) · [Allocation and scratch](https://github.com/yushun1990/clinkz-wot/pull/343#pullrequestreview-6190080147) · [Definition lifetime](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4808930830) |
| A zero association call quota, two cleanup units held by the admitted Thing, and later a Host retaining an unused UDP worker could each make the first Read impossible. At the pinned head the two-worker case needed 117,361 accounted bytes under a 100,000-byte limit. | The idle-fit conclusion was wrong under the contract being tested. The zero quota directly disqualifies a path that requires a unit. Extending a positive certificate to cover an installed sibling worker requires knowledge of shared backing and its lifetime. The proposed ordinary contract enforces the actual cap and acts on known contradictions. A deployment claiming idle fit still owes the combined qualification. [Zero worker quota](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624864) · [Cleanup coexistence](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4808930816) · [Installed workers](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890306) |
| A required operand changed call backing. A `minLength` Write and a required URI expansion exceeded their fixed limits. A legal JSON integer beyond `i64` and an exponent encoding were rejected by the minimum-size calculation. | Honor an established lower bound that exceeds the actual native cap. Distinguish it from a size estimate that excludes a valid encoding, and from the earlier UDP decoder that genuinely lost part of the integer domain. The last case still requires rejection for incomplete semantic support. [Variable backing](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624871) · [Mandatory body](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4808930821) · [URI expansion](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890311) · [JSON encodings](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890313) · [UDP codec](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4797122896) |
| The first HTTP Form had a permitted success whose smallest body exceeded the actual limit. A pinned fallback performed a real Read. Separately, sequential checks of alternating worker availability let a replacement fence its incumbent. | Apply a known hard limit while alternatives remain available. Order changes to required capabilities against the replacement commit and preserve the incumbent on refusal. Sampling transient availability on several workers cannot establish a common interval of readiness. [Form fallback](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890308) · [Dependency race](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4808930825) |
| Late allocation failure lost installed entries, then reentrant close could panic when recovery needed another allocation. Public reconstruction could splice a partial interface under another identity. | These are independent custody and coverage defects. Keep the complete declaration and original backing intact until commit. Return it directly under refusal, including when allocation fails and a callback closes the destination. [Lost input](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4797122916) · [Rollback allocation](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624879) · [Coverage](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624858) |
| Preference ranking and reentrant listing exceeded the intended work bound. A sibling's arena limit was reported as absence or unsupported meaning. Public work vectors and bank queries exposed irrelevant dimensions, including a static-entry cutoff derived from all resource kinds. | Bound the actual traversal, preference input and relevant delegates, and report limits where they occur. A global vector or array-shaped public accounting API couples callers to unrelated work and still misses uncharged callbacks or iteration. [Preference work](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624942) · [Reentrant listing](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4800624932) · [Sibling limit](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4808930837) · [Public accounting](https://github.com/yushun1990/clinkz-wot/pull/343#discussion_r4810890316) |

## Evaluate the proposed Planning requirements

| Addition proposed in PR #343 | Disposition under the recommended contract |
| --- | --- |
| Actual codec and native worker support a legal representation of each used finite body role. | Require positive directional support and application presentation for every permitted branch. Apply any established contradiction between schema, codec and mandatory envelope. An owner may use a fitting witness or a native constructor where it helps. Only the stronger capacity claim requires evidence of joint fit. |
| The smallest qualified request plus backing fits alongside unavoidable retained backing at every supplying pool. Independently releasable work may contend. | Withdraw the whole-Thing proof obligation from ordinary admission. Enforce concrete caps at the owners that grow. Secure rollback for registration and the actual overlap needed for accepted work. A deployment promising a floor must cover its participating pools and changes in retained backing. |
| Publication coherently observes the complete assigned dependency set, including transient service availability. An inconsistent candidate cannot displace a live incumbent. | Hold the checked capabilities, operands and required local readiness valid through commit. Preserve a coexisting incumbent if the candidate fails. Short-lived occupancy, peer reachability and live permission have their own outcomes at use. |

The `WP-200` addition couples a usable seal and separate inspection to a
finite Preparation bank covering scratch and work. Keep the complete
source-free handoff and independent inspection capacity. Bound live
simultaneous scratch and cumulative delegated work at their owner. Remove
the commitment to a bank. [PR Planning diff](https://github.com/yushun1990/clinkz-wot/pull/343/files#diff-aa5204451c45d38aa9af222a8197ce9f8ecf51deeb3bb94f820db0c8fc685e6f) ·
[Pinned Planning text](https://github.com/yushun1990/clinkz-wot/blob/d731898f291954633e0cd2e4e619a6e01ef8ecaf/docs/spec/planning.md) ·
[Dependency check](https://github.com/yushun1990/clinkz-wot/blob/d731898f291954633e0cd2e4e619a6e01ef8ecaf/core/src/consumer/finite.rs#L507-L526) ·
[Pinned work package](https://github.com/yushun1990/clinkz-wot/blob/d731898f291954633e0cd2e4e619a6e01ef8ecaf/docs/work-packages/WP-200-planning.md)
