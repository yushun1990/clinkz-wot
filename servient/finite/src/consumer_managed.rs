//! Atomic, source-free scoped Consumer Thing management.
//!
//! Each admitted Thing owns one complete qualified interface under one scoped
//! [`ConsumerThingKey`]. There is no empty-ID pre-registration step and no
//! per-Thing named configuration tree: actual worker qualification and backing
//! acquisition finish before one infallible local commit.
use super::*;
use alloc::boxed::Box;
use core::fmt;
#[path = "consumer_tree.rs"]
mod tree;
use tree::Tree;

const MAX_THING_ID_BYTES: usize = 2048;
const MAX_ALIAS_BYTES: usize = 256;

std::thread_local! {
    static PUBLISHING: Cell<bool> = const { Cell::new(false) };
    static VISITING: Cell<bool> = const { Cell::new(false) };
}

struct ManagementTurn(&'static std::thread::LocalKey<Cell<bool>>);
impl ManagementTurn {
    fn enter(flag: &'static std::thread::LocalKey<Cell<bool>>) -> CoreResult<Self> {
        if flag.replace(true) {
            return Err(CoreError::Lifecycle(context()));
        }
        Ok(Self(flag))
    }
}
impl Drop for ManagementTurn {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

fn check_public_id_binding(lookup: KeyLookup<'_>, described_id: Option<&str>) -> CoreResult<()> {
    if let KeyLookup::PublicId(requested) = lookup {
        if described_id != Some(requested) {
            return Err(invalid());
        }
    }
    Ok(())
}

/// Scoped address of an admitted Consumer Thing within one [`ConsumerOwner`].
///
/// Distinct namespaces (`PublicId`, `Alias`, `Local`) never collide, and
/// anonymous TDs receive a recoverable owner-local key without modifying the
/// source TD.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ConsumerThingKey {
    /// Public `id` URI from the Thing Description.
    PublicId(Box<str>),
    /// Caller-supplied local alias within this owner's scope.
    Alias(Box<str>),
    /// Owner-allocated recoverable local key for an anonymous TD.
    Local(u64),
}

impl ConsumerThingKey {
    pub fn public_id(id: &str) -> CoreResult<Self> {
        check_name(id, MAX_THING_ID_BYTES)?;
        Ok(Self::PublicId(Box::from(id)))
    }

    pub fn alias(alias: &str) -> CoreResult<Self> {
        check_name(alias, MAX_ALIAS_BYTES)?;
        Ok(Self::Alias(Box::from(alias)))
    }

    pub fn as_public_id(&self) -> Option<&str> {
        match self {
            Self::PublicId(id) => Some(id),
            _ => None,
        }
    }

    pub fn as_alias(&self) -> Option<&str> {
        match self {
            Self::Alias(alias) => Some(alias),
            _ => None,
        }
    }

    pub fn local_id(&self) -> Option<u64> {
        match self {
            Self::Local(id) => Some(*id),
            _ => None,
        }
    }

    pub(super) fn as_lookup(&self) -> KeyLookup<'_> {
        match self {
            Self::PublicId(id) => KeyLookup::PublicId(id),
            Self::Alias(alias) => KeyLookup::Alias(alias),
            Self::Local(id) => KeyLookup::Local(*id),
        }
    }
}

impl fmt::Display for ConsumerThingKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PublicId(id) => write!(f, "id:{id}"),
            Self::Alias(alias) => write!(f, "alias:{alias}"),
            Self::Local(id) => write!(f, "local:{id}"),
        }
    }
}

/// Requested scoped key when admitting a Consumer Thing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConsumerKeySpec<'a> {
    /// Admit under the TD's public `id`.
    PublicId(&'a str),
    /// Admit under a caller-chosen local alias.
    Alias(&'a str),
    /// Allocate a fresh recoverable owner-local key (for anonymous TDs).
    AllocateLocal,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum KeyLookup<'a> {
    PublicId(&'a str),
    Alias(&'a str),
    Local(u64),
}

impl KeyLookup<'_> {
    fn tag(self) -> u8 {
        match self {
            Self::PublicId(_) => 0,
            Self::Alias(_) => 1,
            Self::Local(_) => 2,
        }
    }

    pub(super) fn work_len(self) -> usize {
        match self {
            Self::PublicId(s) | Self::Alias(s) => s.len(),
            Self::Local(_) => 8,
        }
    }

    pub(super) fn cmp_key(self, other: &ConsumerThingKey) -> Ordering {
        let other_tag = match other {
            ConsumerThingKey::PublicId(_) => 0,
            ConsumerThingKey::Alias(_) => 1,
            ConsumerThingKey::Local(_) => 2,
        };
        match self.tag().cmp(&other_tag) {
            Ordering::Equal => match (self, other) {
                (Self::PublicId(a), ConsumerThingKey::PublicId(b))
                | (Self::Alias(a), ConsumerThingKey::Alias(b)) => a.cmp(b.as_ref()),
                (Self::Local(a), ConsumerThingKey::Local(b)) => a.cmp(b),
                _ => unreachable!(),
            },
            ord => ord,
        }
    }

    fn validate(self) -> CoreResult<()> {
        match self {
            Self::PublicId(s) => check_name(s, MAX_THING_ID_BYTES),
            Self::Alias(s) => check_name(s, MAX_ALIAS_BYTES),
            Self::Local(_) => Ok(()),
        }
    }

    fn allocate(self) -> CoreResult<ConsumerThingKey> {
        let copy = |text: &str| {
            let mut owned = alloc::string::String::new();
            owned.try_reserve_exact(text.len()).map_err(|_| busy())?;
            owned.push_str(text);
            Ok::<_, CoreError>(owned.into_boxed_str())
        };
        Ok(match self {
            Self::PublicId(s) => ConsumerThingKey::PublicId(copy(s)?),
            Self::Alias(s) => ConsumerThingKey::Alias(copy(s)?),
            Self::Local(n) => ConsumerThingKey::Local(n),
        })
    }
}

/// Located error from source-free atomic Thing admission or replacement.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConsumerAdmitError {
    /// Qualifying a prepared definition against the actual execution workers
    /// failed before any registration commit.
    WorkerQualification {
        definition_index: Option<usize>,
        error: CoreError,
    },
    /// The assigned call store and binding bank cannot support a legal start.
    Feasibility {
        definition_index: usize,
        error: CoreError,
    },
    /// Scoped registration failed (invalid/duplicate key, owner closed/full,
    /// or backing limit).
    Registration(CoreError),
}

impl ConsumerAdmitError {
    pub fn core_error(&self) -> &CoreError {
        match self {
            Self::WorkerQualification { error, .. }
            | Self::Feasibility { error, .. }
            | Self::Registration(error) => error,
        }
    }

    pub fn into_core(self) -> CoreError {
        match self {
            Self::WorkerQualification { error, .. }
            | Self::Feasibility { error, .. }
            | Self::Registration(error) => error,
        }
    }
}

pub(super) struct RegisteredKey {
    pub(super) key: ConsumerThingKey,
    _funding: HostCapacityReservation,
}

fn check_name(value: &str, max: usize) -> CoreResult<()> {
    if value.is_empty() || value.len() > max {
        Err(invalid())
    } else {
        Ok(())
    }
}

// One funded ticket per allocated internal coordinate. Free tickets are reused
// without searching or allocating. They carry no logical permission or native
// work, and old Core references retain their own immutable generation/issuer.
struct SlotTicket {
    id: ThingSlotId,
    next: Option<Box<SlotTicket>>,
    _funding: HostCapacityReservation,
}
#[derive(Default)]
struct Slots {
    next: u64,
    free: Option<Box<SlotTicket>>,
}
#[derive(Clone, Copy, Eq, PartialEq)]
struct SlotPlan {
    id: ThingSlotId,
    fresh: bool,
}
impl Slots {
    fn plan(&self) -> CoreResult<SlotPlan> {
        if let Some(ticket) = &self.free {
            return Ok(SlotPlan {
                id: ticket.id,
                fresh: false,
            });
        }
        let slot = u32::try_from(self.next).map_err(|_| invalid())?;
        Ok(SlotPlan {
            id: ThingSlotId::new(SlotIndex::new(slot), Generation::INITIAL),
            fresh: true,
        })
    }
    fn matches(&self, plan: SlotPlan) -> bool {
        if plan.fresh {
            self.free.is_none() && self.next == u64::from(plan.id.slot().get())
        } else {
            self.free.as_ref().is_some_and(|t| t.id == plan.id)
        }
    }
    fn take(&mut self, plan: SlotPlan, fresh: Option<Box<SlotTicket>>) -> Box<SlotTicket> {
        if plan.fresh {
            assert!(self.free.is_none() && self.next == u64::from(plan.id.slot().get()));
            self.next += 1;
            fresh.unwrap()
        } else {
            let mut ticket = self.free.take().unwrap();
            self.free = ticket.next.take();
            assert_eq!(ticket.id, plan.id);
            ticket
        }
    }
    fn release(&mut self, mut ticket: Box<SlotTicket>) -> Option<Box<SlotTicket>> {
        let Some(next) = ticket.id.generation().checked_next() else {
            return Some(ticket);
        };
        ticket.id = ThingSlotId::new(ticket.id.slot(), next);
        ticket.next = self.free.take();
        self.free = Some(ticket);
        None
    }
}
impl Drop for Slots {
    fn drop(&mut self) {
        // Free lists can be long. Shutdown is linear but never recursively drops
        // a population-sized chain on the stack.
        while let Some(mut ticket) = self.free.take() {
            self.free = ticket.next.take();
        }
    }
}

struct InstanceIdentity {
    consumer: ConsumerInstanceRef,
    key: Rc<RegisteredKey>,
    calls: Weak<State>,
    _funding: HostCapacityReservation,
}

/// Passive, non-revoking view of one admitted Consumer Thing and its complete
/// qualified interface.
///
/// Cloning or dropping this view never closes, revokes, or removes the Thing
/// from its [`ConsumerOwner`]. After dropping the initial view, recover it via
/// [`ConsumerOwner::get`] using its scoped [`ConsumerThingKey`].
///
/// ```compile_fail
/// use clinkz_wot_servient_finite::consumer::ConsumedThing;
/// fn revoke(thing: &ConsumedThing) { thing.revoke(); }
/// ```
///
/// ```compile_fail
/// use clinkz_wot_servient_finite::consumer::ConsumedThing;
/// fn close(thing: &ConsumedThing) { thing.begin_close(); }
/// ```
#[derive(Clone)]
pub struct ConsumedThing {
    identity: Rc<InstanceIdentity>,
    association: ConsumerAssociation,
}

impl ConsumedThing {
    /// Returns the scoped name of this Thing within its owner.
    pub fn key(&self) -> &ConsumerThingKey {
        &self.identity.key.key
    }

    /// Returns the original opaque instance authority reference.
    pub fn consumer(&self) -> ConsumerInstanceRef {
        self.identity.consumer.clone()
    }

    /// Returns `true` while this admission has not been removed, replaced, or closed.
    pub fn is_current(&self) -> bool {
        self.identity.consumer.is_current() && self.association.is_current()
    }

    /// Borrows the passive finite association for explicit execution with a
    /// caller-selected call store. The managed methods use the assigned store.
    pub fn association(&self) -> &ConsumerAssociation {
        &self.association
    }

    fn assigned(&self, calls: &ConsumerCalls) -> CoreResult<&ConsumerAssociation> {
        if !self.is_current() {
            return Err(stale());
        }
        if self.identity.calls.as_ptr() != Rc::as_ptr(&calls.state) {
            return Err(invalid());
        }
        Ok(&self.association)
    }

    pub fn read_property(
        &self,
        calls: &ConsumerCalls,
        name: &str,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.assigned(calls)?
            .read_property(calls, name, deadline, now)
    }

    pub fn read_property_with_variables(
        &self,
        calls: &ConsumerCalls,
        name: &str,
        variables: &[(&str, &str)],
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.assigned(calls)?
            .read_property_with_variables(calls, name, variables, deadline, now)
    }

    pub fn bind_property_read(&self, property: &str) -> CoreResult<ConsumerPropertyRead> {
        let mut read = self.association.bind_property_read(property)?;
        read.assigned_calls = Some(self.identity.calls.clone());
        Ok(read)
    }

    pub fn write_property(
        &self,
        calls: &ConsumerCalls,
        name: &str,
        input: Payload,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Payload>> {
        let association = match self.assigned(calls) {
            Ok(association) => association,
            Err(error) => return Err(reject(input, error)),
        };
        association.write_property(calls, name, input, deadline, now)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn write_property_with_variables(
        &self,
        calls: &ConsumerCalls,
        name: &str,
        input: Payload,
        variables: &[(&str, &str)],
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Payload>> {
        let association = match self.assigned(calls) {
            Ok(association) => association,
            Err(error) => return Err(reject(input, error)),
        };
        association.write_property_with_variables(calls, name, input, variables, deadline, now)
    }

    pub fn read_all_properties(
        &self,
        calls: &ConsumerCalls,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.assigned(calls)?
            .read_all_properties(calls, deadline, now)
    }

    pub fn read_multiple_properties(
        &self,
        calls: &ConsumerCalls,
        members: &[&str],
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.assigned(calls)?
            .read_multiple_properties(calls, members, deadline, now)
    }

    pub fn write_all_properties(
        &self,
        calls: &ConsumerCalls,
        input: Payload,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Payload>> {
        let association = match self.assigned(calls) {
            Ok(association) => association,
            Err(error) => return Err(reject(input, error)),
        };
        association.write_all_properties(calls, input, deadline, now)
    }

    pub fn write_multiple_properties(
        &self,
        calls: &ConsumerCalls,
        input: Payload,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Payload>> {
        let association = match self.assigned(calls) {
            Ok(association) => association,
            Err(error) => return Err(reject(input, error)),
        };
        association.write_multiple_properties(calls, input, deadline, now)
    }

    pub fn invoke_action(
        &self,
        calls: &ConsumerCalls,
        name: &str,
        input: Option<Payload>,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Option<Payload>>> {
        let association = match self.assigned(calls) {
            Ok(association) => association,
            Err(error) => return Err(reject(input, error)),
        };
        association.invoke_action(calls, name, input, deadline, now)
    }

    pub fn query_all_actions(
        &self,
        calls: &ConsumerCalls,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.assigned(calls)?
            .query_all_actions(calls, deadline, now)
    }
}

impl fmt::Debug for ConsumedThing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConsumedThing")
            .field("key", &self.identity.key.key)
            .field("consumer", &self.identity.consumer)
            .finish_non_exhaustive()
    }
}

/// Source-free logical owner of atomically admitted Consumer Things.
///
/// Admits each Thing atomically under a scoped [`ConsumerThingKey`] only after
/// all prepared definitions qualify against the actual execution workers and
/// all backing is reserved. A failed admission never exposes a partially usable
/// Thing, never triggers interaction effects, and leaves the key available for
/// retry.
///
/// Returned [`ConsumedThing`] views are strictly passive on `Drop`. Explicit
/// removal, replacement, or close fences new work immediately while accepted
/// in-flight calls retain their original authority until retirement.
///
/// Caller-owned roots cannot dictate managed coordinates:
/// ```compile_fail
/// use clinkz_wot_servient_finite::consumer::ConsumerOwner;
/// use clinkz_wot_core::consumer::ConsumerInstance;
/// use clinkz_wot_foundation::WorkBudget;
/// fn adopt(owner: &ConsumerOwner, root: ConsumerInstance, budget: &mut WorkBudget) {
///     owner.register_instance(root, budget);
/// }
/// ```
pub struct ConsumerOwner {
    bank: Arc<HostResourceAccounts>,
    max_things: usize,
    calls: Weak<State>,
    active: Cell<bool>,
    registry: RefCell<ManagedRegistry>,
}

#[derive(Default)]
struct ManagedRegistry {
    instances: Tree<RegisteredThing>,
    slots: Slots,
    next_local: u64,
}

struct RegisteredThing {
    // First: revoke parent authority before association/binding disposal.
    owner: ConsumerInstance,
    association: StandaloneConsumerAssociation,
    identity: Rc<InstanceIdentity>,
    slot: Option<Box<SlotTicket>>,
}

impl RegisteredThing {
    fn retained_bytes_on(&self, bank: &HostResourceAccounts) -> u64 {
        let kind = K::EngineLiveBytesGlobalMax;
        self.identity.consumer.retained_bytes_on(bank)
            + self.identity._funding.amount_on(bank, kind)
            + self.identity.key._funding.amount_on(bank, kind)
            + self.association.retained_bytes_on(bank)
    }
}

enum Publication<'a> {
    Admit {
        lookup: KeyLookup<'a>,
        slot: SlotPlan,
        allocate_local: bool,
    },
    Replace {
        lookup: KeyLookup<'a>,
        incumbent: Rc<InstanceIdentity>,
        slot: ThingSlotId,
    },
}

enum StagedThing {
    New {
        node: Box<tree::Node<RegisteredThing>>,
        fresh: Option<Box<SlotTicket>>,
    },
    Replacement(RegisteredThing),
}

impl ConsumerOwner {
    /// Assign caller-owned finite slots to this scope's managed admissions.
    /// The caller retains and drives the store and may share it across scopes.
    pub fn try_new(
        bank: Arc<HostResourceAccounts>,
        max_things: usize,
        calls: &ConsumerCalls,
    ) -> CoreResult<Self> {
        if max_things == 0 {
            return Err(invalid());
        }
        Ok(Self {
            bank,
            max_things,
            calls: Rc::downgrade(&calls.state),
            active: Cell::new(true),
            registry: RefCell::new(ManagedRegistry::default()),
        })
    }

    /// Qualify and publish the complete interface under its described public
    /// ID or an explicitly scoped provisioning key.
    pub fn admit(
        &self,
        key: ConsumerKeySpec<'_>,
        interface: &PreparedConsumerInterface,
        execution: &ConsumerExecutionRegistry,
    ) -> CoreResult<ConsumedThing> {
        self.admit_located(key, interface, execution)
            .map_err(ConsumerAdmitError::into_core)
    }

    pub fn admit_located(
        &self,
        key: ConsumerKeySpec<'_>,
        interface: &PreparedConsumerInterface,
        execution: &ConsumerExecutionRegistry,
    ) -> Result<ConsumedThing, ConsumerAdmitError> {
        let plan = self
            .plan_admit(key, interface.described_id())
            .map_err(ConsumerAdmitError::Registration)?;
        self.qualify_and_publish(plan, interface, execution)
    }

    /// Publish an intact worker-qualified interface. Refusal returns the exact
    /// bundle, including its bindings and original backing.
    pub fn admit_qualified(
        &self,
        key: ConsumerKeySpec<'_>,
        qualified: QualifiedConsumerInterface,
    ) -> Result<ConsumedThing, BindingInputRejection<QualifiedConsumerInterface>> {
        let plan = match self.plan_admit(key, qualified.described_id()) {
            Ok(plan) => plan,
            Err(error) => return Err(reject(qualified, error)),
        };
        self.publish_qualified(plan, qualified)
    }

    fn plan_admit<'a>(
        &self,
        key: ConsumerKeySpec<'a>,
        described_id: Option<&str>,
    ) -> CoreResult<Publication<'a>> {
        let registry = self.registry.borrow();
        if !self.active.get() {
            return Err(stale());
        }
        let lookup = match key {
            ConsumerKeySpec::PublicId(id) => KeyLookup::PublicId(id),
            ConsumerKeySpec::Alias(alias) => KeyLookup::Alias(alias),
            ConsumerKeySpec::AllocateLocal => {
                if registry.next_local == u64::MAX {
                    return Err(busy());
                }
                KeyLookup::Local(registry.next_local)
            }
        };
        lookup.validate()?;
        check_public_id_binding(lookup, described_id)?;
        self.check_vacant(&registry, lookup)?;
        Ok(Publication::Admit {
            lookup,
            slot: registry.slots.plan()?,
            allocate_local: matches!(key, ConsumerKeySpec::AllocateLocal),
        })
    }

    fn check_vacant(&self, registry: &ManagedRegistry, lookup: KeyLookup<'_>) -> CoreResult<()> {
        if registry.instances.get(lookup).is_some() {
            return Err(invalid());
        }
        if registry.instances.len() >= self.max_things {
            return Err(busy());
        }
        Ok(())
    }

    fn qualify_and_publish(
        &self,
        plan: Publication<'_>,
        interface: &PreparedConsumerInterface,
        execution: &ConsumerExecutionRegistry,
    ) -> Result<ConsumedThing, ConsumerAdmitError> {
        let _turn = ManagementTurn::enter(&PUBLISHING).map_err(ConsumerAdmitError::Registration)?;
        let qualified = execution
            .qualify_interface(interface, self.bank.clone())
            .map_err(
                |(definition_index, error)| ConsumerAdmitError::WorkerQualification {
                    definition_index,
                    error,
                },
            )?;
        self.publish(plan, qualified).map_err(|(_, error)| error)
    }

    fn publish_qualified(
        &self,
        plan: Publication<'_>,
        qualified: QualifiedConsumerInterface,
    ) -> Result<ConsumedThing, BindingInputRejection<QualifiedConsumerInterface>> {
        let _turn = match ManagementTurn::enter(&PUBLISHING) {
            Ok(turn) => turn,
            Err(error) => return Err(reject(qualified, error)),
        };
        self.publish(plan, qualified)
            .map_err(|(input, error)| reject(input, error.into_core()))
    }

    fn publish(
        &self,
        plan: Publication<'_>,
        qualified: QualifiedConsumerInterface,
    ) -> Result<ConsumedThing, (QualifiedConsumerInterface, ConsumerAdmitError)> {
        let Some(calls) = self.calls.upgrade().filter(|calls| calls.current()) else {
            return Err((qualified, ConsumerAdmitError::Registration(stale())));
        };
        let (candidate, view) = match self.stage(&plan, qualified.bank()) {
            Ok(staged) => staged,
            Err(error) => return Err((qualified, ConsumerAdmitError::Registration(error))),
        };

        // Count only charges that have to coexist with this interface's first
        // call, including the registry backing the candidate will inherit.
        let live = match self.retained_entry_bytes(&plan, &candidate, &calls.bank) {
            Ok(live) => live,
            Err(error) => return Err((qualified, ConsumerAdmitError::Registration(error))),
        };
        let mut retained = qualified.retained_on(&calls.bank, CALL_RESOURCES);
        retained[0] += live;
        let binding_pool_pending = if Arc::ptr_eq(&calls.bank, qualified.bank()) {
            0
        } else {
            let [pending] =
                qualified.retained_on(qualified.bank(), [K::PendingHandlerCallsGlobalMax]);
            pending
        };
        for (index, binding) in qualified.bindings().iter().enumerate() {
            if let Err(error) =
                CallBacking::check_feasibility(binding, &calls, retained, binding_pool_pending)
            {
                return Err((
                    qualified,
                    ConsumerAdmitError::Feasibility {
                        definition_index: index,
                        error,
                    },
                ));
            }
        }
        // Last linked step. A capability callback may fence the owner or call
        // store. The complete original bundle stays outside the staged entry.
        if let Err((definition_index, error)) = qualified.check_dependencies() {
            return Err((
                qualified,
                ConsumerAdmitError::WorkerQualification {
                    definition_index,
                    error,
                },
            ));
        }

        let mut registry = self.registry.borrow_mut();
        let refuse = |qualified, error| Err((qualified, ConsumerAdmitError::Registration(error)));
        if !self.active.get() || !calls.current() {
            return refuse(qualified, stale());
        }
        let retired = match (plan, candidate) {
            (
                Publication::Admit {
                    lookup,
                    slot,
                    allocate_local,
                },
                StagedThing::New { mut node, fresh },
            ) => {
                if let Err(error) = self.check_vacant(&registry, lookup) {
                    return refuse(qualified, error);
                }
                if !registry.slots.matches(slot)
                    || (allocate_local && lookup != KeyLookup::Local(registry.next_local))
                {
                    return refuse(qualified, stale());
                }
                node.value
                    .association
                    .commit(AssociationMappings::Managed(qualified));
                node.value.slot = Some(registry.slots.take(slot, fresh));
                if allocate_local {
                    registry.next_local += 1;
                }
                registry.instances.insert_absent(node);
                None
            }
            (
                Publication::Replace {
                    lookup,
                    incumbent,
                    slot,
                },
                StagedThing::Replacement(candidate),
            ) => {
                let Some(entry) = registry
                    .instances
                    .get_mut(lookup)
                    .filter(|entry| Rc::ptr_eq(&entry.identity, &incumbent))
                else {
                    return refuse(qualified, stale());
                };
                candidate
                    .association
                    .commit(AssociationMappings::Managed(qualified));
                entry.owner.revoke();
                entry.association.fence();
                let mut old = core::mem::replace(entry, candidate);
                let mut ticket = old.slot.take().unwrap();
                ticket.id = slot;
                entry.slot = Some(ticket);
                Some(old)
            }
            _ => unreachable!(),
        };
        drop(registry);
        drop(retired);
        Ok(view)
    }

    fn retained_entry_bytes(
        &self,
        plan: &Publication<'_>,
        candidate: &StagedThing,
        bank: &HostResourceAccounts,
    ) -> CoreResult<u64> {
        let registry = self.registry.borrow();
        let (node, entry, ticket) = match (plan, candidate) {
            (Publication::Admit { .. }, StagedThing::New { node, fresh }) => (
                node.as_ref(),
                &node.value,
                fresh.as_deref().or(registry.slots.free.as_deref()),
            ),
            (Publication::Replace { lookup, .. }, StagedThing::Replacement(entry)) => {
                let node = registry.instances.node(*lookup).ok_or_else(stale)?;
                (node, entry, node.value.slot.as_deref())
            }
            _ => unreachable!(),
        };
        let kind = K::EngineLiveBytesGlobalMax;
        Ok(entry.retained_bytes_on(bank)
            + node._funding.amount_on(bank, kind)
            + ticket.ok_or_else(stale)?._funding.amount_on(bank, kind))
    }

    fn stage(
        &self,
        plan: &Publication<'_>,
        bank: &Arc<HostResourceAccounts>,
    ) -> CoreResult<(StagedThing, ConsumedThing)> {
        let (key, slot) = match plan {
            Publication::Admit { lookup, slot, .. } => (self.allocate_key(*lookup)?, slot.id),
            Publication::Replace {
                incumbent, slot, ..
            } => (incumbent.key.clone(), *slot),
        };
        let owner = ConsumerInstance::try_new_funded(slot, &self.bank)?;
        let identity = self.allocate_identity(owner.reference(), key.clone())?;
        let association = StandaloneConsumerAssociation::allocate(owner.reference(), bank)?;
        let view = ConsumedThing {
            identity: identity.clone(),
            association: association.handle(),
        };
        let entry = RegisteredThing {
            owner,
            association,
            identity,
            slot: None,
        };
        let staged = match plan {
            Publication::Admit { slot, .. } => {
                let fresh = if slot.fresh {
                    let bytes = core::mem::size_of::<SlotTicket>();
                    self.bank.check_allocation(bytes)?;
                    let funding = self
                        .bank
                        .reserve(K::EngineLiveBytesGlobalMax, bytes as u64)
                        .ok_or_else(busy)?;
                    Some(
                        clinkz_wot_core::artifact::try_box(SlotTicket {
                            id: slot.id,
                            next: None,
                            _funding: funding,
                        })
                        .map_err(|_| busy())?,
                    )
                } else {
                    None
                };
                let node = Tree::prepare(key, entry, &self.bank).map_err(|(_, error)| error)?;
                StagedThing::New { node, fresh }
            }
            Publication::Replace { .. } => StagedThing::Replacement(entry),
        };
        Ok((staged, view))
    }

    /// Recover a passive view of the currently admitted Thing at `key`.
    pub fn get(&self, key: &ConsumerThingKey) -> CoreResult<ConsumedThing> {
        let lookup = key.as_lookup();
        let registry = self.registry.borrow();
        let entry = self.find(&registry, lookup)?;
        Ok(ConsumedThing {
            identity: entry.identity.clone(),
            association: entry.association.handle(),
        })
    }

    /// Visit sorted live keys with an entry-time callback limit equal to the
    /// population at entry. A removed key may be skipped and a new higher key
    /// may appear within that limit. Callbacks may remove the current key.
    pub fn visit_keys(&self, mut f: impl FnMut(&ConsumerThingKey)) -> CoreResult<()> {
        if PUBLISHING.get() {
            return Err(CoreError::Lifecycle(context()));
        }
        let _turn = ManagementTurn::enter(&VISITING)?;
        let (mut current, limit) = {
            let registry = self.registry.borrow();
            if !self.active.get() {
                return Err(stale());
            }
            (registry.instances.first_key(), registry.instances.len())
        };
        for _ in 0..limit {
            let Some(key) = current else { break };
            f(&key.key);
            let registry = self.registry.borrow();
            current = registry.instances.next_key_after(key.key.as_lookup());
        }
        Ok(())
    }

    /// Return all currently admitted scoped keys in deterministic sorted order.
    pub fn list(&self) -> CoreResult<Vec<ConsumerThingKey>> {
        let registry = self.registry.borrow();
        if !self.active.get() {
            return Err(stale());
        }
        let len = registry.instances.len();
        let layout = core::alloc::Layout::array::<ConsumerThingKey>(len).map_err(|_| busy())?;
        self.bank.check_allocation(layout.size())?;
        let mut keys = Vec::new();
        keys.try_reserve_exact(len).map_err(|_| busy())?;
        registry.instances.try_visit_keys(|key| {
            let lookup = key.as_lookup();
            if let KeyLookup::PublicId(name) | KeyLookup::Alias(name) = lookup {
                self.bank.check_allocation(name.len())?;
            }
            keys.push(lookup.allocate()?);
            Ok(())
        })?;
        Ok(keys)
    }

    pub fn len(&self) -> usize {
        self.registry.borrow().instances.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Explicitly remove the currently admitted Thing at `key`. Fences new work
    /// immediately while already-accepted calls retain their original authority
    /// until retirement.
    pub fn remove(&self, key: &ConsumerThingKey) -> CoreResult<()> {
        self.remove_checked(key.as_lookup(), None)
    }

    /// Conditional removal conditioned on an original passive [`ConsumedThing`] view.
    pub fn remove_if_current(&self, expected: &ConsumedThing) -> CoreResult<()> {
        self.remove_checked(expected.key().as_lookup(), Some(expected))
    }

    fn remove_checked(
        &self,
        lookup: KeyLookup<'_>,
        expected: Option<&ConsumedThing>,
    ) -> CoreResult<()> {
        {
            let registry = self.registry.borrow();
            let entry = self.find_for_update(&registry, lookup, expected)?;
            assert!(entry.slot.is_some());
        }
        let (removed, retired_slot) = {
            let mut registry = self.registry.borrow_mut();
            let entry = registry.instances.get(lookup).unwrap();
            entry.owner.revoke();
            entry.association.fence();
            let mut node = registry.instances.remove(lookup).unwrap();
            let retired = registry.slots.release(node.value.slot.take().unwrap());
            (node, retired)
        };
        drop((removed, retired_slot));
        Ok(())
    }

    /// Atomically replace the currently admitted Thing at `key` with a newly
    /// qualified [`PreparedConsumerInterface`]. A failed candidate leaves the
    /// incumbent intact.
    ///
    /// When `key` is [`ConsumerThingKey::PublicId`], `interface.described_id()`
    /// must match that same public ID.
    pub fn replace(
        &self,
        key: &ConsumerThingKey,
        interface: &PreparedConsumerInterface,
        execution: &ConsumerExecutionRegistry,
    ) -> CoreResult<ConsumedThing> {
        self.replace_located(key, interface, execution)
            .map_err(ConsumerAdmitError::into_core)
    }

    /// Located variant of [`Self::replace`].
    pub fn replace_located(
        &self,
        key: &ConsumerThingKey,
        interface: &PreparedConsumerInterface,
        execution: &ConsumerExecutionRegistry,
    ) -> Result<ConsumedThing, ConsumerAdmitError> {
        let plan = self
            .plan_replace(key.as_lookup(), None, interface.described_id())
            .map_err(ConsumerAdmitError::Registration)?;
        self.qualify_and_publish(plan, interface, execution)
    }

    /// Conditional atomic replacement conditioned on an original view.
    pub fn replace_if_current(
        &self,
        expected: &ConsumedThing,
        interface: &PreparedConsumerInterface,
        execution: &ConsumerExecutionRegistry,
    ) -> CoreResult<ConsumedThing> {
        self.replace_if_current_located(expected, interface, execution)
            .map_err(ConsumerAdmitError::into_core)
    }

    /// Located variant of [`Self::replace_if_current`].
    pub fn replace_if_current_located(
        &self,
        expected: &ConsumedThing,
        interface: &PreparedConsumerInterface,
        execution: &ConsumerExecutionRegistry,
    ) -> Result<ConsumedThing, ConsumerAdmitError> {
        let plan = self
            .plan_replace(
                expected.key().as_lookup(),
                Some(expected),
                interface.described_id(),
            )
            .map_err(ConsumerAdmitError::Registration)?;
        self.qualify_and_publish(plan, interface, execution)
    }

    /// Atomically replace the currently admitted Thing at `key` using a
    /// worker-qualified whole-interface bundle. Rechecks live binding
    /// dependencies and `PublicId` correspondence before committing, preserving
    /// the incumbent and returning `qualified` intact on refusal.
    pub fn replace_qualified(
        &self,
        key: &ConsumerThingKey,
        qualified: QualifiedConsumerInterface,
    ) -> Result<ConsumedThing, BindingInputRejection<QualifiedConsumerInterface>> {
        self.replace_qualified_checked(key.as_lookup(), None, qualified)
    }

    /// Conditional atomic replacement using a worker-qualified whole-interface
    /// bundle.
    pub fn replace_qualified_if_current(
        &self,
        expected: &ConsumedThing,
        qualified: QualifiedConsumerInterface,
    ) -> Result<ConsumedThing, BindingInputRejection<QualifiedConsumerInterface>> {
        self.replace_qualified_checked(expected.key().as_lookup(), Some(expected), qualified)
    }

    fn replace_qualified_checked(
        &self,
        lookup: KeyLookup<'_>,
        expected: Option<&ConsumedThing>,
        qualified: QualifiedConsumerInterface,
    ) -> Result<ConsumedThing, BindingInputRejection<QualifiedConsumerInterface>> {
        let plan = match self.plan_replace(lookup, expected, qualified.described_id()) {
            Ok(plan) => plan,
            Err(error) => return Err(reject(qualified, error)),
        };
        self.publish_qualified(plan, qualified)
    }

    fn plan_replace<'a>(
        &self,
        lookup: KeyLookup<'a>,
        expected: Option<&ConsumedThing>,
        described_id: Option<&str>,
    ) -> CoreResult<Publication<'a>> {
        let registry = self.registry.borrow();
        let entry = self.find_for_update(&registry, lookup, expected)?;
        check_public_id_binding(lookup, described_id)?;
        let old = entry.identity.consumer.slot();
        let next = old.generation().checked_next().ok_or_else(invalid)?;
        Ok(Publication::Replace {
            lookup,
            incumbent: entry.identity.clone(),
            slot: ThingSlotId::new(old.slot(), next),
        })
    }

    /// Whole-owner shutdown passively fences every admitted Thing before any
    /// linked disposal runs.
    pub fn begin_close(&self) {
        self.active.set(false);
        let removed = {
            let mut registry = self.registry.borrow_mut();
            registry.instances.visit(|entry| {
                entry.owner.revoke();
                entry.association.fence();
            });
            core::mem::take(&mut *registry)
        };
        drop(removed);
    }

    pub fn is_closed(&self) -> bool {
        !self.active.get()
    }

    fn find<'a>(
        &self,
        registry: &'a ManagedRegistry,
        lookup: KeyLookup<'_>,
    ) -> CoreResult<&'a RegisteredThing> {
        if !self.active.get() {
            return Err(stale());
        }
        lookup.validate()?;
        registry
            .instances
            .get(lookup)
            .ok_or_else(|| CoreError::NotFound(context()))
    }

    fn find_for_update<'a>(
        &self,
        registry: &'a ManagedRegistry,
        lookup: KeyLookup<'_>,
        expected: Option<&ConsumedThing>,
    ) -> CoreResult<&'a RegisteredThing> {
        if expected.is_some_and(|e| !e.is_current()) {
            return Err(stale());
        }
        if !self.active.get() {
            return Err(stale());
        }
        lookup.validate()?;
        let entry = registry.instances.get(lookup).ok_or_else(|| {
            if expected.is_some() {
                stale()
            } else {
                CoreError::NotFound(context())
            }
        })?;
        if expected.is_some_and(|e| !Rc::ptr_eq(&e.identity, &entry.identity)) {
            return Err(stale());
        }
        Ok(entry)
    }

    fn allocate_key(&self, lookup: KeyLookup<'_>) -> CoreResult<Rc<RegisteredKey>> {
        lookup.validate()?;
        let header = core::mem::size_of::<RegisteredKey>() + 2 * core::mem::size_of::<usize>();
        let payload = match lookup {
            KeyLookup::Local(_) => 0,
            _ => lookup.work_len(),
        };
        self.bank.check_allocation(header.max(payload))?;
        let bytes = header + payload;
        let funding = self
            .bank
            .reserve(K::EngineLiveBytesGlobalMax, bytes as u64)
            .ok_or_else(busy)?;
        Ok(Rc::new(RegisteredKey {
            key: lookup.allocate()?,
            _funding: funding,
        }))
    }

    fn allocate_identity(
        &self,
        consumer: ConsumerInstanceRef,
        key: Rc<RegisteredKey>,
    ) -> CoreResult<Rc<InstanceIdentity>> {
        let bytes = core::mem::size_of::<InstanceIdentity>() + 2 * core::mem::size_of::<usize>();
        self.bank.check_allocation(bytes)?;
        let funding = self
            .bank
            .reserve(K::EngineLiveBytesGlobalMax, bytes as u64)
            .ok_or_else(busy)?;
        Ok(Rc::new(InstanceIdentity {
            consumer,
            key,
            calls: self.calls.clone(),
            _funding: funding,
        }))
    }
}

impl Drop for ConsumerOwner {
    fn drop(&mut self) {
        self.begin_close();
    }
}

#[cfg(test)]
mod slot_tests {
    use super::*;
    use clinkz_wot_foundation::{GatewayDefaultV1, StaticResourceProfile};

    #[test]
    fn exhausted_ticket_retires_without_wrap_and_free_list_disposal_is_iterative() {
        let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
        let mut slots = Slots {
            next: 1,
            free: None,
        };
        let ticket = Box::new(SlotTicket {
            id: ThingSlotId::new(SlotIndex::new(0), Generation::new(u32::MAX).unwrap()),
            next: None,
            _funding: bank
                .reserve(
                    K::EngineLiveBytesGlobalMax,
                    core::mem::size_of::<SlotTicket>() as u64,
                )
                .unwrap(),
        });
        drop(
            slots
                .release(ticket)
                .expect("do not wrap an exhausted generation"),
        );
        assert!(slots.free.is_none());
        assert_eq!(slots.plan().unwrap().id.slot().get(), 1);
        for i in 1..20_000 {
            let ticket = Box::new(SlotTicket {
                id: ThingSlotId::new(SlotIndex::new(i), Generation::INITIAL),
                next: None,
                _funding: bank
                    .reserve(
                        K::EngineLiveBytesGlobalMax,
                        core::mem::size_of::<SlotTicket>() as u64,
                    )
                    .unwrap(),
            });
            assert!(slots.release(ticket).is_none());
        }
        drop(slots);
        assert_eq!(bank.account(K::EngineLiveBytesGlobalMax).used(), 0);
    }
}
