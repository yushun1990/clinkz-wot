//! Consumed scope for complete, prepared Host Read interfaces. Uses an
//! application-owned Tokio timer and Binding-owned I/O. One call future owns
//! the local exchange through completion or synchronous disposal.
use alloc::{
    sync::{Arc, Weak},
    vec::Vec,
};
use clinkz_wot_core::{CoreError, CoreResult, ErrorPhase, InteractionStatus, host_read::*};
pub use clinkz_wot_host_tokio::TokioDriver;
use core::{
    fmt,
    future::{Future, poll_fn},
    pin::pin,
    task::Poll,
};
use std::{
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
pub struct ConsumerLimits {
    pub things: usize,
    /// Concurrent install and replacement staging in this scope. The default
    /// is eight and zero refuses staging. A slot releases at commit or after
    /// rollback. Preparation bounds its own independent jobs.
    pub candidates: usize,
    /// One slot per accepted Read or retained value. The Binding's own lane
    /// and backing are separately enforced and may have earlier release.
    pub reads: usize,
}

impl Default for ConsumerLimits {
    fn default() -> Self {
        Self {
            things: 256,
            candidates: 8,
            reads: 64,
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

struct Registration {
    key: Arc<str>,
    serial: u64,
    by_id: bool,
    properties: Vec<Property>,
    // The final owner of this marker must outlive the original attachments.
    // ReadOutcome retains it separately while a delivered value is held.
    current: Arc<ReadGate>,
}

#[derive(Default)]
struct Directory {
    things: Vec<Arc<Registration>>,
    serial: u64,
}

impl Directory {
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
    things: usize,
    candidates: Arc<Quota>,
    reads: Arc<Quota>,
    timer: TokioDriver,
}

/// Management authority for one consumed namespace.
#[derive(Clone)]
pub struct ConsumerScope(Arc<Scope>);

impl ConsumerScope {
    /// Retain the application's independently driven system monotonic timer.
    pub fn new(timer: TokioDriver) -> CoreResult<Self> {
        Self::with_limits(timer, ConsumerLimits::default())
    }

    pub fn with_limits(timer: TokioDriver, limits: ConsumerLimits) -> CoreResult<Self> {
        {
            let _entered = timer.handle().enter();
            // Tokio exposes no non-panicking timer capability query.
            std::panic::catch_unwind(|| drop(tokio::time::sleep(Duration::ZERO)))
                .map_err(|_| no_timer())?;
        }
        Ok(Self(Arc::new(Scope {
            directory: Mutex::default(),
            things: limits.things,
            candidates: Quota::new(limits.candidates),
            reads: Quota::new(limits.reads),
            timer,
        })))
    }

    /// Mint independent lookup, list and use authority scoped to this owner.
    pub fn client(&self) -> ConsumerClient {
        ConsumerClient {
            scope: self.0.clone(),
            access: Arc::new(ReadGate::default()),
        }
    }

    /// Install at a local alias or, when omitted, the individual's declared ID.
    /// The original, immutable definition is returned on any refusal.
    pub fn install(
        &self,
        alias: Option<&str>,
        definition: ReadDefinition,
        workers: &ReadWorkers,
    ) -> Result<ConsumedThing, InstallFailure> {
        let result = self.commit(
            alias.or_else(|| definition.id()),
            None,
            alias.is_none(),
            &definition,
            workers,
        );
        result.map_err(|(property, error)| InstallFailure {
            definition,
            property,
            error,
        })
    }

    /// Condition replacement on the original registration. The incumbent
    /// remains usable until the complete candidate wins the same local commit.
    pub fn replace(
        &self,
        key: &str,
        incumbent: &RegistrationId,
        definition: ReadDefinition,
        workers: &ReadWorkers,
    ) -> Result<ConsumedThing, InstallFailure> {
        let result = self
            .check_scope(incumbent)
            .map_err(|e| (None, e))
            .and_then(|()| {
                self.commit(
                    Some(key),
                    Some(incumbent.serial),
                    false,
                    &definition,
                    workers,
                )
            });
        result.map_err(|(property, error)| InstallFailure {
            definition,
            property,
            error,
        })
    }

    pub fn remove(&self, key: &str, incumbent: &RegistrationId) -> CoreResult<RemovedThing> {
        self.check_scope(incumbent)?;
        let retired = {
            let mut directory = self.0.directory.lock().unwrap();
            let index = directory.expect(key, Some(incumbent.serial))?;
            directory.things[index].current.close()?;
            directory.things.remove(index)
        };
        let removed = RemovedThing(Arc::downgrade(&retired.current));
        drop(retired);
        Ok(removed)
    }

    fn check_scope(&self, id: &RegistrationId) -> CoreResult<()> {
        if id.scope.ptr_eq(&Arc::downgrade(&self.0)) {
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
        definition: &ReadDefinition,
        workers: &ReadWorkers,
    ) -> Result<ConsumedThing, (Option<Arc<str>>, CoreError)> {
        let unlocated = |error| (None, error);
        let key = key
            .filter(|key| !key.is_empty() && key.len() <= MAX_NAME_BYTES)
            .ok_or_else(|| {
                unlocated(CoreError::Validation(context(
                    ErrorPhase::Admission,
                    "Provide a valid consumed name",
                )))
            })?;
        let candidate_slot = self
            .0
            .candidates
            .try_acquire(ErrorPhase::Admission, "Consumed candidate limit reached")
            .map_err(unlocated)?;
        let (serial, by_id) = {
            let mut directory = self.0.directory.lock().unwrap();
            let index = directory.expect(key, incumbent).map_err(unlocated)?;
            let by_id = incumbent.map_or(by_id, |_| directory.things[index].by_id);
            if by_id && definition.id() != Some(key) {
                return Err(unlocated(CoreError::Validation(context(
                    ErrorPhase::Admission,
                    "Replacement must retain the consumed public ID",
                ))));
            }
            directory.serial = directory.serial.checked_add(1).ok_or_else(|| {
                unlocated(CoreError::Lifecycle(context(
                    ErrorPhase::Admission,
                    "Consumed identities exhausted",
                )))
            })?;
            (directory.serial, by_id)
        };
        let key = Arc::<str>::from(key);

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
            let read = read.qualify(workers).map_err(|e| (Some(name.clone()), e))?;
            properties.push(Property {
                name: name.clone(),
                read,
            });
        }
        let candidate = Arc::new(Registration {
            key,
            serial,
            by_id,
            properties,
            current: Arc::new(ReadGate::default()),
        });
        let view = self.client().view(&candidate);
        let mut pins = Vec::new();
        pins.try_reserve_exact(candidate.properties.len())
            .map_err(backing)?;
        let retired = {
            let mut directory = self.0.directory.lock().unwrap();
            let index = directory
                .expect(&candidate.key, incumbent)
                .map_err(unlocated)?;
            if incumbent.is_none() {
                if directory.things.len() == self.0.things {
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
                pins.push(
                    property
                        .read
                        .pin()
                        .map_err(|e| (Some(property.name.clone()), e))?,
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
        drop(retired);
        Ok(view)
    }
}

fn no_timer() -> CoreError {
    CoreError::UnsupportedOperation(context(
        ErrorPhase::Readiness,
        "An independently driven Tokio timer is required",
    ))
}

/// Passive drain status of a removed admission. An accepted future drives its
/// original exchange. Any returned values retain their own backing.
pub struct RemovedThing(Weak<ReadGate>);

impl RemovedThing {
    pub fn is_drained(&self) -> bool {
        self.0.strong_count() == 0
    }
}

#[derive(Debug)]
pub struct InstallFailure {
    pub definition: ReadDefinition,
    pub property: Option<Arc<str>>,
    pub error: CoreError,
}

impl fmt::Display for InstallFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(property) = &self.property {
            write!(f, "Property {property:?} ")?;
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
    access: Arc<ReadGate>,
}

impl ConsumerClient {
    pub fn revoke(&self) -> CoreResult<()> {
        self.access.close()
    }

    pub fn lookup(&self, key: &str) -> CoreResult<Option<ConsumedThing>> {
        let _access = self.access.pin().ok_or_else(denied)?;
        let directory = self.scope.directory.lock().unwrap();
        Ok(directory
            .find(key)
            .ok()
            .map(|index| self.view(&directory.things[index])))
    }

    pub fn list(&self) -> CoreResult<Vec<Arc<str>>> {
        let _access = self.access.pin().ok_or_else(denied)?;
        let directory = self.scope.directory.lock().unwrap();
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

impl ConsumedThing {
    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn id(&self) -> &RegistrationId {
        &self.id
    }

    pub fn properties(&self) -> CoreResult<Vec<Arc<str>>> {
        let registration = self.current()?;
        let _access = self.client.access.pin().ok_or_else(denied)?;
        let _current = registration.current.pin().ok_or_else(stale)?;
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

    pub async fn read(&self, property: &str) -> CoreResult<ReadOutcome> {
        self.run_read(property, None).await
    }

    pub async fn read_until(&self, property: &str, deadline: Instant) -> CoreResult<ReadOutcome> {
        self.run_read(property, Some(deadline)).await
    }

    fn current(&self) -> CoreResult<Arc<Registration>> {
        let _access = self.client.access.pin().ok_or_else(denied)?;
        let directory = self.client.scope.directory.lock().unwrap();
        let index = directory.expect(&self.key, Some(self.id.serial))?;
        Ok(directory.things[index].clone())
    }

    async fn run_read(&self, name: &str, deadline: Option<Instant>) -> CoreResult<ReadOutcome> {
        let registration = self.current()?;
        let index = registration
            .properties
            .binary_search_by(|p| p.name.as_ref().cmp(name))
            .map_err(|_| CoreError::NotFound(context(ErrorPhase::Handler, "Unknown Property")))?;
        let read = &registration.properties[index].read;
        let slot = {
            let _access = self.client.access.pin().ok_or_else(denied)?;
            let _current = registration.current.pin().ok_or_else(stale)?;
            let _worker = read.pin()?;
            self.client.scope.reads.try_acquire(
                ErrorPhase::Handler,
                "Consumed Read or held outcome limit reached",
            )?
        };
        let call = ReadCall::new(
            &registration.current,
            &self.client.access,
            read.stamp(),
            deadline,
        );
        let received = if call.expired() {
            Err(timed_out())
        } else {
            match read.read(&call) {
                Ok(mut native) => match deadline {
                    None => native.await,
                    Some(deadline) => {
                        let timer = {
                            let _entered = self.client.scope.timer.handle().enter();
                            tokio::time::sleep_until(deadline.into())
                        };
                        let mut timer = pin!(timer);
                        poll_fn(|cx| {
                            if call.expired() || timer.as_mut().poll(cx).is_ready() {
                                Poll::Ready(Err(timed_out()))
                            } else {
                                native.as_mut().poll(cx)
                            }
                        })
                        .await
                    }
                },
                Err(error) => Err(error),
            }
        };

        // The native future has released its exchange before settlement. The
        // call still owns its evidence, original registration and result slot.
        let (evidence, first_failure) = call.observed();
        let contract = read.contract();
        let mut result = match first_failure {
            Some(error) => Err(error),
            None => received.and_then(|value| {
                if evidence
                    .response
                    .and_then(|branch| contract.responses().get(branch))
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
        let current = registration.current.pin();
        let access = self.client.access.pin();
        let withheld = if current.is_none() {
            Some(stale())
        } else if access.is_none() {
            Some(denied())
        } else {
            None
        };
        if result.is_ok() {
            let delivery_error = call.expired().then(timed_out).or_else(|| withheld.clone());
            if let Some(error) = delivery_error {
                // Release a withheld native loan after leaving the passive gates.
                drop((current, access));
                result = Err(error);
            }
        }
        Ok(ReadOutcome {
            id: self.id.clone(),
            evidence,
            status: evidence.status(contract),
            withheld,
            _retained: result.is_ok().then(|| (slot, registration.current.clone())),
            result,
        })
    }
}

impl fmt::Debug for ConsumedThing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConsumedThing")
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

/// One disposition of the original Read. A retained value keeps its slot and
/// any Binding-owned loan until this outcome is dropped.
pub struct ReadOutcome {
    id: RegistrationId,
    evidence: ReadEvidence,
    status: Option<InteractionStatus>,
    withheld: Option<CoreError>,
    result: CoreResult<ReadValue>,
    _retained: Option<(Slot, Arc<ReadGate>)>,
}

impl ReadOutcome {
    pub fn id(&self) -> &RegistrationId {
        &self.id
    }

    /// The checked value of the mapped branch, or a local interaction failure.
    /// Use `status` to distinguish a value returned by a declared failure branch.
    pub fn result(&self) -> Result<&ReadValue, &CoreError> {
        self.result.as_ref()
    }

    pub fn evidence(&self) -> Option<ReadEvidence> {
        self.withheld.is_none().then_some(self.evidence)
    }

    pub fn status(&self) -> Option<InteractionStatus> {
        self.withheld.is_none().then_some(self.status).flatten()
    }

    pub fn disclosure_refusal(&self) -> Option<&CoreError> {
        self.withheld.as_ref()
    }
}

impl fmt::Debug for ReadOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReadOutcome")
            .field("result", &self.result)
            .field("evidence", &self.evidence())
            .finish_non_exhaustive()
    }
}
