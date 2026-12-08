# WoT Engine product API and application composition

**DISCUSSING.** What should a Rust application have to supply to use a Thing, and which
obligations follow from the Engine accepting it? The pseudocode sketches a product API.
Each example assumes the stated Thing Description (TD) and Binding capabilities. ADR-0028
is the accepted architecture.
[ADR-0028](../docs/ADRs/0028-capability-oriented-engine-composition.org)

## Applications first

### Start a client, consume a pump, and come back to it by name

A plant console has an event loop, an HTTP client pool and a policy for its operators.
Once at startup it makes that client available to the Servient. Opening a second pump uses
the same setup.

```text
servient = await Servient.host(app_runtime)
    .binding(Http.client(plant_pool))
    .policy(plant_access)
    .start()
plant = servient.for_caller(operator_grant)
pump = await plant.consume(pump_td)
key = pump.key()
drop(pump)

pump = plant.consumed.get(key)
display(await pump.read_property("pressure"))
```

`pump_td` is one individual description with its applicable document URI. It can come from
a file or an authorized Discovery result. The retrieval origin can resolve a relative
Form. A Directory page URL alone cannot supply a member's base. Permission to fetch the TD
and permission to use the pump are separate decisions. The console can operate entirely
from a supplied TD.
[Discovery flow](../docs/architecture/10-primary-data-flows.md#discovery-and-source-selection) ·
[W3C WoT Discovery Recommendation](https://www.w3.org/TR/2023/REC-wot-discovery-20231205/#discoverer-process)

The operator can list and reopen Things within their grant. A maintenance application can
hold a different grant on this same registration. An identified pump uses its public TD
ID. For an anonymous unit, `consume(td, alias = "inlet")` gives the operator a recoverable
local name. An allocated name can also be returned and listed. Restart recovery needs
persisted provisioning. Two identical anonymous TDs can describe different units.

```text
admin = servient.for_caller(maintenance_grant)
old = admin.consumed.get(key)
new = await admin.consumed.replace(key, updated_td, if_current = old)
retirement = await admin.consumed.remove(key, if_current = new)
await retirement.drain()
```

Fresh lookup resolves the current admission. A retained view addresses its original
admission. A replacement at an ID key keeps that ID. For a different ID, admit the new
unit under its own name and explicitly withdraw the old one. An alias is a local
assignment and leaves the TD intact. The same operations apply to `admin.exposed` with an
exposure candidate and its behavior. Removal fences new work before returning the
retirement receipt. An authorized caller can await last release separately.
[Scoped Thing addressing](../docs/spec/runtime-safety.md#scoped-thing-addressing)

### Use Properties, Actions, Events and root Forms on one Thing

This pump describes a readable and writable setpoint, an observable pressure and a root
Read that includes both. It also offers a continuing calibration with Query and Cancel and
an alarm Event that accepts a filter and requires a reply. Its deployment covers the full
interface.

```text
await pump.write_property("setpoint", desired_pressure)
values = await pump.read_multiple_properties(["pressure", "setpoint"])
changes = await pump.observe_property("pressure")
display(await changes.next())
await changes.unobserve()

job = await pump.invoke_action("calibrate", reference_pressure)
state = await job.query()
if state.pending and operator_requested_stop:
    receipt = await job.cancel()

alarms = await pump.subscribe_event("alarm", filter)
occurrence = await alarms.next()
await occurrence.respond(acknowledgement)
await alarms.unsubscribe(cancel_data)
```

Here a pending job supports those controls on that invocation. Other Invokes can return a
final result or an acknowledgement alone. A cancellation receipt states what the mapping
learned. A local timeout can leave the remote job running. The Event response belongs to
one occurrence even if the next has identical data. `next()` expresses demand. A
subscription can stop local delivery immediately and report the outcome of a separately
authorized remote teardown. Root methods preserve the described member set, atomicity and
any per-member effects. A loop of leaf Writes could give a different result.
[Interactions and outcomes](../docs/spec/interaction-core.md)

The application supplies named operations, data, selected members and any TD-defined URI
variables. It can set a deadline in the Servient's clock domain. A successful whole-value
Read yields a checked value with backing valid for its promised lifetime. A structured
value or a media-typed binary body can be the appropriate presentation. The examples
propagate failures. Under current disclosure permission, a caller can inspect the
recognized branch, first local cause, effect evidence and any continuing right even when
the body is unavailable. This gives the caller a basis for deciding whether another
attempt is safe. [Data and security](../docs/spec/interaction-core.md#data-and-security) ·
[Outcome and retry](../docs/spec/interaction-core.md#error-and-retry-contract)

### Expose a controller and supply what it does

A controller configures an HTTP server Binding at startup with its listener and outward
address. Its description declares a readable, observable temperature, a write-only limit,
a synchronous self-test and an overheat Event. The application owns the sensor, settings
and test logic.

```text
server = await Servient.host(app_runtime).binding(Http.server(listener, public_base))
    .policy(site_access).start()
site = server.for_caller(controller_grant)
behavior = Behavior()
    .on_read("temperature", sensor.temperature)
    .on_write("limit", settings.set_limit)
    .on_invoke("selfTest", controller.self_test)
unit = await site.expose(controller_description, behavior)
await unit.property_changed("temperature", new_sample)
delivery = await unit.emit_event("overheat", alarm)
public_td = await site.exposed.get(unit.key()).describe()
```

An authored TD commits the Producer to every advertised Form, security alternative,
operation and response. A model or partial description can instead be completed from the
application's behavior, the Binding's actual routes and the deployment's public
communication facts. In both cases `expose` stages with dispatch closed, checks coverage
and collision, and opens dispatch at one local commit. Missing behavior or failure to
acquire a route unwinds the candidate. The public TD uses committed facts and retained
descriptive metadata. External TD hosting and Directory publication have their own outcomes. [Producer coverage](../docs/spec/planning.md#reuse-and-final-producer-coverage) ·
[TD construction](../docs/spec/td.md#constructing-a-td-on-demand)

Checked handlers receive the request for the captured instance and return application data
or a mapped failure. A continuing Action needs behavior and custody for its promised
controls. A sensor change can happen without an incoming Write. One Event emission can involve
several committed delivery paths. Its result preserves which paths completed so an
application can retry an eligible failure without duplicating a completed delivery.
[Producer sources and subscriptions](../docs/spec/interaction-core.md#producer-sources-and-subscriptions)

### Forward a gateway Read across two protocols

A gateway configures `PlantBus.client(bus)` and `Http.server(listener, public_base)` on
one Servient. The bus and HTTP listener have independent capacity here. `PlantBus`
represents a linked third-party Binding. The gateway consumes a pump and exposes a public
pressure Read, potentially under the same TD ID. The role of the lookup selects the right
Thing.

```text
await gateway.for_caller(commissioner_grant).consume(pump_td)
upstream = gateway.for_caller(pump_service_grant).consumed.get(pump_id)
front = gateway.for_caller(publisher_grant)
async def pressure(_request):
    sample = await upstream.read_property("pressure")
    return pressure_for_public_td(sample)
proxy = await front.expose(proxy_td, Behavior().on_read("pressure", pressure))
```

This is ordinary Producer behavior calling a consumed Thing. The gateway deployer knows
which grant, admission and bus facility it gave the handler. For a deployment that
promises this forward, it qualifies that exact assignment together with the inbound reply
at exposure. Here disjoint, independently driven facilities can establish the joint
condition directly. A general-purpose Servient cannot infer mandatory child calls by
inspecting arbitrary handler code. An application composing its own workflow owns that
dependency. The outbound destination, generated outward data and disclosure to the
original requester each require their applicable checks. The gateway supplies its service
grant for the child.

While the parent awaits the child it keeps the original reply, releases the driving turn
and holds no registry lock. If both legs need the same exclusive cell across that wait,
decline the promised pairing before publication. An independently busy child can refuse
without sending, and the parent can still return its mapped failure. The example pins the
upstream admission. Replacing it fences new forwards until a compatible pairing is
established. A gateway that deliberately follows a name rechecks the *actual* child before
queuing it. A parent timeout, child replacement or sibling request cannot take custody of
an already accepted child.
[Composed work](../docs/spec/runtime-safety.md#original-effects-and-composed-work)

### Provision a fleet before any worker or credential exists

A provisioner has the pump's Thing Model (TM) and a description of a target build.
Preparation is bounded, effect-free construction from these inputs. Each worker supplies
its own native clients, access services and unit configuration.

```text
family = catalog.complete(pump_model, options = {alarm: true})
preparer = Preparation.for_target(pump_worker_build, compilers = [Http.compiler(http_rules)])
ready = preparer.prepare(family, allowed_unit_operands)
rollout.deliver(ready, pump_worker_build)

# On a worker with only execution capabilities
worker = await Execution.host(worker_io).binding(Http.client_execution(plant_clients))
    .policy(worker_access).start()
ready = rollout.receive_for(this_build)
pump_a = worker.consumed.install(ready, unit_a, plant_a_services)
pump_b = worker.consumed.install(ready, unit_b, plant_b_services)
value = await pump_b.read_property("pressure")
```

`ready` comes from trusted construction. It binds the individual or allowed variant to its
*entire* covered interface, native definitions, operand domain and remaining installation
conditions. Adding an optional alarm can change root membership. Each worker verifies the
private handoff as its deployment requires and checks its unit, actual execution
implementation, codec, security service, progress and joint use of facilities. A later
change to the base or media can require another variant or refusal. An incompatible worker
returns the protected definition for retry and preserves a coexisting incumbent. An
integrated selector can try an eligible fallback. A source-free worker can install a
different qualified variant supplied by the provisioner. Live permission and credentials
are checked at effect time.

The fleet owns `catalog` and `rollout`, including origin, integrity and build
compatibility. A matching label alone cannot establish these facts. In-process code can
pass a typed value. A coordinated release can embed generated entries or use a private
representation for that build. For Producer provisioning,
`worker.exposed.install(definition, unit, behavior, services)` binds actual behavior and
stages closed before establishing final public facts. An execution-only worker can run
after the document and compiler are gone. Another participant can retain the facts needed
to render a TD.
[Independent Preparation and Execution](../docs/spec/planning.md#independent-preparation-and-execution)

### Commission in the field or run a fixed board

```text
# An RTOS technician supplies a new TD while the incumbent module is in service
job = commissioning.begin(new_td, origin, target, candidate_storage)
on_commissioning_turn: advance(job, available_turn)
on_ready(definition): station.consumed.replace_prepared(old.key(), definition, if_current = old)

# A fixed board has a complete generated sensor definition
on_boot: station.exposed.install(board_sensor, probe.temperature, bus, reply_cell)
on_bus_ready: station.service_one(bus)
on_maintenance_request: identify(station.exposed.get(sensor_id))
```

On the RTOS the job owns the input loan, position, scratch and remaining work across
turns. Abandonment returns candidate storage after outstanding loans end. The fixed board
can pair its ROM definition with a sensor function and caller-owned reply cell, validate
the original recipient and authority at ingress, and finish a local Read in one bounded
turn. The bus retains the cell through transmit completion. Static name resolution can
recover the registration. A Host's parked waiter needs a real readiness wake even without
a deadline. The board needs bounded service under its declared drive contract. Compare the
observable interaction and last release under each driver.
[Deployment compositions](../docs/architecture/20-module-boundaries.md) ·
[Execution environments](../docs/spec/runtime-safety.md#concurrency-and-execution-environments)

## Which interfaces do these applications need?

I recommend **one configured Servient as the ordinary Host entry point**, with consumed
and exposed scopes and caller views restricted by policy. Engine names the library. A
Servient is a running composition. `ConsumedThing` and `ExposedThing` tell the caller
which side it can operate. A TD describes the Thing. The Servient owns its local
admission. A view borrows authority to use that admission. A job, subscription or
occurrence identifies the more specific work on which later choices depend. The W3C
Architecture and TD Recommendations supply the interaction vocabulary. The Scripting API
Group Note illustrates these two roles and their verbs. Whole-interface admission, scoped
replacement and retirement are ClinkZ product guarantees.
[WoT Architecture 1.1](https://www.w3.org/TR/2023/REC-wot-architecture11-20231205/) ·
[TD 1.1](https://www.w3.org/TR/2023/REC-wot-thing-description11-20231205/) ·
[Scripting API Group Note](https://www.w3.org/TR/2023/NOTE-wot-scripting-api-20231003/)

| Interface | Who uses it and what crosses it |
| --- | --- |
| Ordinary application | The process chooses linked Binding configurations and access policy once. An authorized caller consumes, exposes, looks up or manages a Thing, supplies behavior, and receives values, receipts, changes or occurrences. Shutdown fences the Servient's registrations and lets its owner observe outstanding retirement. |
| Advanced deployment | A provisioner selects a target, inspects coverage with its own report allowance, prepares a definition, or installs it with particular operands and services. A deployer can assign an existing pool, separate trust domains, an explicit Form preference or pin, a bounded manual driver, or hardware cells. These choices have real owners and lifetimes independent of one application call. |
| Internal composition | TD resolves effective individual meaning. Preparation derives obligations and selects a coherent realization. Servient qualifies the actual assignment, commits the name, authorizes effects and disclosure, and tracks original work. Names for a candidate, coverage traversal, table slot or wake registration belong here unless a caller needs that mechanism directly. |
| Binding extension | An independent Binding author supplies compilation for the roles supported and/or execution of understood native entries. The compilation boundary receives resolved, related Forms, roles, data/security facts and a target. It returns coverage, native output and residual conditions, or a located refusal. Execution checks those conditions with actual facilities, implements the interactions and provides attributable outcomes, original replies and last release. |

The integrated entry may call TD, Preparation, optional Discovery and execution. A
stand-alone preparer depends on TD meaning and the selected Binding Compilers. The
execution Servient depends on semantic interaction contracts, time/identity where needed,
and selected Binding Execution. Native execution depends on its instructions and
facilities. It can link without TD, Discovery, Preparation or a compiler. A Binding can
package both halves together with independent dependency edges. Core owns protocol-neutral
meaning. A Binding interprets wire vocabulary, matches ingress and hands the Servient
original recipient and reply evidence. The Servient authorizes dispatch to the captured
behavior. Static linkage can implement a handoff with a direct call.
[Module dependencies](../docs/architecture/20-module-boundaries.md) ·
[Binding contract](../docs/spec/binding-spi.md#composing-a-third-party-binding)

### What does registering a Binding buy?

Use `.binding(Http.client(pool))` to make the linked HTTP client capability available when
the Servient admits Things. A second call on the startup builder can supply a server
capability, another protocol, or a separately configured HTTP client. The Binding declares
what it supports. Deployment chooses the eligible configurations, preferences and any
strict pins. An HTTP-only console can start with just a client. A gateway can add ingress.
Shared infrastructure can be supplied already running or acquired by its owner when
needed. Installing a server capability need not open any application routes before
exposure. Two Servients may share a pool if its owner enforces their combined use and can
retire either participation independently.

Three distinct acts matter to the console. **Configure** makes an implementation eligible
for new admissions. **Consume or expose** commits a whole Thing under a scoped name.
**Acquire** takes an actual pool membership, route, socket, buffer or reply on its owner's
terms. They have different cardinalities. One Binding can serve many Things. One Thing can
use several Bindings. Two same-protocol clients can share lowered instructions when their
differences affect only instance assignment. An authorized caller can choose another
qualified client through its access context. A different independently replaceable
interface needs a separate admission.

For example, pump A and pump B can share a TM and the HTTP implementation, use different
unit operands and credentials, and have independent access and withdrawal. Two exposed
pumps can share a listener and behavior code while keeping separate routes and sensor
state. An in-flight call retains its own registration, context, reply and data. Removing A
releases its participation. The facility owner decides idle retention and whole-pool
shutdown. Rotating a trust service fences or requalifies the affected assignments. Adding
another provider alone leaves an already compatible selected definition usable.
[Definition reuse](../docs/spec/planning.md#reuse-and-final-producer-coverage) ·
[Physical retirement](../docs/spec/binding-spi.md#physical-retirement)

### Where the simple calls can fail

- **At preparation.** Derive obligations from all effective named and root Forms,
  including defaults, alternative responses, directional data, effective security and
  related controls. A Consumer can choose a usable Form for each independent effect.
  Invoke, Query and Cancel must work on the *same* job, and an Event mapping must cover
  setup, receipt, any response and termination together. Apply deployment preferences and
  applicable Form order. Refuse an unresolved tie at a required choice. Conflicting
  interpretations of peer behavior need a distinguishing Form or a trusted fact about the
  convention. Reject a missing obligation with its location. Validating an empty
  individual still examines its root. An inspector may explore partial support. Ordinary
  success must work with zero report storage.
  [Selection and coverage](../docs/spec/planning.md)
- **At admission.** Bind the intended individual to its complete definition. Checking only
  the entries supplied by an untrusted or incomplete bundle would miss an omitted Event.
  Validate still-open conditions on the actual worker, including the decoder, loan
  overlap, progress and control schedule. Hold those facts and the expected vacancy or
  incumbent valid through the local commit, including across reentrant qualification.
  Secure rollback before each acquisition. On refusal unwind candidate acquisitions and
  return protected inputs when their loans end. Competing commits cannot redirect old
  work. An exclusive Producer route may require an explicitly authorized withdrawal and
  service gap. Continuous replacement needs qualified overlap or handoff.
  [Scoped commit](../docs/spec/runtime-safety.md#scoped-thing-addressing)
- **At use and release.** The Servient owns admitted work and authority. Each physical
  owner bounds actual growth at acquisition and retains its resources to last use or
  acknowledged transfer of the complete obligation. Before effects, secure the original
  reply, rights and settlement path. Before whole-value success, secure and validate the
  actual backing. Known incompatibility excludes the assignment. Temporary capacity,
  including on the first call, can refuse at use. Bounded ingress, resident parser state,
  validation work per turn and bytes retained by a caller are different promises.
  Shutdown, cancellation and result abandonment leave outstanding callbacks and loaned
  storage with a live owner. [Foundation](../docs/spec/foundation.md) ·
  [Original work and retirement](../docs/spec/runtime-safety.md#cancellation-and-late-results)

## What deserves to survive from today's code?

| Candidate direction | Evidence and disposition for discussion |
| --- | --- |
| Return a self-owned proxy from a free `consume(td, client)` function | This is enough for a script that reads once and exits. After dropping the last proxy the console still needs to find the pump, replace it conditionally and settle old work. Putting those duties in an application map would ask each application to implement a Servient. A scoped registration can give a short-lived script the same short call. |
| Expose each stage and role as an ordinary application service | On `master`, reading one value requires a requested-operation set, registries, accounts, a named configuration, a call pool and a manual polling loop. The Producer example makes the caller drive publication and retirement. Those controls can serve an operator or a caller-driven target. Replace them in ordinary Host examples with named Thing operations. An application owning only one role still deserves a small build. [Read example](../protocol-bindings/protocols/http/examples/read_property.rs) · [Producer example](../protocol-bindings/protocols/http/examples/serve_property.rs) |
| Promote #347's Read façade and reproduce it for each interaction family | The candidate demonstrates two real peers behind one async Read. Its application still pairs `ReadTarget` and `ReadWorkers` by name and passes a `ReadDeployment` per consume. Growing that pattern per family makes the caller assemble the deployment again for an Action or Event and leaves no clear owner of complete mixed-family admission. Preserve direct native calls and the two-peer counterexample. Move the pairing to startup or explicit deployment assignment. A spelling change from `HostConsumer` to `Servient` alone leaves the same problem. [Candidate example](https://github.com/yushun1990/clinkz-wot/blob/53b71d9c3189ea2ce783ff4dd2e3bba18013e4cf/protocol-bindings/protocols/http/examples/read_property.rs) · [Two-peer fixture](https://github.com/yushun1990/clinkz-wot/blob/53b71d9c3189ea2ce783ff4dd2e3bba18013e4cf/tools/architecture-fixtures/open-consumer/tests/host_thing.rs) |
| Require one Binding object, compiler and driver in every application | Bundling is convenient at Host startup. The existing UDP fixture prepares once before two independent executors exist. The shared HTTP listener serves multiple Things and survives a participant leaving. Retain native programs, behavior and facilities wherever each can actually be reused. Give an independently supplied provider a role-specific extension point. A fixed board can directly call a linked implementation, and a commissioning task can keep its own resumable job. [Offline fixture](../tools/architecture-fixtures/open-consumer/tests/integration.rs) · [Shared native listener](../protocol-bindings/protocols/http/tests/composed_thing/shared_listener.rs) |
| Make the umbrella crate the entry point for every build | The ordinary application can import a small vocabulary from the umbrella. Its current normal dependencies include TD, Planning and Discovery even with default features disabled. The finite Servient and execution-only HTTP already demonstrate a narrower dependency direction. Preserve a direct execution import. Move or retire existing re-exports and family-specific adapters with their last supported caller. The application shape does not settle crate count or require a new common runtime. [Umbrella manifest](../clinkz-wot/Cargo.toml) · [Finite Servient](../servient/finite/Cargo.toml) · [HTTP features](../protocol-bindings/protocols/http/Cargo.toml) |

### Counterexamples from the suspended candidate

The published implementation and reviews concern `53b71d9c` against `2a0d18d7`. The
reviewers reported these observations through the candidate's public API.
[Independent review](https://github.com/yushun1990/clinkz-wot/pull/347#pullrequestreview-6233789225) ·
[Reassessment](https://github.com/yushun1990/clinkz-wot/pull/347#pullrequestreview-6234044253)

| Observation | Consequence for this proposal |
| --- | --- |
| A stopped runtime still supplied a handle. A later qualifier invalidated an earlier driver's check before publication. The deadline clock and timer wake could also diverge. | The facility owner supplies actual drive through commit and fences affected work on loss. One clock domain governs deadline creation, timer wakes and checks before effects and disclosure. A parked caller on a silent peer must still settle under the offered timer contract. [Driver](https://github.com/yushun1990/clinkz-wot/pull/347#discussion_r4835492749) · [Time](https://github.com/yushun1990/clinkz-wot/pull/347#discussion_r4835492783) |
| Drain became visible while the retiring registration still occupied its shared-worker membership. Another replacement indexed TD B under TD A's ID. | Observe release of the original participation, calls and any counted retained results. A future with synchronous disposal can release its own exchange on drop. A callback-driven SDK needs a still-live owner through its final callback. Scope management must preserve the public ID at commit. [Drain](https://github.com/yushun1990/clinkz-wot/pull/347#discussion_r4835492761) · [SDK disposal](https://github.com/yushun1990/clinkz-wot/pull/347#discussion_r4835710128) · [ID](https://github.com/yushun1990/clinkz-wot/pull/347#discussion_r4835492777) |
| An HTTP 422 classified from the head lost its branch on an oversized body. A one-byte result retained 4 KiB. A restricted 4 KiB configuration admitted a schema whose smallest legal value needed 4,097 bytes. | Preserve the classified branch and first local failure on the original call. Have the HTTP worker bound wire and decoded data independently, grow backing on demand, and qualify parser and codec work. A known impossible pairing refuses. A larger qualified Host can serve the same value. The review withdrew its recommendation to retain 4 KiB as the ordinary Host ceiling. [Branch](https://github.com/yushun1990/clinkz-wot/pull/347#discussion_r4835492770) · [Revised HTTP policy](https://github.com/yushun1990/clinkz-wot/pull/347#pullrequestreview-6234407423) |
| A long excluded Form hid a usable alternative. An empty Thing bypassed the supported WoT-context check, and a bad Property Form lost its location. The separate one-slot control confirmed installation staging backpressure. | TD validates the individual. Preparation spends decision work only on relevant alternatives and preserves the location. Installation owns concurrent staging and returns a retryable definition on pressure. Independent Preparation has its own budget. The proposed end-to-end candidate quota finding was withdrawn. [Selection](https://github.com/yushun1990/clinkz-wot/pull/347#discussion_r4835492802) · [Context](https://github.com/yushun1990/clinkz-wot/pull/347#discussion_r4835492817) · [Location](https://github.com/yushun1990/clinkz-wot/pull/347#discussion_r4835492824) · [Staging control](https://github.com/yushun1990/clinkz-wot/pull/347#discussion_r4835492810) |

## Decision for discussion

The choice for the Owner is whether the ordinary application should start from a
configured Servient or assemble role-specific roots. I favor the Servient. The console
configures a Binding once and the gateway can manage both roles under one lifecycle. This
requires explicit consumed and exposed name scopes and an independently usable execution
import. Separate roots are attractive when different teams own ingress and egress or need
independent shutdown. Making them the default asks each gateway application to coordinate
those lifetimes itself.

For independent review, consider what each caller should observe under failure.

- A console receives a TD with two working Reads and one unsupported Action. The first
  consume should refuse privately. Adding a compatible Action Binding at setup should make
  the complete pump usable through the same application calls.
- A gateway holds a reply across a pinned child's replacement. The sibling and new child
  should still work. The old reply and any accepted child should settle on their original
  owners.
- Two source-free workers receive the same prepared family and differ in media support.
  With the same strict selection, compare each installation with integrated consumption on
  that worker. The incompatible assignment should refuse before traffic. A fixed worker
  should be able to discharge its supported contracts with its own storage and driver.

These examples define questions for review. The Owner will decide the product direction
after independent architectural review.
