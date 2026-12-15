//! One consumed namespace and publication boundary for a prepared individual.
//! Binding-owned native operations share local authority, withdrawal wakes,
//! system-monotonic deadlines and original participation through retirement.
use alloc::{
    sync::{Arc, Weak},
    vec::Vec,
};
use clinkz_wot_core::host_consumer::action::AssignedAction;
use clinkz_wot_core::security::Principal;
use clinkz_wot_core::{CoreError, CoreResult, ErrorPhase, InteractionStatus, host_consumer::*};
use core::{
    fmt,
    future::{Future, poll_fn},
    pin::pin,
    task::Poll,
};
use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Instant,
};
use tokio::sync::watch;
mod continuing;
pub use continuing::*;

#[derive(Clone, Copy)]
pub struct ConsumerLimits {
    /// Installed names in this scope. Defaults to 256. Zero refuses publication.
    pub things: usize,
    /// Concurrent install and replacement staging in this scope. The default
    /// is eight and zero refuses staging. A slot releases at commit or after
    /// rollback. Preparation bounds its own independent jobs.
    pub candidates: usize,
    /// One slot per accepted Read or retained value. The Binding's own lane
    /// and backing are separately enforced and may have earlier release.
    /// Defaults to 64. Zero refuses Read acceptance.
    pub reads: usize,
    /// Live invocations, including retained outcomes and their native
    /// callbacks. Default 64. Zero refuses Invoke acceptance.
    pub invocations: usize,
    /// Separate Query and Cancel limits, each defaulting to 64. A control
    /// occupies its slot through release of both native work and its result.
    /// Zero cannot support this assignment's promised controls.
    pub controls_per_kind: usize,
}

impl Default for ConsumerLimits {
    fn default() -> Self {
        Self {
            things: 256,
            candidates: 8,
            reads: 64,
            invocations: 64,
            controls_per_kind: 64,
        }
    }
}

struct Quota {
    limit: usize,
    used: AtomicUsize,
}

impl Quota {
    fn new(limit: usize) -> Arc<Self> {
        Arc::new(Self {
            limit,
            used: AtomicUsize::new(0),
        })
    }

    fn try_acquire(self: &Arc<Self>, phase: ErrorPhase, label: &str) -> CoreResult<Slot> {
        self.used
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
                (used < self.limit).then(|| used + 1)
            })
            .map_err(|_| pressure(phase, label))?;
        Ok(Slot(self.clone()))
    }
}

struct Slot(Arc<Quota>);
impl Drop for Slot {
    fn drop(&mut self) {
        self.0.used.fetch_sub(1, Ordering::Relaxed);
    }
}

struct Property {
    name: Arc<str>,
    read: AssignedRead,
}

struct Action {
    name: Arc<str>,
    assignment: AssignedAction,
}

struct Registration {
    key: Arc<str>,
    serial: u64,
    by_id: bool,
    properties: Vec<Property>,
    actions: Vec<Action>,
    current: AccessGate,
    // Dropped after every attachment. A delivered value holds its own sender
    // through release of its native backing and scope slot.
    participation: Participation,
}

#[derive(Clone)]
struct Participation {
    registration: watch::Sender<()>,
    _scope: watch::Sender<()>,
}

impl Registration {
    // One notification wakes all original calls. A receipt subscribes after
    // that notification and observes only the last sender's release.
    // Wake outside the directory lock since a task can reenter here.
    fn withdraw(&self) -> ConsumerDrain {
        self.participation.registration.send_replace(());
        ConsumerDrain(self.participation.registration.subscribe())
    }
}

struct Directory {
    participation: Option<watch::Sender<()>>,
    things: Vec<Arc<Registration>>,
    serial: u64,
}

impl Directory {
    fn open(&self) -> CoreResult<&watch::Sender<()>> {
        self.participation.as_ref().ok_or_else(stale)
    }

    fn next_serial(&mut self) -> CoreResult<u64> {
        self.serial = self.serial.checked_add(1).ok_or_else(|| {
            CoreError::Lifecycle(context(
                ErrorPhase::Admission,
                "Consumed identities exhausted",
            ))
        })?;
        Ok(self.serial)
    }

    fn find(&self, key: &str) -> Result<usize, usize> {
        self.things
            .binary_search_by(|entry| entry.key.as_ref().cmp(key))
    }

    fn expect(&self, key: &str, incumbent: Option<u64>) -> CoreResult<usize> {
        match (self.find(key), incumbent) {
            (Err(index), None) => Ok(index),
            (Ok(index), Some(serial)) if self.things[index].serial == serial => Ok(index),
            (_, Some(_)) => Err(stale()),
            (Ok(_), None) => Err(CoreError::Lifecycle(context(
                ErrorPhase::Admission,
                "Consumed name is already occupied",
            ))),
        }
    }
}

struct Scope {
    directory: Mutex<Directory>,
    closed: Arc<AtomicBool>,
    drain: watch::Receiver<()>,
    things: usize,
    candidates: Arc<Quota>,
    reads: Arc<Quota>,
    invocations: Arc<Quota>,
    queries: Arc<Quota>,
    cancels: Arc<Quota>,
}

// Only management handles keep this owner alive. Clients can retain the
// directory for lookup without extending its authority.
struct Manager {
    scope: Arc<Scope>,
}

impl Manager {
    fn shutdown(&self) {
        let (registrations, participation) = {
            let mut directory = self.scope.directory.lock().unwrap();
            self.scope.closed.store(true, Ordering::Release);
            (
                core::mem::take(&mut directory.things),
                directory.participation.take(),
            )
        };
        for registration in &registrations {
            registration.withdraw();
        }
        drop(registrations);
        drop(participation);
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Management authority for one consumed namespace. Dropping its last
/// clone initiates the same shutdown as explicit close.
#[derive(Clone)]
pub struct ConsumerScope(Arc<Manager>);

impl Default for ConsumerScope {
    fn default() -> Self {
        Self::with_limits(ConsumerLimits::default())
    }
}

impl ConsumerScope {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_limits(limits: ConsumerLimits) -> Self {
        let (participation, drain) = watch::channel(());
        let scope = Arc::new(Scope {
            directory: Mutex::new(Directory {
                things: Vec::new(),
                serial: 0,
                participation: Some(participation),
            }),
            closed: Arc::new(AtomicBool::new(false)),
            drain,
            things: limits.things,
            candidates: Quota::new(limits.candidates),
            reads: Quota::new(limits.reads),
            invocations: Quota::new(limits.invocations),
            queries: Quota::new(limits.controls_per_kind),
            cancels: Quota::new(limits.controls_per_kind),
        });
        Self(Arc::new(Manager { scope }))
    }

    /// Permanently fence admission, new work, sends and disclosure across
    /// this scope. Repeated shutdown observes the same drain, including
    /// staged candidates, earlier removals, active work and held values.
    /// Parked operations require executor polling or disposal. Bindings can
    /// retain their original participation on an independent cleanup driver.
    pub fn shutdown(&self) -> ConsumerDrain {
        self.0.shutdown();
        ConsumerDrain(self.0.scope.drain.clone())
    }

    /// Mint independent lookup, list and use authority scoped to this owner.
    pub fn client(&self) -> ConsumerClient {
        ConsumerClient {
            scope: self.0.scope.clone(),
            access: Arc::new(ClientAccess::default()),
            revoked: watch::channel(()).0,
            principal: None,
        }
    }

    /// Bind an independently revocable client to the supervisor's authenticated
    /// identity. Its issuer supplies the immutable backing. Device credentials
    /// stay with the Binding that checks the actual destination.
    pub fn client_for(&self, principal: Arc<Principal>) -> ConsumerClient {
        ConsumerClient {
            principal: Some(principal),
            ..self.client()
        }
    }

    pub fn get(&self, key: &str) -> CoreResult<ConsumedThing> {
        self.client().get(key)
    }

    pub fn list(&self) -> CoreResult<Vec<Arc<str>>> {
        self.client().list()
    }

    /// Install at a local alias or, when omitted, the individual's declared ID.
    /// An anonymous individual without an alias receives a scope-local key.
    /// The original, immutable definition is returned on any refusal.
    pub fn install(
        &self,
        alias: Option<&str>,
        definition: ThingDefinition,
        workers: &ConsumerWorkers,
    ) -> Result<ConsumedThing, InstallFailure> {
        let result = self.commit(
            alias.or_else(|| definition.id()),
            None,
            alias.is_none() && definition.id().is_some(),
            &definition,
            workers,
        );
        result
            .map(|(view, _)| view)
            .map_err(|(location, error)| InstallFailure {
                definition,
                location,
                error,
            })
    }

    /// Condition replacement on the original registration. The incumbent
    /// remains usable until the complete candidate wins the same local commit.
    pub fn replace_if_current(
        &self,
        incumbent: &ConsumedThing,
        definition: ThingDefinition,
        workers: &ConsumerWorkers,
    ) -> Result<(ConsumedThing, ConsumerDrain), InstallFailure> {
        let result = self
            .check_scope(incumbent.id())
            .map_err(|e| (None, e))
            .and_then(|()| {
                self.commit(
                    Some(incumbent.key()),
                    Some(incumbent.id.serial),
                    false,
                    &definition,
                    workers,
                )
            });
        result
            .map(|(view, retired)| (view, retired.expect("replacement displaced its incumbent")))
            .map_err(|(location, error)| InstallFailure {
                definition,
                location,
                error,
            })
    }

    pub fn remove_if_current(&self, incumbent: &ConsumedThing) -> CoreResult<ConsumerDrain> {
        self.check_scope(incumbent.id())?;
        self.remove_entry(incumbent.key(), Some(incumbent.id.serial))
    }

    pub fn remove(&self, key: &str) -> CoreResult<ConsumerDrain> {
        self.remove_entry(key, None)
    }

    fn remove_entry(&self, key: &str, serial: Option<u64>) -> CoreResult<ConsumerDrain> {
        let retired = {
            let mut directory = self.0.scope.directory.lock().unwrap();
            directory.open()?;
            let index = match serial {
                Some(expected) => directory.expect(key, Some(expected))?,
                None => directory.find(key).map_err(|_| unknown_thing())?,
            };
            directory.things[index].current.close()?;
            directory.things.remove(index)
        };
        Ok(retired.withdraw())
    }

    fn check_scope(&self, id: &RegistrationId) -> CoreResult<()> {
        if id.scope.ptr_eq(&Arc::downgrade(&self.0.scope)) {
            Ok(())
        } else {
            Err(stale())
        }
    }

    fn commit(
        &self,
        key: Option<&str>,
        incumbent: Option<u64>,
        by_id: bool,
        definition: &ThingDefinition,
        workers: &ConsumerWorkers,
    ) -> Result<(ConsumedThing, Option<ConsumerDrain>), (Option<InstallLocation>, CoreError)> {
        let unlocated = |error| (None, error);
        if key.is_some_and(|name| name.is_empty() || name.len() > MAX_NAME_BYTES) {
            return Err(unlocated(CoreError::Validation(context(
                ErrorPhase::Admission,
                "Invalid consumed name",
            ))));
        }
        let (scope_participation, candidate_slot, key, serial, by_id) = {
            let mut directory = self.0.scope.directory.lock().unwrap();
            let participation = directory.open().map_err(unlocated)?.clone();
            let slot = self
                .0
                .scope
                .candidates
                .try_acquire(ErrorPhase::Admission, "Consumed candidate limit reached")
                .map_err(unlocated)?;
            let serial = directory.next_serial().map_err(unlocated)?;
            let (key, serial) = match key {
                Some(key) => (Arc::<str>::from(key), serial),
                None => {
                    let mut serial = serial;
                    loop {
                        let name: Arc<str> = alloc::format!("local-{serial}").into();
                        if directory.find(&name).is_err() {
                            break (name, serial);
                        }
                        serial = directory.next_serial().map_err(unlocated)?;
                    }
                }
            };
            let index = directory.expect(&key, incumbent).map_err(unlocated)?;
            let by_id = incumbent.map_or(by_id, |_| directory.things[index].by_id);
            if by_id && definition.id() != Some(&key) {
                return Err(unlocated(CoreError::Validation(context(
                    ErrorPhase::Admission,
                    "Replacement must retain the consumed public ID",
                ))));
            }
            (participation, slot, key, serial, by_id)
        };

        let mut properties = Vec::new();
        let backing = |_| {
            unlocated(pressure(
                ErrorPhase::Admission,
                "Consumed assignment backing unavailable",
            ))
        };
        properties
            .try_reserve_exact(definition.properties().len())
            .map_err(backing)?;
        for (name, read) in definition.properties() {
            let read = read
                .qualify(workers)
                .map_err(|e| (Some(InstallLocation::Property(name.clone())), e))?;
            properties.push(Property {
                name: name.clone(),
                read,
            });
        }
        let mut actions = Vec::new();
        actions
            .try_reserve_exact(definition.actions().len())
            .map_err(backing)?;
        for (name, action) in definition.actions() {
            let at = |e| (Some(InstallLocation::Action(name.clone())), e);
            if self.0.scope.queries.limit == 0 {
                return Err(at(CoreError::UnsupportedOperation(context(
                    ErrorPhase::Admission,
                    "No capacity configured for promised controls",
                ))));
            }
            let assignment = action.qualify(workers).map_err(at)?;
            for (_, read) in definition.properties() {
                workers.qualify_pair(read, action).map_err(at)?;
            }
            actions.push(Action {
                name: name.clone(),
                assignment,
            });
        }
        let candidate = Arc::new(Registration {
            key,
            serial,
            by_id,
            properties,
            actions,
            current: AccessGate::scoped(self.0.scope.closed.clone()),
            participation: Participation {
                registration: watch::channel(()).0,
                _scope: scope_participation.clone(),
            },
        });
        let view = self.client().view(&candidate);
        let mut pins = Vec::new();
        pins.try_reserve_exact(candidate.properties.len() + candidate.actions.len())
            .map_err(backing)?;
        let retired =
            {
                let mut directory = self.0.scope.directory.lock().unwrap();
                directory.open().map_err(unlocated)?;
                let index = directory
                    .expect(&candidate.key, incumbent)
                    .map_err(unlocated)?;
                if incumbent.is_none() {
                    if directory.things.len() == self.0.scope.things {
                        return Err(unlocated(pressure(
                            ErrorPhase::Commit,
                            "Consumed registry is full",
                        )));
                    }
                    directory.things.try_reserve(1).map_err(backing)?;
                }

                // After all linked qualification, pin every dependency together.
                // The registry change and fence below run without linked callbacks.
                for property in &candidate.properties {
                    pins.push(property.read.pin().map_err(|e| {
                        (Some(InstallLocation::Property(property.name.clone())), e)
                    })?);
                }
                for action in &candidate.actions {
                    pins.push(
                        action
                            .assignment
                            .pin()
                            .map_err(|e| (Some(InstallLocation::Action(action.name.clone())), e))?,
                    );
                }
                let retired = if incumbent.is_some() {
                    directory.things[index].current.close().map_err(unlocated)?;
                    Some(core::mem::replace(
                        &mut directory.things[index],
                        candidate.clone(),
                    ))
                } else {
                    directory.things.insert(index, candidate.clone());
                    None
                };
                drop(pins);
                retired
            };
        drop(candidate_slot);
        // A native destructor can run arbitrary code. Keep it outside the
        // scope lock on removal, replacement and rollback.
        let receipt = retired.map(|old| old.withdraw());
        Ok((view, receipt))
    }
}

fn unknown_thing() -> CoreError {
    CoreError::NotFound(context(ErrorPhase::Admission, "Unknown consumed Thing"))
}

/// Observes retirement of a displaced registration or a whole consumed scope.
/// The last sender closes this channel after releasing its actual participation.
#[derive(Debug)]
pub struct ConsumerDrain(watch::Receiver<()>);

impl ConsumerDrain {
    pub fn is_drained(&self) -> bool {
        self.0.has_changed().is_err()
    }

    pub async fn drained(mut self) {
        let _ = self.0.changed().await;
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum InstallLocation {
    Property(Arc<str>),
    Action(Arc<str>),
}

#[derive(Debug)]
pub struct InstallFailure {
    pub definition: ThingDefinition,
    pub location: Option<InstallLocation>,
    pub error: CoreError,
}

impl fmt::Display for InstallFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(location) = &self.location {
            write!(f, "{location:?} ")?;
        }
        self.error.fmt(f)
    }
}

impl std::error::Error for InstallFailure {}

#[derive(Clone)]
pub struct RegistrationId {
    scope: Weak<Scope>,
    serial: u64,
}

impl PartialEq for RegistrationId {
    fn eq(&self, other: &Self) -> bool {
        self.scope.ptr_eq(&other.scope) && self.serial == other.serial
    }
}
impl Eq for RegistrationId {}

impl fmt::Debug for RegistrationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RegistrationId").finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct ConsumerClient {
    scope: Arc<Scope>,
    access: Arc<ClientAccess>,
    revoked: watch::Sender<()>,
    principal: Option<Arc<Principal>>,
}

impl ConsumerClient {
    /// Withdraw all use through this client and its clones. Wake accepted
    /// operations even under peer silence, after the authoritative fence.
    /// Does not submit a remote cancellation or remove any registration.
    pub fn revoke(&self) -> CoreResult<()> {
        self.access.active.close()?;
        self.revoked.send_replace(());
        Ok(())
    }

    /// Fence further effects, preserving permission to see buffered results.
    pub fn revoke_sends(&self) -> CoreResult<()> {
        self.access.sends.close()?;
        self.revoked.send_replace(());
        Ok(())
    }

    /// Withhold subsequent result handoffs without cancelling accepted work.
    pub fn revoke_disclosure(&self) -> CoreResult<()> {
        self.access.disclosure.close()
    }

    fn authority<'a>(
        &'a self,
        registration: &'a Registration,
        stamp: Option<&'a WorkerStamp>,
        deadline: Option<Instant>,
    ) -> CallAuthority<'a> {
        CallAuthority {
            registration: &registration.current,
            access: &self.access,
            stamp,
            principal: self.principal.as_deref(),
            deadline,
        }
    }

    pub fn get(&self, key: &str) -> CoreResult<ConsumedThing> {
        let _access = self.access.active.pin().ok_or_else(denied)?;
        let directory = self.scope.directory.lock().unwrap();
        directory.open()?;
        let index = directory.find(key).map_err(|_| unknown_thing())?;
        Ok(self.view(&directory.things[index]))
    }

    pub fn list(&self) -> CoreResult<Vec<Arc<str>>> {
        let _access = self.access.active.pin().ok_or_else(denied)?;
        let directory = self.scope.directory.lock().unwrap();
        directory.open()?;
        let mut names = Vec::new();
        names
            .try_reserve_exact(directory.things.len())
            .map_err(|_| pressure(ErrorPhase::Delivery, "Consumed listing backing unavailable"))?;
        names.extend(directory.things.iter().map(|entry| entry.key.clone()));
        Ok(names)
    }

    fn view(&self, registration: &Registration) -> ConsumedThing {
        ConsumedThing {
            key: registration.key.clone(),
            id: RegistrationId {
                scope: Arc::downgrade(&self.scope),
                serial: registration.serial,
            },
            client: self.clone(),
        }
    }
}

#[derive(Clone)]
pub struct ConsumedThing {
    client: ConsumerClient,
    key: Arc<str>,
    id: RegistrationId,
}

struct AcceptedRead {
    registration: Arc<Registration>,
    index: usize,
    slot: Slot,
    interest: Interest,
}

// Subscribe before acceptance. These signals only schedule a fresh look at
// the original authority. In particular a Tokio cooperative yield must never
// let a fenced exchange survive its next poll.
struct Interest {
    registration: watch::Receiver<()>,
    client: watch::Receiver<()>,
}

impl Interest {
    fn new(registration: &Registration, client: &ConsumerClient) -> Self {
        Self {
            registration: registration.participation.registration.subscribe(),
            client: client.revoked.subscribe(),
        }
    }

    async fn wait<T>(
        mut self,
        authority: CallAuthority<'_>,
        needs_send: impl Fn() -> bool,
        native: impl Future<Output = CoreResult<T>>,
    ) -> CoreResult<T> {
        let mut withdrawn = pin!(self.registration.changed());
        // A send-only withdrawal can precede full revocation. Re-arm
        // the watch for sent work that remains eligible for delivery.
        let mut revoked = pin!(async { while self.client.changed().await.is_ok() {} });
        let mut timer = authority.deadline.map(async_io::Timer::at);
        let mut native = pin!(native);
        poll_fn(|cx| {
            let _ = withdrawn.as_mut().poll(cx);
            let _ = revoked.as_mut().poll(cx);
            authority.check_active()?;
            if needs_send() {
                let _send = authority.access.sends.pin().ok_or_else(denied)?;
            }
            if authority.expired()
                || timer
                    .as_mut()
                    .is_some_and(|t| core::pin::Pin::new(t).poll(cx).is_ready())
            {
                return Poll::Ready(Err(timed_out()));
            }
            native.as_mut().poll(cx)
        })
        .await
    }
}

impl ConsumedThing {
    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn id(&self) -> &RegistrationId {
        &self.id
    }

    pub fn properties(&self) -> CoreResult<Vec<Arc<str>>> {
        let registration = self.current()?;
        let _permit = self
            .client
            .authority(&registration, None, None)
            .disclose()?;
        let mut names = Vec::new();
        names
            .try_reserve_exact(registration.properties.len())
            .map_err(|_| pressure(ErrorPhase::Delivery, "Property listing backing unavailable"))?;
        names.extend(
            registration
                .properties
                .iter()
                .map(|property| property.name.clone()),
        );
        Ok(names)
    }

    pub async fn read_property(&self, property: &str) -> Result<PropertyValue, ReadFailure> {
        self.run_read(property, None).await
    }

    pub async fn read_property_until(
        &self,
        property: &str,
        deadline: Instant,
    ) -> Result<PropertyValue, ReadFailure> {
        self.run_read(property, Some(deadline)).await
    }

    fn current(&self) -> CoreResult<Arc<Registration>> {
        let _access = self.client.access.active.pin().ok_or_else(denied)?;
        let directory = self.client.scope.directory.lock().unwrap();
        let index = directory.expect(&self.key, Some(self.id.serial))?;
        Ok(directory.things[index].clone())
    }

    fn accept_read(&self, name: &str) -> CoreResult<AcceptedRead> {
        let registration = self.current()?;
        let index = registration
            .properties
            .binary_search_by(|p| p.name.as_ref().cmp(name))
            .map_err(|_| CoreError::NotFound(context(ErrorPhase::Handler, "Unknown Property")))?;
        let read = &registration.properties[index].read;
        // Subscribe before pinning. A withdrawal either fails the pin or
        // is visible even if it runs inside the native constructor.
        let interest = Interest::new(&registration, &self.client);
        let slot = {
            let _access = self.client.access.active.pin().ok_or_else(denied)?;
            let _current = registration.current.pin().ok_or_else(stale)?;
            let _worker = read.pin()?;
            self.client.scope.reads.try_acquire(
                ErrorPhase::Handler,
                "Consumed Read or held outcome limit reached",
            )?
        };
        Ok(AcceptedRead {
            registration,
            index,
            slot,
            interest,
        })
    }

    async fn run_read(
        &self,
        name: &str,
        deadline: Option<Instant>,
    ) -> Result<PropertyValue, ReadFailure> {
        let AcceptedRead {
            registration,
            index,
            slot,
            interest,
        } = self.accept_read(name).map_err(|cause| ReadFailure {
            id: self.id.clone(),
            cause,
            evidence: None,
            status: None,
            withheld: None,
            value: None,
        })?;
        let read = &registration.properties[index].read;
        let authority = self.client.authority(&registration, read.stamp(), deadline);
        let call = ReadCall::new(authority);
        let received = interest
            .wait(authority, || call.needs_send(), async {
                read.read(&call)?.await
            })
            .await;

        // The native future has released its exchange before settlement. The
        // call still owns its evidence, original registration and result slot.
        let (evidence, first_failure) = call.observed();
        let responses = read.responses();
        let result = match first_failure {
            Some(error) => Err(error),
            None => received.and_then(|value| {
                if evidence
                    .response
                    .and_then(|branch| responses.get(branch))
                    .is_some_and(|branch| branch.content_type.as_ref() == value.media())
                {
                    Ok(value)
                } else {
                    Err(CoreError::Validation(context(
                        ErrorPhase::Delivery,
                        "Unqualified Read response",
                    )))
                }
            }),
        };
        let disclosure = authority.disclose();
        let withheld = disclosure.as_ref().err().cloned();
        let status = evidence.status(responses);
        let failure = |cause, value| ReadFailure {
            id: self.id.clone(),
            cause,
            evidence: Some(evidence),
            status,
            withheld: withheld.clone(),
            value,
        };
        let value = result.map_err(|cause| failure(cause, None))?;
        if let Some(cause) = authority
            .expired()
            .then(timed_out)
            .or_else(|| withheld.clone())
        {
            // A native loan destructor can run linked code.
            drop(disclosure);
            drop(value);
            return Err(failure(cause, None));
        }
        let value = PropertyValue {
            id: self.id.clone(),
            evidence,
            value,
            _slot: slot,
            _participation: registration.participation.clone(),
        };
        if status == Some(InteractionStatus::ApplicationError) {
            return Err(failure(
                CoreError::Application(context(
                    ErrorPhase::Binding,
                    "Declared Property Read failure",
                )),
                Some(value),
            ));
        }
        Ok(value)
    }
}

impl fmt::Debug for ConsumedThing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConsumedThing")
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

/// A checked whole value. Its native backing and original scope slot live
/// through the last permitted access, including after removal or replacement.
pub struct PropertyValue {
    id: RegistrationId,
    evidence: ReadEvidence,
    value: ReadValue,
    _slot: Slot,
    _participation: Participation,
}

impl PropertyValue {
    pub fn id(&self) -> &RegistrationId {
        &self.id
    }
    pub fn evidence(&self) -> ReadEvidence {
        self.evidence
    }
    pub fn body(&self) -> &[u8] {
        self.value.body()
    }
    pub fn media(&self) -> &'static str {
        self.value.media()
    }
}

impl fmt::Debug for PropertyValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PropertyValue")
            .field("evidence", &self.evidence)
            .finish_non_exhaustive()
    }
}

/// A pre-acceptance refusal or the original call's failure. A declared failure
/// can have a checked response value. Disclosure is decided at the handoff.
pub struct ReadFailure {
    id: RegistrationId,
    cause: CoreError,
    evidence: Option<ReadEvidence>,
    status: Option<InteractionStatus>,
    withheld: Option<CoreError>,
    value: Option<PropertyValue>,
}

impl ReadFailure {
    pub fn id(&self) -> &RegistrationId {
        &self.id
    }
    pub fn cause(&self) -> &CoreError {
        self.withheld.as_ref().unwrap_or(&self.cause)
    }
    pub fn disclosure_refusal(&self) -> Option<&CoreError> {
        self.withheld.as_ref()
    }
    pub fn evidence(&self) -> Option<ReadEvidence> {
        self.evidence.filter(|_| self.withheld.is_none())
    }
    pub fn status(&self) -> Option<InteractionStatus> {
        self.status.filter(|_| self.withheld.is_none())
    }
    pub fn value(&self) -> Option<&PropertyValue> {
        self.value.as_ref()
    }
}

impl fmt::Debug for ReadFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReadFailure")
            .field("cause", self.cause())
            .field("evidence", &self.evidence())
            .finish_non_exhaustive()
    }
}

impl fmt::Display for ReadFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.cause().fmt(f)
    }
}

impl std::error::Error for ReadFailure {}
