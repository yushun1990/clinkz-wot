# WoT Engine product API and application composition

**DISCUSSING.** How should [independently configured Bindings](#composing-independently-configured-bindings)
work together, and what should the application supply? How should a caller
receive a checked setup value before the first Event? How should a failed
reply report whether the original subscription and control remain usable?
The sketches illustrate possible interfaces. They do not freeze signatures
or require a common runtime.

[Complete admission](../docs/spec/planning.md), [scoped management](../docs/spec/runtime-safety.md#scoped-thing-addressing)
and [original work](../docs/spec/interaction-core.md#original-work) are settled.
[ADR-0028](../docs/ADRs/0028-capability-oriented-engine-composition.org)
also settled Event submission per distinct facility and the separate handoff
of late replies to captured behavior. The [roadmap](../PLAN.md) calls for
defining each application call and outcome with its capability.

The [Host example](../protocol-bindings/protocols/http/examples/read_property.rs)
configures HTTP once and recovers a consumed Thing by name. The
[mixed fixture at `6f55609d`](https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/support/host_action.rs)
adds a downstream UDP Action to an HTTP Read on one registration. It uses
bounded integer input and output, one Action provider, one Form per
operation and fixed explicit Query and Cancel with overlap. [Broader
coverage](https://github.com/yushun1990/clinkz-wot/issues/293) still needs
its own evidence, including further result types, control conventions
and root operations. A serial assignment must demonstrate its own progress.

## Construct a Servient and use a Thing

```rust
let site = Servient::new().with_binding(Http::client())?;
let pump = site.consume(&pump_td).await?;
let pressure = pump.read_property("pressure").await?;
display(pressure);
```

Here `pump_td` is an individual Thing Description (TD) whose HTTP Forms use fixed
addresses and `nosec` on a locally permitted instrument. `consume` also accepts a source
carrying an applicable document URI, including one obtained by Discovery.
`Http::client()` selects the Binding's own client settings and finite defaults. It can
create and reuse connections itself. The next `site.consume`
uses the same configuration.

### Composing independently configured Bindings

In the proposed product API, an application could configure HTTP and a
fieldbus once, then consume a Thing and use its operations by name.

```rust
let site = Servient::new()
    .with_binding(Http::client().trust_roots(site_ca).credentials(device_keys))?
    .with_binding(PlantBus::client(bus_address))?;
```

In this sketch, `new` creates the owning scopes. Each `with_binding` call
can reject an invalid configuration or offer a provider for selection.
[Joint qualification](../docs/spec/planning.md#independent-preparation-and-execution)
is a separate obligation. Before committing the Thing, the party composing
the actual facilities must establish that loans, control operations and
progress remain compatible across their overlapping lifetimes.

**What #350 demonstrates.** For HTTP Read and UDP Action, the
[deployment assembler](https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/support/host_action.rs#L46-L53)
also calls `with_pair::<HttpReadProgram, Program>(http_jobs)`. This names
both concrete program types and supplies a check on their actual workers.
[ConsumerWorkers](https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/core/src/host_consumer.rs#L214-L259)
stores one `MixedPair`. A second pairing replaces the first.
[Installation](https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/servient/finite/src/host_consumer.rs#L440-L451)
checks every selected Read against each Action. Two distinct Read program
types therefore cannot both qualify alongside the same Action through this
mechanism. The [negative fixture](https://github.com/yushun1990/clinkz-wot/blob/6f55609d6acd366cf4eed44c2e0ea68ba103d497/tools/architecture-fixtures/open-consumer/tests/support/host_action.rs#L1010-L1047)
rejects a missing check, a mismatched pair and a Read loan sharing the
storage needed for Cancel, all before interaction.

[ADR-0029](../docs/ADRs/0029-application-trust-and-interaction-lifetimes.org)
retires the general pairing requirement. The remaining API question is how
to supply an actual shared dependency when one exists. Which choices should
the application make and which can its deployment establish directly?

A configured Binding serves multiple compatible registrations
within its actual limits. Adding a provider can affect future selection without
retargeting committed work. A client-only console need never open a listener. An HTTP
Binding can acquire its own I/O and timer support, or a deployment can supply a compatible client
or router it already runs. A Binding that needs a live broker session may offer its own
connection operation. `expose` waits for the specific routes needed by that Thing.

The component promising async progress must have a driven facility when the assignment
is admitted and keep that undertaking valid. A readiness event must wake a parked Read
even without a deadline. A promise to notify the caller of timeout under silence also
needs a wake or a driven check against the supplied deadline. A Host caller can
await the Read on its executor. A direct board Read can finish in the calling
turn. [Progress and environments](../docs/spec/runtime-safety.md#concurrency-and-execution-environments)

### What `consume` promises

The Servient publishes a `ConsumedThing` only when the deployment can realize the
complete individual. TD processing resolves scope, defaults, base, variables, security
and response descriptions. Preparation establishes coverage for each named and root
operation, its data directions, application-usable outcomes and legal follow-ups. A
Consumer can select a usable alternative Form. Query and Cancel promised for an Invoke
must work on **the same invocation**. Event setup, delivery, reply and termination must
work together. Check the actual worker, codecs, security mechanisms and progress before
committing the name. A tied required choice, missing decoder or known hard bound
excluding every legal value yields a located refusal. Optional inspection can report
partial coverage on its own budget. Ordinary admission can succeed with zero report
storage. [Complete admission and selection](../docs/spec/planning.md)

The review exercised the cost of that promise. A pressure-only TD returned `41` on one
GET. Adding an unsupported calibration Action to the vendor TD caused refusal before any
GET. A separately authored pressure-monitor TD for the same endpoint again returned
`41`. A dashboard with just that vendor TD and Read Binding must report the refusal. It
can use a compatible Binding or a trusted, complete smaller individual that preserves
Form meaning, security and provenance. Dropping a member from a description cannot
narrow a native `writeallproperties` effect. A fully admitted pump can still restrict a
particular user to Reads. A busy lane, sleeping peer or expired credential can prevent
even the first Read. Loss of structural support fences the affected assignment for new
use until requalification. The WoT Scripting API Group Note illustrates these interaction
verbs. Whole-interface preflight is ClinkZ's product commitment. [Review experiment](https://github.com/yushun1990/clinkz-wot/pull/348#pullrequestreview-6235901508) · [ADR-0026](../docs/ADRs/0026-complete-interface-admission.org) · [Scripting API Group Note](https://www.w3.org/TR/2023/NOTE-wot-scripting-api-20231003/)

### Find, replace and remove the registration

```rust
let key = pump.key().to_owned();
drop(pump);
let names = site.consumed().list()?;
let old = site.consumed().get(&key)?;
let held_value = old.read_property("pressure").await?;

let (new, displaced) = site.consumed().replace_if_current(&old, &updated_td).await?;
drop(old);
drop(held_value);
displaced.drained().await?;
let removed = site.consumed().remove_if_current(&new)?;
drop(new);
removed.drained().await?;
```

`get` returns a view of the current entry or a lookup failure. The supervisor can give
an application a Thing view while retaining the management methods. Listing and lookup
respect the visible scope. Dropping every view leaves the registration findable. An
identified Thing uses its public TD ID. For an anonymous unit, `consume_as("inlet", &td)`
uses a local provisioning alias, or `consume` returns an allocated key recoverable by
listing. Restart recovery requires persisted provisioning. Consumed and exposed scopes
can each contain the same ID.

Ordinary registration requires a vacant key. By-name `replace` and `remove` address the
current entry. The `if_current` forms carry the expected admission in the view and
refuse a race with another manager. Qualify the candidate privately, pin or recheck its
dependencies after callbacks, and compare the expected entry at one local commit. A
successful replacement switches the name and fences old views for new work. A failed
candidate releases its acquisitions and returns protected inputs as their loans end. A
coexisting incumbent keeps serving. Replacing an ID-addressed Thing requires the same
ID. A different Thing can be admitted under its own ID. An exclusive Producer route may
require authorized withdrawal and a service gap. Continuous replacement requires actual
overlap or a qualified handoff.

`remove` fences new use at commit. The retirement receipt observes the original
participation, accepted work and loans through release or acknowledged
transfer. A [detached snapshot](../docs/spec/foundation.md#detached-outcomes) can
remain in use after drain. Late replies stay with their original call. Shared
facilities can keep serving siblings. A scanner can inspect without registering, or
explicitly remove each registration it creates. A scope owner can shut down its own
registrations and observe their drain. Dropping a waiter, view or supervisor leaves
accepted disposal with a live owner. Local withdrawal alone supplies no evidence of
remote cancellation. [Scoped management and original work](../docs/spec/runtime-safety.md) · [Native retirement](../docs/spec/binding-spi.md#physical-retirement)

## Interact through a consumed Thing

The following examples use an admitted pump. The TD determines which operations, inputs,
outputs and controls apply. The caller can use the same verbs when the selected Form is
implemented by another Binding.

| What the caller holds | What dropping it releases |
| --- | --- |
| `ConsumedThing` from `consume`, or `ExposedThing` from `expose` | That view. The supervisor can recover the registration by name and explicitly withdraw it. |
| A checked value or item loan | Its backing when the last permitted use ends. A caller may hold it after the exchange or Thing was removed. |
| An invocation, observation, subscription or occurrence | The caller's interest in that original work. Any accepted control, outstanding reply or acquired native resource still needs settlement. |
| A retirement receipt from removal or replacement | The caller's ability to observe drain through that receipt. Cleanup continues under the facility's drive contract. |

### Named and root Properties

```rust
let pressure = pump.read_property("pressure").await?;
pump.write_property("setpoint", 42).await?;
let pair = pump.read_multiple_properties(&["pressure", "setpoint"]).await?;
let all_readable = pump.read_all_properties().await?;
let changed = pump.write_multiple_properties(&[("setpoint", 43)]).await?;
let settings = [("setpoint", 43), ("deadband", 2)];
match pump.write_all_properties(&settings).await {
    Ok(outcome) => record_group_write(outcome),
    Err(failure) => {
        record_effect(failure.effect(), failure.response_branch());
        return Err(failure.into());
    }
}
```

Here `setpoint` and `deadband` are the full writable set. Each root verb needs its own
described root operation. Validate the selected members and their individual data and
permissions. Preserve the group's actual membership, any per-member outcome, and only
the atomicity established by the mapping. A loop over named Writes could act on the
first member before discovering a problem with the second. For a templated Property,
`read_property_with("linePressure", options)` can accept its declared URI variables and
an optional deadline. The same call options fit other verbs that use them. The Binding
expands the target and confines or rechecks the exact destination before use. [Described collections](../docs/spec/interaction-core.md#described-collections) · [TD 1.1 Thing-level Forms](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#form-top-level)

The Property future resolves to a `Result`. A successful Read carries a checked whole
value, a successful Write its disposition, and `?` propagates a structured failure.
A value may be typed data or bytes with their actual media type. Absent
data, a present null and an empty binary body have different meanings. A loan protects
the data for the lifetime promised to its caller. The owner grows backing on demand
within its limit. If a recognized failure response arrives and body allocation then
fails, retain the mapped branch, first local cause, known or uncertain effects and any
continuing right on the original call. A recognized success still requires a usable
value before reporting whole-value success. Disclose evidence only to its permitted
recipient. Replaying a Write on timeout could duplicate an effect. [Data and outcomes](../docs/spec/interaction-core.md#error-and-retry-contract)

### Immediate, acknowledged and continuing Actions

```rust
for name in ["selfTest", "signal", "calibrate"] {
    match pump.invoke_action(name, None).await? {
        Invocation::Completed(output) => display_result(output),
        Invocation::Acknowledged(receipt) => record_acceptance(receipt),
        Invocation::Continuing(job) => {
            let status = job.query().await?;
            if status.is_pending() && operator_requested_stop() {
                record_cancel_receipt(job.cancel().await?);
            }
        }
    }
}
let statuses = pump.query_all_actions().await?;
```

These three Actions take no input. `Completed` carries the declared final output, if
any. `Acknowledged` carries the evidence of acceptance the peer supplied. Here the
continuing calibration offers Query and Cancel. Other mappings can offer fewer controls
or establish one only on a particular reply. The returned job identifies those choices,
the original invocation and its receipt. A root status Form can report multiple jobs for
one Action. Seeing an entry in that result confers no control over it.

Each control has its own outcome, deadline and retirement. A failed Query leaves a
still-authorized pending job usable. Query and Cancel can borrow the job independently
where the facility supports overlap. A serial assignment must still service every
promised choice. Check current job state, original correlation and the actual destination
again at the last reversible send. A Cancel acknowledgement and confirmed remote
cancellation are distinguishable. Buffered terminal evidence may still be readable after
send permission expires if disclosure is permitted. [Action lifecycle](../docs/spec/interaction-core.md#actions)

### Property observations and Event subscriptions

```rust
let changes = pump.observe_property("pressure").await?;
if let Some(change) = changes.next().await? {
    display(change.value());
}
changes.stop_local();
let observation_end = changes.unobserve().await?;

let alarms = pump.subscribe_event("alarm", Some(filter)).await?;
if let Some(occurrence) = alarms.next().await? {
    display(occurrence.data());
    occurrence.respond(acknowledgement).await?;
}
alarms.stop_local();
let remote_end = alarms.unsubscribe(Some(cancel_data)).await?;
```

A successful setup has positive mapped evidence. If the TD and convention
promise an application value such as a granted interval, the caller receives
the checked value on that setup even if no Event arrives. An identifier used
only to unsubscribe can stay private to the Binding.

Host `next(&self)` demands one update or occurrence and yields
`Result<Option<Item>, ReceiveError>`. `Ok(None)` ends delivery. A
known gap is reported before the next affected item. The example propagates errors. A
caller may demand the next item after an isolated rejection if framing,
attribution and continuing authority hold. Two identical Event payloads can require two
different replies. Subscription data, occurrence data, `dataResponse` and cancellation
data each follow their own declared schema. Only the handed-off occurrence can answer
its original reply. An unaccepted response returns protected input and leaves the unused
opportunity with its owner. An accepted response retains its backing through last native use.

In this Host API the poll returning `Ready(Ok(Some(item)))` transfers the item and its
exclusive reply to the caller. Suppose the webhook wakes a pending `next` and the
caller drops the future before polling again. A retaining Binding can offer that same
unclaimed occurrence to the next demand. If its buffering policy discarded or refused
the item, the next demand sees any attributable gap or rejection and can continue. A
native receiver that acquired the exclusive reply earlier owns its disposition through
answer, refusal or retirement, even when nobody takes the item. Dropping an item already
handed to the application settles or disposes of its unused right under the mapping.
Neither race can deliver an exclusive right twice or impede an independent subscription.

`stop_local` immediately fences local
disclosure and works after revocation. `unobserve` and `unsubscribe` request the mapped
remote control on the original registration where offered, including after local stop in
these examples. Pre-dispatch refusal leaves an otherwise usable control intact. Submission,
peer acceptance, confirmed removal and uncertain remote effect have different outcomes.
A pending receive must allow local stop and remote control to progress. A Binding owns
its native buffering, overflow and loss reporting. An offered webhook must have a ready
callback receiver before the registration request escapes. A WoT Consumer can therefore
receive native requests. Root `observe_all_properties` and `subscribe_all_events` return
conversations with the same demand and stop operations, attributed to each actual member
and its original reply. [Notification conversations](../docs/spec/interaction-core.md#notification-conversations) · [Binding handoff](../docs/spec/binding-spi.md#notification-reception-and-control)

## Expose a Thing and supply its behavior

```rust
let site = Servient::new().with_binding(Http::server(listen_address))?;
let behavior = Behavior::new()
    .on_read("temperature", probe::temperature)
    .on_write("limit", controller::set_limit)
    .on_invoke("selfTest", || controller::self_test().map(ProducerAction::completed))
    .on_invoke("signal", || controller::enqueue_signal().map(ProducerAction::acknowledged))
    .on_invoke("calibrate", || {
        let run = controller::begin_calibration()?;
        Ok(ProducerAction::continuing(
            run,
            |original| Ok(match original.state()? {
                MotorState::Measuring => JobStatus::pending(),
                MotorState::Calibrated(offset) => JobStatus::completed(offset),
                MotorState::Stopped => JobStatus::cancelled(),
                MotorState::Failed(cause) => JobStatus::failed(cause),
            }),
            |original| Ok(match original.try_stop()? {
                StopRequest::Queued => CancelOutcome::acknowledged(),
                StopRequest::TooLate => CancelOutcome::refused(),
            }),
        ))
    });
let unit = site.expose(&controller_description, behavior).await?;

unit.property_changed("temperature", new_sample).await?;
unit.emit_event("overheat", alarm).await?;
let public_td = site.exposed().get(unit.key())?.describe().await?;
```

The application supplies domain state and functions. This individual declares an
observable temperature, a write-only limit, three Actions and a one-way overheat Event.
The self-test returns its final result. The signal's queue receipt records acceptance.
A checked handler receives input validated for its direction and instance. It can
return a value, fail or suspend. A described group Write needs behavior or a native
operation that can honor and report the actual group effect.

For calibration, the Servient secures the initiating reply, original correlation and
capacity for the promised controls before starting the motor. The returned application
work owns that run. A Query calls its status function. A Cancel calls its stop function.
Neither starts another calibration.
Two Invokes create two runs. A Query of the second reads its motor state and can
return the calibrated offset. A failure to read that state fails the Query while
leaving the run intact. A Cancel of the first asks that motor run to stop and
reports the queue acknowledgement or refusal. Only observed termination establishes
cancellation. The second run can finish while the first is stopping.

The Binding resolves an incoming control to the original invocation. Servient checks
the caller, operation, job state and member again before handler entry. A lost first
reply leaves the already-started run with its original owner. A duplicate Cancel can
share attributable acknowledgement or receive its own refusal. A late Pending cannot
reopen a completed run. A terminal Query can use the retained result during its
published retention window. Replacement fences new entry into the displaced behavior
and preserves accepted controls, results and retirement on their original run.
The application decides each job's visibility and control access. Local
retirement alone never calls the business stop function.
[Action lifecycle](../docs/spec/interaction-core.md#actions)

An authored TD fixes every outward Form, response, representation, security alternative
and operation the Producer commits to serve. A partial description or Thing Model (TM)
can instead be completed with behavior and Binding-contributed Forms. At `expose`, stage
with dispatch closed, secure rollback before each acquisition, check native collisions,
qualify the actual handlers and establish the public address and security facts. The
private bind address can differ from the public base. One local commit makes the name,
ready routes and captured behavior visible together. A failed candidate invokes no
handler. Report any residual native effect and keep its cleanup owned. `exposed()` has
the same lookup, listing, replacement and removal semantics as `consumed()`.
[Producer coverage](../docs/spec/planning.md#reuse-and-final-producer-coverage) · [Publication](../docs/spec/runtime-safety.md#producer-publication)

A read-only sensor can report a change without a Write. Here the temperature
has one source. If a room variable selects distinct sensors on the same
Property, the Binding can attach each observation to its room's change stream
at setup. `describe` renders authorized metadata and Forms from one
committed exposure. Hosting that TD or publishing it to a
Directory has its own outcome. [TD construction](../docs/spec/td.md#constructing-a-td-on-demand)

### Emit once and read the publication outcome

```rust
let outlet = Servient::new()
    .with_binding(Mqtt::publisher(broker_session))?
    .with_binding(Http::webhooks(listener, callback_client))?;
let alarm = outlet.expose(&alarm_td, Behavior::new()).await?;
match alarm.emit_event("overheat", alarm_sample).await {
    Ok(publication) => log_effects(publication.effects()),
    Err(failure) => {
        log_cause(failure.first_cause());
        log_effects(failure.publication_effects());
    }
}
```

The sample goes once to each distinct applicable committed outward facility. When the
broker Binding establishes that one publish serves two advertised Forms, the exposure
keeps both Forms and sends once. Two different topics on that client get a publish
each. The Binding or SDK owns native distribution, confirmation and retransmission
under the original authority.
It may publish to a broker with zero subscribers. An SDK queue receipt, completed local
publication and confirmed recipient delivery support different claims.

Suppose the broker send stalls. With independent send capacity and usable sample
backing, the webhook peer can receive this alarm while the broker send is still
pending. The ordinary deployment driver serves both. The aggregate result may wait
for the broker. If the webhook refuses before sending, the broker still gets its
attempt in either visit order. If the first handoff withdraws the exposure before
the other is attempted, the result records it as never submitted.
Even if a combined report cannot be allocated, the caller can inspect the original
dispositions, for example by borrowing evidence already held by each owner.
The owners preserve the first cause, pending callbacks and backing through last use.
Reporting or dropping this result sends nothing. While `alarm` is current, a new call
with identical data can reach both facilities again. After replacement, calling
`alarm.emit_event` returns a stale-view error before either facility sees a send.
To emit on the successor, use the view returned by replacement or obtain it with
`outlet.exposed().get(&key)?`. The earlier result and its retirement stay with the
original exposure. [Producer sources and outcomes](../docs/spec/interaction-core.md#producer-sources-and-subscriptions)

### Receive a Consumer's Event response

```rust
let site = Servient::new().with_binding(Http::webhooks(listener, callback_client))?;
let forecast = Behavior::new()
    .on_subscribe("forecast", |preferences| schedules::open(preferences))
    .on_event_response("forecast", |schedule, revision, seconds| {
        schedule.record_interval(revision, seconds)
    })
    .on_unsubscribe("forecast", |schedule, reason| schedule.close(reason));
let station = site.expose(&forecast_td, forecast).await?;
for revision in [41_u64, 42] {
    let publication = station
        .emit_event("forecast", &weather_sample)
        .with_response_context(revision)
        .await?;
    log_effects(publication.effects());
}
```

The selected webhook convention offers a reply. The TD's `dataResponse` describes the
value on that branch. A publish-only facility cannot serve this advertised Form.
Opening the subscription supplies the subscriber's schedule. The application binds its
forecast revision to each emission before sending. Suppose the same subscriber receives
the identical samples, replies `5` to revision 42 first and `60` to revision 41 later.
Both publication results have gone out of scope. With the station still exposed,
the configured Host driver offers each reply even if the application is asleep
waiting for a schedule update. The behavior records `(42, 5)` and `(41, 60)` on
that subscriber's schedule. A caller-driven station gets the same handoff when its
documented driver runs. The revision stays local. The Binding owns the callback
address, native wait, correlation and subscriber records.

The response context is optional for behaviors that only use the checked value. For
the behavior above, a missing revision or unavailable backing for the promised handoff
causes refusal before the affected send. Original work retains the revision through
its last authorized use or disposal. The station keeps its current schedule while
a peer stays silent. A received, permitted empty `204` acknowledges the notification
without changing the schedule. If a required value never arrives, ending that
exchange preserves its applicable failure and any disposition promised to the
original recipient. Null and empty bytes are values when their contracts permit them.

The Binding offers the value on the original handoff. At handler entry Servient
checks the exposure, actual member (including under a root Form), response role,
schema, media and current authority. Only the original schedule may receive
the value. Withdrawal between native receipt and entry fences that update.
A refused offer stays with its owner. An accepted
value or loan retains its backing through last use. Each publication keeps its
original effects. The one-way `overheat` above needs only publication and release.
[Binding return direction](../docs/spec/binding-spi.md#producer-event-responses) · [TD 1.1 webhook](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/#example-70) · [Scripting API Group Note](https://www.w3.org/TR/2023/NOTE-wot-scripting-api-20231003/#the-emitevent-method)

A station can use a Binding with two bounded response slots shared across
exposures and no automatic expiry. Two silent peers can occupy both slots
after local publication. Further sends needing a slot can be refused before
effect. Removing one exposure fences its response handler. Its Binding can
close that exchange and release its slot under local drive while the peer
stays silent and the other exposure keeps serving. Any callback still using
backing must release it or transfer its obligation before reuse. Automatic
recovery while both exposures stay active is a stronger deployment promise.

The sketch records the requested interval as advisory feedback for the
original subscription and forecast. A station that promises each subscriber
its own cadence must arrange that scheduling in the application or selected
Binding and deliver to each due subscription under current authority.

If publication settles within its deadline, a reply can still reach the
schedule later. A deployment promising a cutoff for response
behavior checks it at handler entry, even if the bytes arrived earlier. An application that
also wants to be told when its own wait expires can use its executor's timed
wait. Only a product call promising that notification needs to deliver it
under silence. [TIME-001](../docs/amendments/WP-100-time-domain-v1.md#deadline)

## Discover a Thing or compose a gateway

```rust
let discoverer = Discoverer::http();
let mut entries = discoverer.explore_directory(&directory_url).await?;
while let Some(entry) = entries.next().await? {
    if is_wanted_pump(&entry) {
        let source = entry.individual_td().await?;
        let pump = site.consume(&source).await?;
        display(pump.read_property("pressure").await?);
        break;
    }
}
```

For a known TD URL, `discoverer.fetch_td(&url).await?` supplies the individual directly.
Introduction can yield a location for authorized exploration. A fragment can shortlist a
unit. `individual_td` needs the complete source, resolving an authorized link if needed.
Discovery bounds pages, bytes, navigation and retained results, and can report incomplete
traversal. Carry the applicable document URI, base and provenance of the *individual*.
A Directory page's URL alone cannot resolve a member's relative Form. Dropping the
search retires retrieval work. The consumed registration remains findable. Retrieval
credentials and device credentials have independent audiences. [Discovery flow](../docs/architecture/10-primary-data-flows.md#discovery-and-source-selection) · [WoT Discovery Recommendation](https://www.w3.org/TR/2023/REC-wot-discovery-20231205/#discoverer-process)

A gateway can expose a pressure Read over HTTPS while consuming a pump over a fieldbus.
Here the site's constructor owns a TCP listener with its own backed reply slots and a
dedicated fieldbus controller lane. The two drivers can make progress independently.

```rust
async fn install_pressure_front(
    listener: SiteTlsListener,
    lane: DedicatedBusLane,
    pump_td: &ThingDescription,
    proxy_td: &ThingDescription,
) -> Result<(Servient, ExposedThing), SiteError> {
    let gateway = Servient::new()
        .with_binding(Http::serve_on(listener))?
        .with_binding(PlantBus::client_on(lane).credentials(field_identity()?))?;
    let pump = gateway.consume(pump_td).await?;
    let forwarding = Behavior::new().on_read("pressure", move || {
        let upstream = pump.clone();
        async move {
            let sample = upstream.read_property("pressure").await?;
            public_pressure(sample)
        }
    });
    let front = gateway.expose(proxy_td, forwarding).await?;
    Ok((gateway, front))
}
```

The incoming request matches the original exposed registration. The Servient accepts
its reply obligation and checks the requester before entering the handler. The clone is
a view of the original consumed registration. Its Read uses the gateway's separately
authorized upstream identity. While the handler awaits, release the driving turn and
registry locks. Validate the generated outward value and authorize disclosure to the
original requester. A field timeout can settle the inbound Read with its mapped failure.
A parent timeout leaves an already accepted child on its original owner through retirement.

The closure alone describes an ordinary application workflow and can propagate a child
failure. For a deployment promising a forward, `install_pressure_front` establishes the
pair by construction. The inbound Form uses only the supplied TLS listener. The child
Form uses only the dedicated bus lane. Each original assignment stays pinned for the
lifetime of its participation. Losing either fences new forwards on that pair. Ordinary
`expose` cannot infer this property by inspecting a closure.

Two adapters over the same exclusive cell would strand the child while the parent holds
its reply. Refuse that pairing for promised forwarding. A temporarily busy independent
lane can refuse before sending and the parent can still settle its original reply.
Upstream replacement fences new work on the captured view. A deployment following a
name qualifies the actual replacement with the held reply before queueing the child.
An accepted child and independent siblings keep their own progress. The same handler
works with separate ingress and egress Servients when their supervisors need independent
lifetimes. [Composed work](../docs/spec/runtime-safety.md#original-effects-and-composed-work) · [WoT Architecture 1.1 Recommendation](https://www.w3.org/TR/2023/REC-wot-architecture11-20231205/)

### Where an authorization decision is enforced

| Decision | Responsible participant and observable behavior |
| --- | --- |
| Who can manage or use a Thing? | The application or deployment owns business permissions, trust anchors and access to management methods. In a single-principal process, a privately held manager and a client confined to the allowed operations and destinations can suffice. A tenant service can retain the authenticated requester on its original work and consult its existing authorization service where a live decision is required. |
| Does this interaction meet its TD security requirements? | Preparation establishes support for effective Form security, including conjunctions and permitted alternatives. The Binding and its credential provider implement the selected mechanism, establish transport trust, verify peer evidence and keep private keys at their owner. Invalid credentials on a protected branch cannot fall back to anonymous handling. Even a `nosec` request can be denied before behavior runs. |
| May this particular effect escape? | The Servient gates send or handler entry for the original instance, operation, members and principal. The Binding either confines the effect directly or presents its resolved destination, next hop and credential audience for a decision before the last reversible handoff. A status URL returned by Invoke can point elsewhere. Refusal sends no Query or credential there and preserves the original job. Recheck mutable facts after queueing or callbacks. |
| May this recipient receive the result now? | Check current disclosure authority when handing out pending or cached values, occurrence data, control receipts or a TD. Withhold a restricted delivery if the recipient loses permission. The application decides later redistribution of its own sample. Loss of permission for another send can coexist with permission to see an already retained result. |

A deployment wires only the check it actually needs at these boundaries. An HTTP router
can supply verified identity and an existing site verifier can decide access to a
particular handler. A confined native client can enforce an upstream audience directly.
When a required check cannot be enforced, refuse that assignment or protected handoff.
Form preference and byte limits stay with selection and resource owners. The Engine
requires no generic `Policy`, `Grant`, issuer, permission registry or implicit allow-all
decision. [Interaction security](../docs/spec/interaction-core.md#data-and-security) · [Actual destinations](../docs/spec/binding-spi.md#dynamic-native-destinations)

Two operators can use one registration even when the device requires different
credentials for each. In this console, `device_http` is the configured HTTP Binding's
pool of audience-confined clients. `portal` is the application's authenticated ingress.

```rust
let pump = site.consumed().get(&pump_key)?;
let alice_client = device_http.for_operator(alice.subject(), &device_origin)?;
let bob_client = device_http.for_operator(bob.subject(), &device_origin)?;
let a = portal.device_view(&pump, &alice, alice_client)?;
let b = portal.device_view(&pump, &bob, bob_client)?;
let (alice_outcome, bob_outcome) = futures::join!(
    alice.reply_with(a.read_property("pressure")),
    bob.reply_with(b.read_property("pressure")),
);
```

`device_view` is console code pairing a view of the same registration with the original
authenticated request and its qualified HTTP client. `reply_with` completes that
request under current disclosure authority. The provider selects the device credential
for that caller and actual audience and confines its use at the last reversible send.
Key material stays with the provider. If Alice loses portal access after both
sends, the portal withholds her reply. Bob can receive his pressure value.
Each exchange retires under its original owner. A Binding that can securely
select a credential per request can reuse a single native client. Changing
its shared “current operator” would race.
[Scoped registration and credential selection](../docs/spec/runtime-safety.md#scoped-thing-addressing)

## Advanced deployment APIs

### Prepare once and install on a source-free worker

```rust
// Provisioning tool. The worker, its credentials and its live clients can be absent.
let preparer = Preparer::for_target(&worker_build).with_compiler(Http::compiler(http_rules))?;
let variant = catalog.complete(&pump_model, unit_options)?;
let ready = preparer.prepare(&variant, allowed_unit_operands)?;
rollout.deliver(&worker_build, &ready)?;
```

```rust
// Worker build. The fleet owns the private representation and its verification.
let ready = rollout.receive_for(&this_build)?;
let worker = execution::Servient::new().with_binding(Http::execution(client_settings))?;
let a = worker.consumed().install(&ready, unit_a).await?;
let b = worker.consumed().install(&ready, unit_b).await?;
let value = b.read_property("pressure").await?;
```

Preparation is bounded and effect-free. `ready` binds the trusted individual or variant
to its whole coverage, related controls, native entries, permitted operand domain and
remaining installation checks. A bag of individually valid entries could omit an Event.
Adding a model option can change a root operation's membership. Reuse meaning, lowered
instructions, behavior code and facilities independently where their dependencies permit.
Each unit still has its own name, access, instance data and original work.

The worker checks provenance and compatibility for its build, unit operands, codecs,
security services, native representation, progress and joint facilities. A matching
label alone cannot establish these facts. Under the same strict selection and assignment,
installation and integrated consumption must agree. An incompatible worker refuses
before Thing traffic, returns or releases its borrow of the intact definition and
preserves a coexisting incumbent. An integrated selector can consider a usable fallback.
The worker can retry with a compatible assignment or a newly supplied definition. For
Producer deployment, `worker.exposed().install(&definition, unit, behavior)` binds the
actual behavior, stages closed and checks final public facts before commit. An external
participant may render the TD if it holds the descriptive and public facts.

`execution` here denotes a source-free build. The preparer needs TD meaning and the chosen
compiler. It can run without a transport runtime. The worker needs the semantic execution
contracts, native entries and actual facilities. It can link without TD, Planning or
Discovery. A typed in-process handoff, generated firmware and a fleet-private format
are all possible. The fleet owns cross-build compatibility where it offers that service.
[Independent Preparation and Execution](../docs/spec/planning.md#independent-preparation-and-execution) · [Module dependencies](../docs/architecture/20-module-boundaries.md)

### Commission an RTOS module or operate fixed firmware

```rust
use core::ops::ControlFlow;

let old = station.consumed().get("field-module")?;
let mut job = commissioning.begin(&new_td, origin, &mut scratch)?;
let definition = loop {
    match job.advance(turn_allowance)? {
        ControlFlow::Continue(()) => scheduler.yield_turn(),
        ControlFlow::Break(ready) => break ready,
    }
};
station.consumed().replace_prepared_if_current(&old, definition)?;
```

The RTOS preparer keeps its source loan, partial position, scratch and remaining total
work across turns. Cancellation releases candidate resources. Completed entries obtain
durable backing before scratch is reused. A coexisting incumbent can serve throughout.
For a fixed board the code can instead start with a closed generated sensor definition.

```rust
let mut board = BoardServient::in_place(&mut storage);
board.exposed().install(&SENSOR, probe::temperature, (&mut bus, &mut reply_cell))?;
board.drive_one()?;
```

Here the board's own dispatch table resolves the public name and checks currentness. The
sensor can finish its Read synchronously. If transmission borrows the reply cell, the bus
keeps it until transmit completion. `advance` and `drive_one` illustrate real work in
these two deployments. A shared compiler loop, heap, Host future or universal driver
would add work to the fixed path. Compare authority, refusal, result, progress under the
specified driver and last release for the capabilities each platform offers. [Execution environments](../docs/spec/runtime-safety.md#concurrency-and-execution-environments)

## Internal composition and the Binding author's interface

The table sketches the two caller roles. [Who supplies the joint checks](#composing-independently-configured-bindings)
remains open.

| Surface | What crosses it |
| --- | --- |
| Ordinary product API | Configured Bindings, an individual description or behavior, scoped Thing names and views, named and root operations, checked values, receipts and retirement. The application chooses the operation when it needs it. |
| Advanced deployment API | A specified target, optional bounded inspection, independently prepared definitions, concrete facility assignments and deployment-owned storage or driving. A deployment can share an existing client pool or listener across Things or Servients where the owner enforces their combined use. |
| Internal composition | TD resolves shared meaning. Preparation selects complete coverage. The Servient commits the name, binds operands and behavior, gates effects and owns settlement. Candidate slots, private native instructions, selection traversal and wakers stay with the components that need them. |
| Binding extension | A third-party compiler accepts resolved related Forms, directions and target facts. It returns a native entry with its coverage and outstanding conditions, or a located refusal. Its execution counterpart binds that entry to actual facilities, performs native I/O, matches and attributes replies or ingress, and owns physical retirement. A Binding can supply just the roles and operations it implements. |

For example, a fieldbus author can lower a pressure Form to a register address and a
decoder. The worker pairs it with a port that can receive a frame and supply the required
decoder scratch. If both need exclusive use of the same cell while a frame is lent,
refuse before the first send. A separate HTTP Binding might realize an Action on the
same pump. The application still calls `read_property` and `invoke_action`. Preparation
resolves required choices using effective Form facts, deployment preferences and Form
order where applicable. A tie at a necessary choice is a refusal. Registration order
cannot establish which wire convention the peer means. Bindings own protocol vocabulary,
native matching, correlation and progress. The Servient admits the original recipient
before behavior runs. [Binding SPI](../docs/spec/binding-spi.md) · [Selection](../docs/spec/planning.md#selecting-among-alternatives)

Look at the exchange from both ends before defining a Rust trait. A Write supplied
by a Consumer is checked input to the Producer. Its mapped failure can return a
declared body and partial group effects. An Invoke can return an immediate value or
establish controls on the original work. A subscription filter or cancellation reason
can be input to Producer behavior, while its occurrence can carry data in the opposite
direction and its reply can carry a third schema. Under a root subscription all three
must use the actual member wherever member-specific. A Property observation establishes and stops the
observation and returns state updates. Each direction fits the selected operation's
own entry, return or original ingress. [Named and root SPI directions](../docs/spec/binding-spi.md#data-and-control-at-an-interaction-boundary)

At `d7cbea00`, the Consumer notification SPI can take setup and cancellation inputs,
transfer an occurrence and offer a Consumer reply. The Producer publication services
check outbound data. Their terminal outcome carries effect and cause, and successful
native retirement returns unit. Adding a single return value there would still lose
multiple replies after local publication. The current Event publication variants also
require a payload. A source must be able to emit an occurrence with absent `data`
where the mapping permits it. The finite Producer's checked handler can instead return
a selected response branch, and the Action candidate already carries the original job
reference for its controls. Keep those original exchanges and qualify the missing
directions where they occur. [Consumer notification](../core/src/notification.rs) · [Producer publication](../core/src/publication.rs) · [Finite handler](../core/src/finite.rs) · [Action ingress](../core/src/action.rs)

Configuring a Binding, admitting a named Thing and acquiring a native route are three
different operations. A direct pairing suffices for a known implementation. Use dynamic
lookup only at a real point of substitution. The [Host façade](../clinkz-wot/src/host.rs)
keeps the configured capabilities across calls. A source-free worker can
instead [install a definition](../servient/finite/src/host_consumer.rs) on
its actual facilities. Each owner enforces limits when acquiring or growing
storage. A Binding can dispose of its exchange on drop if that synchronously ends native access. An SDK that
finishes on a later callback must keep the backing and original disposition with a live
owner even under saturation. Before reusing an endpoint, distinguish old replies using
native evidence, isolate the successor or wait for quiescence. A shared listener can
remain live after the retiring Thing releases its own participation.
[Resource ownership](../docs/spec/foundation.md)

## Evidence and remaining application questions

The reassessment at `06123939` supports the single ordinary lifetime and admission model.
The early candidate at `53b71d9c` supplies narrower evidence. Its driver and
timer counterexamples require readiness at the actual facility. Its early drain on a
shared worker requires tracking the original participation. Its lost classified HTTP
422 and retained 4 KiB backing on a one-byte result put response evidence on the call
and byte limits at the receiving owner. The one-slot staging control returned a retryable
definition. It gives no reason to charge independent Preparation to that installation
slot. [Architectural reassessment](https://github.com/yushun1990/clinkz-wot/pull/348#pullrequestreview-6235901508) · [Driver, drain and staging](https://github.com/yushun1990/clinkz-wot/pull/347#pullrequestreview-6234044253) · [HTTP policy and backing](https://github.com/yushun1990/clinkz-wot/pull/347#pullrequestreview-6234407423)

Existing fixtures exercise finite management, HTTP security, native root operations,
independent Action controls, Consumer Event responses and offline definition reuse. The finite
Servient and runtime-only HTTP normal dependency graphs omit TD, Planning and Discovery.
The umbrella includes all three. The HTTP `prepare` build still links Hyper, Tokio and
rustls, so today's HTTP package does not establish a compiler-only dependency cut.
[Scoped management](https://github.com/yushun1990/clinkz-wot/blob/74442d3f3b18e8cfaff89ca97712d4e804a99b84/servient/tests/consumer_managed.rs) · [HTTP security](../protocol-bindings/protocols/http/tests/security_composition.rs) · [Independent Binding fixtures](../tools/architecture-fixtures/open-consumer/tests) · [HTTP manifest](../protocol-bindings/protocols/http/Cargo.toml)

The independent webhook probes observed response values after local publication.
The current outcome carries no incoming value. Subscription context alone also
loses the emission when one peer replies out of order. The composer captures
one publication route per Form. The public emission case in WP-400 calls for
authored aliases and a ready peer observed before releasing a stalled sibling.
[Webhook experiment](https://github.com/yushun1990/clinkz-wot/pull/348#issuecomment-7513672287) · [Attribution and aliases](https://github.com/yushun1990/clinkz-wot/pull/348#issuecomment-7577136980) · [Emission acceptance](../docs/work-packages/WP-400-servient.md#publish-property-changes-and-events-from-an-exposed-thing)

The independent two-slot TCP experiment at `95ccfe86` refused a third send,
released one silent exchange on scoped withdrawal and delivered the surviving
scope's value. It used a bound callback and no response clock. WP-300 calls
for scoped release and late handler entry through the product API with both
publication results dropped and the actual deployment driver running.
[Independent lifecycle review](https://github.com/yushun1990/clinkz-wot/pull/348#pullrequestreview-6281045128) · [Callback acceptance](../docs/work-packages/WP-300-bindings.md#two-ended-callback-evidence)

Use the [WP-700 comparisons](../docs/work-packages/WP-700-integration.md#migration-and-integration-evidence)
to challenge the proposed calls as the capabilities join. A mixed registration
must still work when a replying Event moves to another Binding. A gateway
must retain its inbound reply across upstream replacement. Separate workers
can reach different decisions about the same prepared variant on different
facilities.

For a public Notification, [independent preparation](https://github.com/yushun1990/clinkz-wot/issues/314)
and [demand, control and reply custody](https://github.com/yushun1990/clinkz-wot/issues/320)
can advance separately. A [two-ended callback](https://github.com/yushun1990/clinkz-wot/issues/297)
also needs destination authority, closed Producer admission with a return
path and a driver that can retire the original reply even under silence.
[Reply-derived Action controls](https://github.com/yushun1990/clinkz-wot/issues/331)
need the [actual destination and credential audience decision](https://github.com/yushun1990/clinkz-wot/issues/294)
on the original job. Unrelated Write cases and production broker qualification
can proceed independently.
