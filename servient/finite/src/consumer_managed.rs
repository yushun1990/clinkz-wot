//! Atomic, source-free scoped Consumer Thing management.
//!
//! Each admitted Thing owns one complete qualified interface under one scoped
//! [`ConsumerThingKey`]. There is no empty-ID pre-registration step and no
//! per-Thing named configuration tree: actual worker qualification and backing
//! acquisition finish before one infallible local commit.
use super::*;
use alloc::boxed::Box;
use clinkz_wot_foundation::{WorkBudget, WorkClass as W};
use core::fmt;
#[path = "consumer_tree.rs"]
mod tree;
use tree::Tree;

const MAX_THING_ID_BYTES: usize = 2048;
const MAX_ALIAS_BYTES: usize = 256;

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

    fn to_owned(self) -> ConsumerThingKey {
        match self {
            Self::PublicId(s) => ConsumerThingKey::PublicId(Box::from(s)),
            Self::Alias(s) => ConsumerThingKey::Alias(Box::from(s)),
            Self::Local(n) => ConsumerThingKey::Local(n),
        }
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
    /// Scoped registration failed (invalid/duplicate key, owner closed/full,
    /// insufficient work budget, or backing limit).
    Registration(CoreError),
}

impl ConsumerAdmitError {
    pub fn core_error(&self) -> &CoreError {
        match self {
            Self::WorkerQualification { error, .. } | Self::Registration(error) => error,
        }
    }

    pub fn into_core(self) -> CoreError {
        match self {
            Self::WorkerQualification { error, .. } | Self::Registration(error) => error,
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

fn charge(budget: &mut WorkBudget, amount: u64) -> CoreResult<()> {
    if pay(budget, W::QueueOperations, amount) {
        Ok(())
    } else {
        Err(busy())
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

    /// Borrows the underlying passive finite association view.
    pub fn association(&self) -> &ConsumerAssociation {
        &self.association
    }

    pub fn read_property(
        &self,
        calls: &ConsumerCalls,
        name: &str,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.association.read_property(calls, name, deadline, now)
    }

    pub fn read_property_with_variables(
        &self,
        calls: &ConsumerCalls,
        name: &str,
        variables: &[(&str, &str)],
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.association
            .read_property_with_variables(calls, name, variables, deadline, now)
    }

    pub fn bind_property_read(&self, property: &str) -> CoreResult<ConsumerPropertyRead> {
        self.association.bind_property_read(property)
    }

    pub fn write_property(
        &self,
        calls: &ConsumerCalls,
        name: &str,
        input: Payload,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Payload>> {
        self.association
            .write_property(calls, name, input, deadline, now)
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
        self.association
            .write_property_with_variables(calls, name, input, variables, deadline, now)
    }

    pub fn read_all_properties(
        &self,
        calls: &ConsumerCalls,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.association.read_all_properties(calls, deadline, now)
    }

    pub fn read_multiple_properties(
        &self,
        calls: &ConsumerCalls,
        members: &[&str],
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.association
            .read_multiple_properties(calls, members, deadline, now)
    }

    pub fn write_all_properties(
        &self,
        calls: &ConsumerCalls,
        input: Payload,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Payload>> {
        self.association
            .write_all_properties(calls, input, deadline, now)
    }

    pub fn write_multiple_properties(
        &self,
        calls: &ConsumerCalls,
        input: Payload,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Payload>> {
        self.association
            .write_multiple_properties(calls, input, deadline, now)
    }

    pub fn invoke_action(
        &self,
        calls: &ConsumerCalls,
        name: &str,
        input: Option<Payload>,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Option<Payload>>> {
        self.association
            .invoke_action(calls, name, input, deadline, now)
    }

    pub fn query_all_actions(
        &self,
        calls: &ConsumerCalls,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.association.query_all_actions(calls, deadline, now)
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

impl ConsumerOwner {
    pub fn try_new(bank: Arc<HostResourceAccounts>, max_things: usize) -> CoreResult<Self> {
        if max_things == 0 {
            return Err(invalid());
        }
        Ok(Self {
            bank,
            max_things,
            active: Cell::new(true),
            registry: RefCell::new(ManagedRegistry::default()),
        })
    }

    /// Atomically qualify every prepared definition against actual execution
    /// workers and commit the complete Thing under `key`.
    pub fn admit(
        &self,
        key: ConsumerKeySpec<'_>,
        definitions: &[Arc<ConsumerDefinition>],
        execution: &ConsumerExecutionRegistry,
        budget: &mut WorkBudget,
    ) -> CoreResult<ConsumedThing> {
        self.admit_located(key, definitions, execution, budget)
            .map_err(ConsumerAdmitError::into_core)
    }

    /// Atomically qualify and admit a Thing, distinguishing actual-worker
    /// qualification failure (with definition index) from scoped registration
    /// failure.
    pub fn admit_located(
        &self,
        key: ConsumerKeySpec<'_>,
        definitions: &[Arc<ConsumerDefinition>],
        execution: &ConsumerExecutionRegistry,
        budget: &mut WorkBudget,
    ) -> Result<ConsumedThing, ConsumerAdmitError> {
        if definitions.is_empty() || definitions.len() > 128 {
            return Err(ConsumerAdmitError::Registration(invalid()));
        }
        let (lookup, plan, local_id) = self
            .plan_admit(key, definitions.len(), budget)
            .map_err(ConsumerAdmitError::Registration)?;

        // Qualify EVERY prepared definition against actual execution workers
        // OUTSIDE the registry borrow and BEFORE consuming any slot or key.
        let (bindings, funding) = execution
            .install_located(definitions, self.bank.clone())
            .map_err(|(definition_index, error)| ConsumerAdmitError::WorkerQualification {
                definition_index,
                error,
            })?;

        self.finish_admit(lookup, plan, local_id, bindings, funding, budget)
            .map_err(|rejection| ConsumerAdmitError::Registration(rejection.error().error().clone()))
    }

    /// Atomically admit a Thing from already-qualified bindings and their
    /// backing. Refusal returns the original bindings without modifying the
    /// owner.
    pub fn admit_bindings(
        &self,
        key: ConsumerKeySpec<'_>,
        bindings: Vec<ConsumerBinding>,
        funding: Vec<HostCapacityReservation>,
        budget: &mut WorkBudget,
    ) -> Result<ConsumedThing, BindingInputRejection<Vec<ConsumerBinding>>> {
        if bindings.is_empty() || bindings.len() > 128 {
            return Err(reject(bindings, invalid()));
        }
        let (lookup, plan, local_id) = match self.plan_admit(key, bindings.len(), budget) {
            Ok(planned) => planned,
            Err(error) => return Err(reject(bindings, error)),
        };
        self.finish_admit(lookup, plan, local_id, bindings, funding, budget)
    }

    fn plan_admit<'a>(
        &self,
        key: ConsumerKeySpec<'a>,
        definition_count: usize,
        budget: &mut WorkBudget,
    ) -> CoreResult<(KeyLookup<'a>, SlotPlan, Option<u64>)> {
        let registry = self.registry.borrow();
        if !self.active.get() {
            return Err(stale());
        }
        let (lookup, local_id) = match key {
            ConsumerKeySpec::PublicId(id) => (KeyLookup::PublicId(id), None),
            ConsumerKeySpec::Alias(alias) => (KeyLookup::Alias(alias), None),
            ConsumerKeySpec::AllocateLocal => {
                if registry.next_local == u64::MAX {
                    return Err(busy());
                }
                (KeyLookup::Local(registry.next_local), Some(registry.next_local))
            }
        };
        lookup.validate()?;
        registry.instances.lookup_work(lookup, budget)?;
        if registry.instances.get(lookup).is_some() {
            return Err(invalid());
        }
        if registry.instances.len() == self.max_things {
            return Err(busy());
        }
        registry.instances.mutation_work(lookup, budget)?;
        charge(budget, 8)?;
        if !pay(budget, W::CleanupItems, definition_count as u64 + 2) {
            return Err(busy());
        }
        let plan = registry.slots.plan()?;
        Ok((lookup, plan, local_id))
    }

    fn finish_admit(
        &self,
        lookup: KeyLookup<'_>,
        plan: SlotPlan,
        local_id: Option<u64>,
        bindings: Vec<ConsumerBinding>,
        funding: Vec<HostCapacityReservation>,
        budget: &mut WorkBudget,
    ) -> Result<ConsumedThing, BindingInputRejection<Vec<ConsumerBinding>>> {
        let key = match self.allocate_key(lookup, budget) {
            Ok(key) => key,
            Err(error) => return Err(reject(bindings, error)),
        };
        let fresh = if plan.fresh {
            if !pay(budget, W::CleanupItems, 1) {
                return Err(reject(bindings, busy()));
            }
            let Some(ticket_funding) = self.bank.reserve(
                K::EngineLiveBytesGlobalMax,
                core::mem::size_of::<SlotTicket>() as u64,
            ) else {
                return Err(reject(bindings, busy()));
            };
            Some(Box::new(SlotTicket {
                id: plan.id,
                next: None,
                _funding: ticket_funding,
            }))
        } else {
            None
        };
        let owner = match ConsumerInstance::try_new_funded(plan.id, &self.bank) {
            Ok(owner) => owner,
            Err(error) => return Err(reject(bindings, error)),
        };
        let identity = match self.allocate_identity(owner.reference(), key.clone()) {
            Ok(identity) => identity,
            Err(error) => return Err(reject(bindings, error)),
        };
        let assoc_bank = bindings[0].bank().clone();
        let association = match StandaloneConsumerAssociation::try_new(
            owner.reference(),
            bindings,
            funding,
            assoc_bank,
        ) {
            Ok(association) => association,
            Err(rejection) => {
                let ((bindings, _funding), op_err) = rejection.into_parts();
                return Err(BindingInputRejection::new(bindings, op_err));
            }
        };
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
        let mut node = match Tree::prepare(key, entry, &self.bank) {
            Ok(node) => node,
            Err(entry) => {
                drop(entry);
                return Err(reject(Vec::new(), busy()));
            }
        };

        // Re-verify preconditions under borrow_mut before the single infallible
        // commit in case a linked callback mutated or closed the owner during
        // worker qualification.
        let commit_error = {
            let mut registry = self.registry.borrow_mut();
            if !self.active.get() {
                Some(stale())
            } else if registry.instances.len() >= self.max_things {
                Some(busy())
            } else if registry.instances.get(lookup).is_some() {
                Some(invalid())
            } else if !registry.slots.matches(plan)
                || local_id.is_some_and(|expected| registry.next_local != expected)
            {
                Some(stale())
            } else {
                if local_id.is_some() {
                    registry.next_local += 1;
                }
                node.value.slot = Some(registry.slots.take(plan, fresh));
                registry.instances.insert_absent(node);
                return Ok(view);
            }
        };
        // Drop provisional backing OUTSIDE registry borrow.
        drop((node, fresh, view));
        Err(reject(Vec::new(), commit_error.unwrap()))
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

    /// Visit every currently admitted scoped key in sorted order without
    /// allocating a result vector.
    pub fn visit_keys(&self, f: impl FnMut(&ConsumerThingKey)) -> CoreResult<()> {
        let registry = self.registry.borrow();
        if !self.active.get() {
            return Err(stale());
        }
        registry.instances.visit_keys(f);
        Ok(())
    }

    /// Return all currently admitted scoped keys in deterministic sorted order.
    pub fn list(&self) -> CoreResult<Vec<ConsumerThingKey>> {
        let registry = self.registry.borrow();
        if !self.active.get() {
            return Err(stale());
        }
        let mut keys = Vec::new();
        keys.try_reserve_exact(registry.instances.len())
            .map_err(|_| busy())?;
        registry.instances.visit_keys(|k| keys.push(k.clone()));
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
    pub fn remove(&self, key: &ConsumerThingKey, budget: &mut WorkBudget) -> CoreResult<()> {
        self.remove_checked(key.as_lookup(), None, budget)
    }

    /// Conditional removal conditioned on an original passive [`ConsumedThing`] view.
    pub fn remove_if_current(
        &self,
        expected: &ConsumedThing,
        budget: &mut WorkBudget,
    ) -> CoreResult<()> {
        self.remove_checked(expected.key().as_lookup(), Some(expected), budget)
    }

    fn remove_checked(
        &self,
        lookup: KeyLookup<'_>,
        expected: Option<&ConsumedThing>,
        budget: &mut WorkBudget,
    ) -> CoreResult<()> {
        {
            let registry = self.registry.borrow();
            let entry = self.find_for_update(&registry, lookup, expected, budget)?;
            registry.instances.mutation_work(lookup, budget)?;
            registry.instances.lookup_work(lookup, budget)?;
            charge(budget, 8)?;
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

    /// Atomically replace the currently admitted Thing at `key` with newly
    /// qualified definitions. A failed candidate leaves the incumbent intact.
    pub fn replace(
        &self,
        key: &ConsumerThingKey,
        definitions: &[Arc<ConsumerDefinition>],
        execution: &ConsumerExecutionRegistry,
        budget: &mut WorkBudget,
    ) -> CoreResult<ConsumedThing> {
        self.replace_located(key, definitions, execution, budget)
            .map_err(ConsumerAdmitError::into_core)
    }

    /// Located variant of [`Self::replace`].
    pub fn replace_located(
        &self,
        key: &ConsumerThingKey,
        definitions: &[Arc<ConsumerDefinition>],
        execution: &ConsumerExecutionRegistry,
        budget: &mut WorkBudget,
    ) -> Result<ConsumedThing, ConsumerAdmitError> {
        self.replace_definitions_checked(key.as_lookup(), None, definitions, execution, budget)
    }

    /// Conditional atomic replacement conditioned on an original view.
    pub fn replace_if_current(
        &self,
        expected: &ConsumedThing,
        definitions: &[Arc<ConsumerDefinition>],
        execution: &ConsumerExecutionRegistry,
        budget: &mut WorkBudget,
    ) -> CoreResult<ConsumedThing> {
        self.replace_if_current_located(expected, definitions, execution, budget)
            .map_err(ConsumerAdmitError::into_core)
    }

    /// Located variant of [`Self::replace_if_current`].
    pub fn replace_if_current_located(
        &self,
        expected: &ConsumedThing,
        definitions: &[Arc<ConsumerDefinition>],
        execution: &ConsumerExecutionRegistry,
        budget: &mut WorkBudget,
    ) -> Result<ConsumedThing, ConsumerAdmitError> {
        self.replace_definitions_checked(
            expected.key().as_lookup(),
            Some(expected),
            definitions,
            execution,
            budget,
        )
    }

    fn replace_definitions_checked(
        &self,
        lookup: KeyLookup<'_>,
        expected: Option<&ConsumedThing>,
        definitions: &[Arc<ConsumerDefinition>],
        execution: &ConsumerExecutionRegistry,
        budget: &mut WorkBudget,
    ) -> Result<ConsumedThing, ConsumerAdmitError> {
        if definitions.is_empty() || definitions.len() > 128 {
            return Err(ConsumerAdmitError::Registration(invalid()));
        }
        let (incumbent_identity, key_rc, next_slot) = self
            .plan_replace(lookup, expected, definitions.len(), budget)
            .map_err(ConsumerAdmitError::Registration)?;

        // Qualify replacement definitions OUTSIDE registry borrow. Failure
        // leaves the incumbent completely untouched and live.
        let (bindings, funding) = execution
            .install_located(definitions, self.bank.clone())
            .map_err(|(definition_index, error)| ConsumerAdmitError::WorkerQualification {
                definition_index,
                error,
            })?;

        self.finish_replace(lookup, incumbent_identity, key_rc, next_slot, bindings, funding)
            .map_err(|rejection| ConsumerAdmitError::Registration(rejection.error().error().clone()))
    }

    /// Atomically replace the currently admitted Thing at `key` using
    /// pre-qualified bindings.
    pub fn replace_bindings(
        &self,
        key: &ConsumerThingKey,
        bindings: Vec<ConsumerBinding>,
        funding: Vec<HostCapacityReservation>,
        budget: &mut WorkBudget,
    ) -> Result<ConsumedThing, BindingInputRejection<Vec<ConsumerBinding>>> {
        self.replace_bindings_checked(key.as_lookup(), None, bindings, funding, budget)
    }

    /// Conditional atomic replacement using pre-qualified bindings.
    pub fn replace_bindings_if_current(
        &self,
        expected: &ConsumedThing,
        bindings: Vec<ConsumerBinding>,
        funding: Vec<HostCapacityReservation>,
        budget: &mut WorkBudget,
    ) -> Result<ConsumedThing, BindingInputRejection<Vec<ConsumerBinding>>> {
        self.replace_bindings_checked(
            expected.key().as_lookup(),
            Some(expected),
            bindings,
            funding,
            budget,
        )
    }

    fn replace_bindings_checked(
        &self,
        lookup: KeyLookup<'_>,
        expected: Option<&ConsumedThing>,
        bindings: Vec<ConsumerBinding>,
        funding: Vec<HostCapacityReservation>,
        budget: &mut WorkBudget,
    ) -> Result<ConsumedThing, BindingInputRejection<Vec<ConsumerBinding>>> {
        if bindings.is_empty() || bindings.len() > 128 {
            return Err(reject(bindings, invalid()));
        }
        let (incumbent_identity, key_rc, next_slot) =
            match self.plan_replace(lookup, expected, bindings.len(), budget) {
                Ok(planned) => planned,
                Err(error) => return Err(reject(bindings, error)),
            };
        self.finish_replace(lookup, incumbent_identity, key_rc, next_slot, bindings, funding)
    }

    fn plan_replace(
        &self,
        lookup: KeyLookup<'_>,
        expected: Option<&ConsumedThing>,
        definition_count: usize,
        budget: &mut WorkBudget,
    ) -> CoreResult<(Rc<InstanceIdentity>, Rc<RegisteredKey>, ThingSlotId)> {
        let registry = self.registry.borrow();
        let entry = self.find_for_update(&registry, lookup, expected, budget)?;
        let old = entry.identity.consumer.slot();
        let next_gen = old.generation().checked_next().ok_or_else(invalid)?;
        registry.instances.lookup_work(lookup, budget)?;
        charge(budget, 8)?;
        if !pay(budget, W::CleanupItems, definition_count as u64 + 2) {
            return Err(busy());
        }
        Ok((
            entry.identity.clone(),
            entry.identity.key.clone(),
            ThingSlotId::new(old.slot(), next_gen),
        ))
    }

    fn finish_replace(
        &self,
        lookup: KeyLookup<'_>,
        incumbent_identity: Rc<InstanceIdentity>,
        key_rc: Rc<RegisteredKey>,
        next_slot: ThingSlotId,
        bindings: Vec<ConsumerBinding>,
        funding: Vec<HostCapacityReservation>,
    ) -> Result<ConsumedThing, BindingInputRejection<Vec<ConsumerBinding>>> {
        let owner = match ConsumerInstance::try_new_funded(next_slot, &self.bank) {
            Ok(owner) => owner,
            Err(error) => return Err(reject(bindings, error)),
        };
        let identity = match self.allocate_identity(owner.reference(), key_rc) {
            Ok(identity) => identity,
            Err(error) => return Err(reject(bindings, error)),
        };
        let assoc_bank = bindings[0].bank().clone();
        let association = match StandaloneConsumerAssociation::try_new(
            owner.reference(),
            bindings,
            funding,
            assoc_bank,
        ) {
            Ok(association) => association,
            Err(rejection) => {
                let ((bindings, _funding), op_err) = rejection.into_parts();
                return Err(BindingInputRejection::new(bindings, op_err));
            }
        };
        let view = ConsumedThing {
            identity: identity.clone(),
            association: association.handle(),
        };
        let candidate = RegisteredThing {
            owner,
            association,
            identity,
            slot: None,
        };
        let removed = {
            let mut registry = self.registry.borrow_mut();
            if !self.active.get() {
                drop(registry);
                drop((candidate, view));
                return Err(reject(Vec::new(), stale()));
            }
            let Some(entry) = registry.instances.get_mut(lookup) else {
                drop(registry);
                drop((candidate, view));
                return Err(reject(Vec::new(), stale()));
            };
            if !Rc::ptr_eq(&entry.identity, &incumbent_identity) {
                drop(registry);
                drop((candidate, view));
                return Err(reject(Vec::new(), stale()));
            }
            entry.owner.revoke();
            entry.association.fence();
            let mut old = core::mem::replace(entry, candidate);
            let mut slot = old.slot.take().unwrap();
            slot.id = next_slot;
            entry.slot = Some(slot);
            old
        };
        drop(removed);
        Ok(view)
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
        budget: &mut WorkBudget,
    ) -> CoreResult<&'a RegisteredThing> {
        if expected.is_some_and(|e| !e.is_current()) {
            return Err(stale());
        }
        if !self.active.get() {
            return Err(stale());
        }
        lookup.validate()?;
        registry.instances.lookup_work(lookup, budget)?;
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

    fn allocate_key(
        &self,
        lookup: KeyLookup<'_>,
        budget: &mut WorkBudget,
    ) -> CoreResult<Rc<RegisteredKey>> {
        lookup.validate()?;
        charge(budget, lookup.work_len() as u64 + 1)?;
        if !pay(budget, W::CleanupItems, 1) {
            return Err(busy());
        }
        let bytes = core::mem::size_of::<RegisteredKey>()
            + 2 * core::mem::size_of::<usize>()
            + lookup.work_len();
        let funding = self
            .bank
            .reserve(K::EngineLiveBytesGlobalMax, bytes as u64)
            .ok_or_else(busy)?;
        Ok(Rc::new(RegisteredKey {
            key: lookup.to_owned(),
            _funding: funding,
        }))
    }

    fn allocate_identity(
        &self,
        consumer: ConsumerInstanceRef,
        key: Rc<RegisteredKey>,
    ) -> CoreResult<Rc<InstanceIdentity>> {
        let funding = self
            .bank
            .reserve(
                K::EngineLiveBytesGlobalMax,
                (core::mem::size_of::<InstanceIdentity>() + 2 * core::mem::size_of::<usize>())
                    as u64,
            )
            .ok_or_else(busy)?;
        Ok(Rc::new(InstanceIdentity {
            consumer,
            key,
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
