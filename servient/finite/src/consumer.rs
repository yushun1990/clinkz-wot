//! Manually driven finite Consumer calls. This module depends only on Core and
//! Foundation. Notification establishment/data/stop has a separate owner/API.
use super::{ConsumerObserver, ConsumerOwned, ConsumerTurn};
use alloc::{rc::Rc, sync::Arc, vec::Vec};
pub use clinkz_wot_core::consumer::{PreparedConsumerInterface, QualifiedConsumerInterface};
use clinkz_wot_core::execution::{FiniteCallDriver, FiniteCallState, NativeProgress};
use clinkz_wot_core::thing::AffordanceSite;
use clinkz_wot_core::{consumer::*, host_accounts::*, *};
use clinkz_wot_foundation::{Generation, MonotonicInstant, ResourceKind as K, SlotIndex};
use core::{
    cell::{Cell, RefCell},
    cmp::Ordering,
    task::{Context, Poll},
};

const MAX_CALLS: usize = 32;

enum CallInput<'a> {
    Value(Option<Payload>),
    Members(&'a [&'a str]),
}

impl CallInput<'_> {
    fn reject(self, error: CoreError) -> BindingInputRejection<Option<Payload>> {
        reject(
            match self {
                Self::Value(input) => input,
                Self::Members(_) => None,
            },
            error,
        )
    }
}

struct Definition {
    input: ConsumerOwned<ConsumerBinding>,
    _funding: HostCapacityReservation,
}
impl Definition {
    fn from_installed(definition: ConsumerBinding, funding: HostCapacityReservation) -> Self {
        Self {
            input: ConsumerOwned::new(definition),
            _funding: funding,
        }
    }
    fn into_installed(self) -> ConsumerBinding {
        self.input.into_inner()
    }
    fn matches(&self, target: AffordanceSite<'_>, operation: Operation) -> bool {
        self.input.operation() == operation
            && match (self.input.affordance(), target) {
                (AffordanceTarget::Thing, AffordanceSite::Thing) => true,
                (AffordanceTarget::Property(a), AffordanceSite::Property(b))
                | (AffordanceTarget::Action(a), AffordanceSite::Action(b)) => a.as_ref() == b,
                _ => false,
            }
    }
    fn binding(&self) -> BindingRegistrationIdentity {
        self.input.execution().identity()
    }
    fn resources(&self) -> BindingResourceDeclarations {
        self.input.execution().resources()
    }
    fn configuration(&self) -> ConsumerBindingConfiguration {
        self.input.definition().configuration()
    }
    fn data_policy(&self) -> ConsumerDataPolicy {
        self.input.data_policy()
    }
    fn check_dependencies(&self) -> CoreResult<()> {
        self.input.check_dependencies()
    }
    fn check_current(
        &self,
        consumer: &ConsumerInstanceRef,
        selection: Option<collection::PropertySelection>,
        destination: &str,
    ) -> CoreResult<()> {
        if !consumer.is_current() {
            return Err(stale());
        }
        self.check_dependencies()?;
        if let (
            ConsumerFiniteSchemas::WriteAllProperties(schema)
            | ConsumerFiniteSchemas::WriteMultipleProperties(schema),
            Some(selected),
        ) = (self.input.definition().content().schemas(), selection)
        {
            self.input.access().authorize_property_write(
                consumer,
                self.binding(),
                destination,
                self.input.operation(),
                (schema, selected),
            )?;
        } else {
            self.input.access().authorize_instance(
                consumer,
                self.binding(),
                destination,
                self.input.operation(),
            )?;
        }
        if !consumer.is_current() {
            return Err(stale());
        }
        // Permission can invalidate any captured dependency through interior
        // state. Every caller, including final admission and validated/unread
        // result handoff, needs the observations made after that callback.
        self.check_dependencies()
    }
    fn validate(
        &self,
        output: &InteractionOutput,
        selection: Option<collection::PropertySelection>,
    ) -> CoreResult<()> {
        let invalid_response = || {
            CoreError::Validation(
                ErrorContext::new(ErrorPhase::Validate, RetryClass::Never)
                    .with_operation(self.input.operation()),
            )
        };
        let content = self.input.definition().content();
        if let Err(error) = content
            .response_shape()
            .validate(output.metadata().response_selection(), output.view())
        {
            return Err(error);
        }
        let response = content
            .responses()
            .and_then(|r| r.get(output.metadata().response_selection()));
        let has_output = response
            .is_some_and(|r| matches!(r.data, execution::responses::ResponseData::Value(_)))
            || content.schemas().has_output();
        if output.data().is_some() != has_output {
            return Err(invalid_response());
        }
        if let Some(report) = output.metadata().property_write_report() {
            let selected = match (self.input.definition().content().schemas(), selection) {
                (ConsumerFiniteSchemas::WriteAllProperties(schema), _) => schema.all(),
                (ConsumerFiniteSchemas::WriteMultipleProperties(_), Some(s)) => s,
                _ => return Err(invalid_response()),
            };
            if let Err(error) = report.validate_selection(selected) {
                return Err(error);
            }
        }
        // An absent data role has no decoding work. Preserve empty finite
        // Action/Write completion without entering the codec.
        if !has_output {
            return Ok(());
        }
        self.input.check_dependencies()?;
        if output
            .data()
            .is_some_and(|p| p.body.len() as u64 > self.data_policy().body_bytes)
        {
            return Err(invalid_response());
        }
        if let Some(p) = output.data() {
            if response.is_some_and(|r| r.content_type.as_ref() != p.content_type.as_str())
                || p.content_coding.is_some()
            {
                return Err(invalid_response());
            }
        }
        match response.map(|r| &r.data) {
            Some(execution::responses::ResponseData::Value(schema)) => {
                self.input.data().validate(schema, output.data().unwrap())
            }
            _ => content
                .schemas()
                .validate_output(self.input.data(), selection, output.data()),
        }
    }
    fn validate_payload(
        &self,
        payload: Option<&Payload>,
    ) -> CoreResult<Option<collection::PropertySelection>> {
        match (self.input.definition().content().schemas().input(), payload) {
            (None, None) => Ok(None),
            (Some(_), Some(payload))
                if payload.body.len() as u64 <= self.data_policy().body_bytes
                    && payload.content_type == self.input.definition().request_media() =>
            {
                self.input.check_dependencies()?;
                self.input
                    .definition()
                    .content()
                    .schemas()
                    .validate_input_selection(self.input.data(), Some(payload))
            }
            _ => Err(invalid()),
        }
    }
    fn start(
        &self,
        control: &CallControl,
        input: Option<Payload>,
        variables: &[(&str, &str)],
        destination: &OutboundDestination,
        deadline: Option<Deadline>,
    ) -> Result<
        HostBindingCallBox<CoreResult<InteractionOutput>>,
        BindingInputRejection<Option<Payload>>,
    > {
        let current = control
            .check_admission()
            .and_then(|()| self.check_dependencies());
        if let Err(error) = current {
            return Err(BindingInputRejection::new(
                input,
                BindingOperationalError::new(error),
            ));
        }
        let request = OutboundRequest::finite(
            self.input.artifact_ref(),
            self.input.operation(),
            input,
            variables
                .iter()
                .map(|(n, v)| ((*n).into(), (*v).into()))
                .collect(),
            deadline,
        )?;
        let security = match self.input.access().outbound_security(
            &control.association.consumer,
            self.binding(),
            destination,
            self.input.operation(),
            self.input.definition().content().security(),
        ) {
            Ok(capability) => capability,
            Err(error) => {
                return Err(BindingInputRejection::new(
                    request.into_input(),
                    BindingOperationalError::new(error),
                ));
            }
        };
        // Issuance can revoke the association/work owner or advance its saved
        // control time as well as invalidate credentials/services. Refuse while
        // the complete original request is recoverable, before native acceptance.
        let current = control
            .check_admission()
            .and_then(|()| self.check_dependencies());
        if let Err(error) = current {
            return Err(BindingInputRejection::new(
                request.into_input(),
                BindingOperationalError::new(error),
            ));
        }
        let request = request
            .with_destination(destination.clone())
            .with_security(security)
            .with_responses(self.input.definition().content().response_shape());
        self.input.start_finite(request).map_err(|e| {
            let (request, error) = e.into_parts();
            BindingInputRejection::new(request.into_input(), error)
        })
    }
}

/// A non-revoking view of checked mappings and original instance authority.
/// Cloning or dropping this view never closes its association. Its actual owner
/// is a `ConsumerOwner` registration or a `StandaloneConsumerAssociation`.
/// Supply independent `ConsumerCalls` at each admission.
///
/// A view has no lifecycle API:
/// ```compile_fail
/// use clinkz_wot_servient_finite::consumer::ConsumerAssociation;
/// fn revoke(view: &ConsumerAssociation) { view.begin_close(); }
/// ```
/// Nor can it be converted back into a revoking owner:
/// ```compile_fail
/// use clinkz_wot_servient_finite::consumer::{ConsumerAssociation, StandaloneConsumerAssociation};
/// fn recover(view: ConsumerAssociation) -> StandaloneConsumerAssociation { view }
/// ```
#[derive(Clone)]
pub struct ConsumerAssociation {
    state: Rc<Association>,
}

/// One selected Property Read bound to its original association. Retains no
/// unselected mappings and grants no lasting permission. Drop is passive;
/// removing/replacing the association or parent fences this handle and its work.
pub struct ConsumerPropertyRead {
    authority: Rc<AssociationAuthority>,
    definition: Arc<Definition>,
    bank: Arc<HostResourceAccounts>,
    destination: Option<OutboundDestination>,
    _funding: Vec<HostCapacityReservation>,
}
impl ConsumerPropertyRead {
    pub fn read(
        &self,
        calls: &ConsumerCalls,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.read_with_variables(calls, &[], deadline, now)
    }

    /// Variable operands remain per-interaction data; the Binding resolves
    /// their actual destination before fresh authorization and native entry.
    pub fn read_with_variables(
        &self,
        calls: &ConsumerCalls,
        variables: &[(&str, &str)],
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        let mut turn = ConsumerTurn::enter()?;
        ConsumerAssociation::start_selected(
            &mut turn,
            &self.authority,
            self.definition.clone(),
            self.bank.clone(),
            self.destination.as_ref(),
            calls,
            CallInput::Value(None),
            variables,
            deadline,
            now,
        )
        .map_err(|e| e.error().error().clone())
    }
}
struct Association {
    authority: Rc<AssociationAuthority>,
    mappings: RefCell<Option<AssociationMappings>>,
    _funding: HostCapacityReservation,
}
struct AssociationMappings {
    definitions: Vec<Arc<Definition>>,
    bank: Arc<HostResourceAccounts>,
    input_funding: Vec<HostCapacityReservation>,
    _association_funding: Vec<HostCapacityReservation>,
}
// Retained by calls without retaining unselected mappings or the facade.
struct AssociationAuthority {
    consumer: ConsumerInstanceRef,
    active: Cell<bool>,
    _funding: Vec<HostCapacityReservation>,
}
impl AssociationAuthority {
    fn current(&self) -> bool {
        self.active.get() && self.consumer.is_current()
    }
}

/// Move-only standalone association authority for low-level composition.
/// `handle()` returns a non-revoking view. Registration consumes this owner;
/// neither a managed view nor a reference can recover its revocation power.
/// Close/Drop passively fences, then releases unselected mappings. Applications
/// must schedule funded call/work-owner progress even with silent native I/O.
pub struct StandaloneConsumerAssociation {
    association: ConsumerAssociation,
}
impl core::ops::Deref for StandaloneConsumerAssociation {
    type Target = ConsumerAssociation;
    fn deref(&self) -> &ConsumerAssociation {
        &self.association
    }
}

/// Explicit, caller-driven finite capacity, independent of logical registrations.
/// One owner may serve many associations; each association may use several owners.
/// The application drives native readiness and maintenance with its monotonic clock.
/// Logical deadlines do not install timers, and native wakes alone do not cover
/// passive removal or handle abandonment. Explicit close retains cleanup access.
/// Actual facade loss locally disposes abandoned work outside registry borrows;
/// surviving handles retain their own progress and original settlements.
pub struct ConsumerCalls {
    state: Rc<State>,
}
struct State {
    bank: Arc<HostResourceAccounts>,
    active: Cell<bool>,
    controller_present: Cell<bool>,
    registry: RefCell<Registry>,
    // Last to drop, after calls and their native/result backing.
    _funding: Vec<HostCapacityReservation>,
}
struct Registry {
    slots: Vec<Slot>,
    sequence: u64,
    next_slot: usize,
}
// Inline slots are prepaid at construction; boxing each active call would add
// an allocation/retirement edge to checkout. Vacant slots retain that capacity.
#[allow(clippy::large_enum_variant)]
enum Slot {
    Vacant,
    Reserved {
        sequence: u64,
        control: Option<Rc<CallControl>>,
    },
    Ready(Call),
}
impl Slot {
    fn control(&self) -> Option<&Rc<CallControl>> {
        match self {
            Self::Vacant => None,
            Self::Reserved { control, .. } => control.as_ref(),
            Self::Ready(call) => Some(&call.work.control),
        }
    }
}

/// Control remains reachable while the complete call is outside the registry.
/// Recording a cause is passive; waking and destroying wakers happen separately.
struct CallControl {
    association: Rc<AssociationAuthority>,
    cause: RefCell<Option<CoreError>>,
    deadline: Deadline,
    last_time: Cell<MonotonicInstant>,
    abandoned: Cell<bool>,
    observer: ConsumerObserver,
    _funding: HostCapacityReservation,
}
impl CallControl {
    fn new(
        bank: &Arc<HostResourceAccounts>,
        association: Rc<AssociationAuthority>,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<Rc<Self>> {
        let bytes = (core::mem::size_of::<Self>() + 2 * core::mem::size_of::<usize>()) as u64;
        let funding = bank
            .reserve(K::EngineLiveBytesGlobalMax, bytes)
            .ok_or_else(busy)?;
        Ok(Rc::new(Self {
            association,
            cause: RefCell::new(None),
            deadline,
            last_time: Cell::new(now),
            abandoned: Cell::new(false),
            observer: ConsumerObserver::default(),
            _funding: funding,
        }))
    }
    fn record(&self, cause: CoreError) {
        // A passive association close/revoke must win over later cancellation,
        // even when no progress callback has observed that close yet.
        let cause = if self.association.current() {
            cause
        } else {
            stale()
        };
        self.cause.borrow_mut().get_or_insert(cause);
    }
    fn cause(&self) -> Option<CoreError> {
        self.cause.borrow().clone()
    }
    fn check_admission(&self) -> CoreResult<()> {
        // Work-owner close records every original control, including a reserved
        // admission, before notifying callbacks. Preserve the first cause even
        // when the parent is still current.
        if let Some(cause) = self.cause() {
            return Err(cause);
        }
        if !self.association.current() {
            return Err(stale());
        }
        Ok(())
    }
    // Latch expiry at entry so later cancellation cannot replace it.
    fn observe_time(&self, now: MonotonicInstant) {
        match now.checked_cmp(self.last_time.get()) {
            Some(Ordering::Equal | Ordering::Greater) => {
                self.last_time.set(now);
                match self.deadline.checked_is_elapsed_at(now) {
                    Some(true) => self.record(CoreError::TimedOut(context())),
                    None => self.record(clock_error()),
                    Some(false) => {}
                }
            }
            _ => self.record(clock_error()),
        }
    }
}

/// Admission and checkout borrow the execution turn for the life of the lease.
/// Unwinding restores the original call outside linked callbacks.
struct SlotLease<'a> {
    state: &'a State,
    index: usize,
    sequence: u64,
    call: Option<Call>,
}
impl State {
    fn current(&self) -> bool {
        self.active.get()
    }
    fn reserve_slot<'a>(&'a self, _turn: &'a mut ConsumerTurn) -> CoreResult<SlotLease<'a>> {
        let mut registry = self.registry.borrow_mut();
        let index = registry
            .slots
            .iter()
            .position(|s| matches!(s, Slot::Vacant))
            .ok_or_else(busy)?;
        let sequence = registry.sequence.checked_add(1).ok_or_else(busy)?;
        registry.sequence = sequence;
        registry.slots[index] = Slot::Reserved {
            sequence,
            control: None,
        };
        Ok(SlotLease {
            state: self,
            index,
            sequence,
            call: None,
        })
    }
    fn checkout<'a>(
        &'a self,
        _turn: &'a mut ConsumerTurn,
        index: usize,
        original: Option<u64>,
    ) -> Option<SlotLease<'a>> {
        let mut registry = self.registry.borrow_mut();
        let slot = &mut registry.slots[index];
        let Slot::Ready(call) = slot else { return None };
        let sequence = call.work.sequence;
        if original.is_some_and(|expected| expected != sequence) {
            return None;
        }
        let reserved = Slot::Reserved {
            sequence,
            control: Some(call.work.control.clone()),
        };
        let Slot::Ready(call) = core::mem::replace(slot, reserved) else {
            unreachable!()
        };
        Some(SlotLease {
            state: self,
            index,
            sequence,
            call: Some(call),
        })
    }
    fn revoke(&self) {
        self.active.set(false);
        // First record every original cause without calling linked code. A
        // reentrant wake cannot make sibling cancellation win over this close.
        {
            let registry = self.registry.borrow();
            for control in registry.slots.iter().filter_map(Slot::control) {
                control.record(stale());
            }
        }
    }
    fn close(&self) {
        let _turn = ConsumerTurn::scope();
        self.revoke();
        let count = self.registry.borrow().slots.len();
        for index in 0..count {
            let control = self.registry.borrow().slots[index].control().cloned();
            if let Some(control) = control {
                control.observer.wake();
            }
        }
    }
    fn abort_slot(&self, index: usize, sequence: Option<u64>) {
        if self.controller_present.get() {
            return;
        }
        let removed = {
            let mut registry = self.registry.borrow_mut();
            match &registry.slots[index] {
                Slot::Ready(call)
                    if call.work.control.abandoned.get()
                        && sequence.is_none_or(|s| s == call.work.sequence) =>
                {
                    Some(core::mem::replace(&mut registry.slots[index], Slot::Vacant))
                }
                _ => None,
            }
        };
        // Complete original owner, including its native work and accounts.
        // A reentrant destructor sees an already vacant slot and closed store.
        drop(removed);
    }
    fn abort_abandoned(&self) {
        let mut sweep = AbortSweep {
            state: self,
            next: 0,
            count: self.registry.borrow().slots.len(),
        };
        sweep.run();
    }
}
struct AbortSweep<'a> {
    state: &'a State,
    next: usize,
    count: usize,
}
impl AbortSweep<'_> {
    fn run(&mut self) {
        while self.next < self.count {
            let index = self.next;
            self.next += 1;
            self.state.abort_slot(index, None);
        }
    }
}
impl Drop for AbortSweep<'_> {
    fn drop(&mut self) {
        self.run();
    }
}
impl SlotLease<'_> {
    fn attach(&self, control: Rc<CallControl>) {
        let mut registry = self.state.registry.borrow_mut();
        let Slot::Reserved { control: slot, .. } = &mut registry.slots[self.index] else {
            unreachable!()
        };
        *slot = Some(control);
    }
    fn take(mut self) -> Call {
        self.call.take().unwrap()
    }
}
impl Drop for SlotLease<'_> {
    fn drop(&mut self) {
        let abort = !self.state.controller_present.get()
            && self
                .call
                .as_ref()
                .is_some_and(|call| call.work.control.abandoned.get());
        let aborted = if abort { self.call.take() } else { None };
        let replacement = self.call.take().map_or(Slot::Vacant, Slot::Ready);
        let old = {
            let mut registry = self.state.registry.borrow_mut();
            core::mem::replace(&mut registry.slots[self.index], replacement)
        };
        let Slot::Reserved { sequence, .. } = old else {
            unreachable!()
        };
        debug_assert_eq!(sequence, self.sequence);
        drop(aborted);
    }
}
struct Call {
    progress: FiniteCallState,
    work: CallWork,
}
struct CallWork {
    consumer: ConsumerInstanceRef,
    control: Rc<CallControl>,
    effect: ConsumerEffect,
    sequence: u64,
    raw: Option<HostBindingCallBox<CoreResult<InteractionOutput>>>,
    outcome: Option<BindingCallSettlement<CoreResult<InteractionOutput>>>,
    validated: bool,
    rejected_output: Option<InteractionOutput>,
    definition: Arc<Definition>,
    cleanup_error: Option<CoreError>,
    refused_transfer: Option<CleanupTransferRequest>,
    selection: Option<collection::PropertySelection>,
    destination: OutboundDestination,
    variables: Vec<(alloc::boxed::Box<str>, alloc::boxed::Box<str>)>,
    input: Option<Payload>,
    _funding: Vec<HostCapacityReservation>,
}
impl ConsumerAssociation {
    /// Execute one prepared Property mapping with unescaped scalar operands.
    /// The borrowed inputs are validated, copied and funded before native work.
    pub fn read_property_with_variables(
        &self,
        calls: &ConsumerCalls,
        name: &str,
        variables: &[(&str, &str)],
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.start(
            calls,
            AffordanceSite::Property(name),
            Operation::ReadProperty,
            CallInput::Value(None),
            variables,
            deadline,
            now,
        )
        .map_err(|e| e.error().error().clone())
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
        self.start(
            calls,
            AffordanceSite::Property(name),
            Operation::WriteProperty,
            CallInput::Value(Some(input)),
            variables,
            deadline,
            now,
        )
        .map_err(|e| {
            let (input, error) = e.into_parts();
            BindingInputRejection::new(input.unwrap(), error)
        })
    }
    pub fn read_property(
        &self,
        calls: &ConsumerCalls,
        name: &str,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.read_property_with_variables(calls, name, &[], deadline, now)
    }
    /// One root status exchange. Returned native records confer no local
    /// invocation authority and do not query/cancel existing Consumer handles.
    pub fn query_all_actions(
        &self,
        calls: &ConsumerCalls,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.start(
            calls,
            AffordanceSite::Thing,
            Operation::QueryAllActions,
            CallInput::Value(None),
            &[],
            deadline,
            now,
        )
        .map_err(|e| e.error().error().clone())
    }
    /// One selected Thing-root native interaction; never individual reads.
    pub fn read_all_properties(
        &self,
        calls: &ConsumerCalls,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.start(
            calls,
            AffordanceSite::Thing,
            Operation::ReadAllProperties,
            CallInput::Value(None),
            &[],
            deadline,
            now,
        )
        .map_err(|e| e.error().error().clone())
    }
    /// One actual root interaction for this call's exact readable-member set.
    /// Names are borrowed only during admission; the retained schema and an
    /// inline selection survive independently of the caller and source TD.
    pub fn read_multiple_properties(
        &self,
        calls: &ConsumerCalls,
        members: &[&str],
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> CoreResult<ConsumerCall> {
        self.start(
            calls,
            AffordanceSite::Thing,
            Operation::ReadMultipleProperties,
            CallInput::Members(members),
            &[],
            deadline,
            now,
        )
        .map_err(|e| e.error().error().clone())
    }
    /// A finite, explicitly synchronous Action. Rejection before native
    /// acceptance returns the original input, including all backing.
    pub fn invoke_action(
        &self,
        calls: &ConsumerCalls,
        name: &str,
        input: Option<Payload>,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Option<Payload>>> {
        self.start(
            calls,
            AffordanceSite::Action(name),
            Operation::InvokeAction,
            CallInput::Value(input),
            &[],
            deadline,
            now,
        )
    }
    /// Validate and authorize a selected Property value before native effects.
    /// Local refusal returns the original value. An admitted call is never
    /// automatically replayed, even if its remote effect remains uncertain.
    pub fn write_property(
        &self,
        calls: &ConsumerCalls,
        name: &str,
        input: Payload,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Payload>> {
        self.start(
            calls,
            AffordanceSite::Property(name),
            Operation::WriteProperty,
            CallInput::Value(Some(input)),
            &[],
            deadline,
            now,
        )
        .map_err(|e| {
            let (input, error) = e.into_parts();
            BindingInputRejection::new(input.expect("write input retained"), error)
        })
    }
    /// One native Thing-root write. Complete writable-map validation and group
    /// authorization precede native effects; refusal returns the original input.
    /// Error/cancellation can follow partial remote effects and never replays.
    pub fn write_all_properties(
        &self,
        calls: &ConsumerCalls,
        input: Payload,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Payload>> {
        self.start(
            calls,
            AffordanceSite::Thing,
            Operation::WriteAllProperties,
            CallInput::Value(Some(input)),
            &[],
            deadline,
            now,
        )
        .map_err(|e| {
            let (input, error) = e.into_parts();
            BindingInputRejection::new(input.expect("collection write input retained"), error)
        })
    }
    /// One selected native root interaction. The validated input map supplies
    /// its exact writable set; omitted members are untouched by this intent.
    pub fn write_multiple_properties(
        &self,
        calls: &ConsumerCalls,
        input: Payload,
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Payload>> {
        self.start(
            calls,
            AffordanceSite::Thing,
            Operation::WriteMultipleProperties,
            CallInput::Value(Some(input)),
            &[],
            deadline,
            now,
        )
        .map_err(|e| {
            let (input, error) = e.into_parts();
            BindingInputRejection::new(input.expect("selected write input retained"), error)
        })
    }
    #[allow(clippy::too_many_arguments)]
    fn start(
        &self,
        calls: &ConsumerCalls,
        target: AffordanceSite<'_>,
        operation: Operation,
        input: CallInput<'_>,
        variables: &[(&str, &str)],
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Option<Payload>>> {
        let mut turn = match ConsumerTurn::enter() {
            Ok(turn) => turn,
            Err(error) => return Err(input.reject(error)),
        };
        self.start_in_turn(
            &mut turn, calls, target, operation, input, variables, deadline, now,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn start_in_turn(
        &self,
        turn: &mut ConsumerTurn,
        calls: &ConsumerCalls,
        target: AffordanceSite<'_>,
        operation: Operation,
        input: CallInput<'_>,
        variables: &[(&str, &str)],
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Option<Payload>>> {
        let (definition, bank) = match self.select(target, operation) {
            Ok(selected) => selected,
            Err(error) => return Err(input.reject(error)),
        };
        Self::start_selected(
            turn,
            &self.state.authority,
            definition,
            bank,
            None,
            calls,
            input,
            variables,
            deadline,
            now,
        )
    }

    fn select(
        &self,
        target: AffordanceSite<'_>,
        operation: Operation,
    ) -> CoreResult<(Arc<Definition>, Arc<HostResourceAccounts>)> {
        if !self.state.authority.current() {
            return Err(stale());
        }
        let name_len = match target {
            AffordanceSite::Thing => 0,
            AffordanceSite::Property(n) | AffordanceSite::Action(n) | AffordanceSite::Event(n) => {
                n.len()
            }
        };
        if name_len > 256 {
            return Err(invalid());
        }
        // No association borrow crosses linked callbacks or allocation.
        let mappings = self.state.mappings.borrow();
        let mappings = mappings.as_ref().ok_or_else(stale)?;
        let definition = mappings
            .definitions
            .iter()
            .find(|d| d.matches(target, operation))
            .ok_or_else(unsupported)?
            .clone();
        Ok((definition, mappings.bank.clone()))
    }

    /// Select once for repeated reads. Fixed destinations are resolved once by
    /// the actual Binding under funded scratch; dynamic templates stay dynamic.
    /// This performs no native I/O, credential issuance or permission grant.
    pub fn bind_property_read(&self, property: &str) -> CoreResult<ConsumerPropertyRead> {
        let _turn = ConsumerTurn::enter()?;
        let (definition, bank) =
            self.select(AffordanceSite::Property(property), Operation::ReadProperty)?;
        definition.check_dependencies()?;
        let mapping = definition.input.definition();
        let fixed = !mapping.content().uri_variables().is_dynamic();
        let funding = reserve(
            &bank,
            &[(
                K::EngineLiveBytesGlobalMax,
                core::mem::size_of::<ConsumerPropertyRead>() as u64 + 128,
            )],
        )?;
        let destination = if fixed {
            let bytes =
                OutboundDestination::backing_bytes(mapping.configuration().target_capacity())
                    .ok_or_else(invalid)?;
            let backing = bank
                .reserve(K::EngineLiveBytesGlobalMax, bytes)
                .ok_or_else(busy)?;
            let temporary = definition.resources().transient().peak_bytes();
            if temporary
                > bank
                    .account(K::AdmissionTemporaryBytesPerOperationMax)
                    .limit()
            {
                return Err(busy());
            }
            let _scratch = reserve(
                &bank,
                &[
                    (K::EngineLiveBytesGlobalMax, temporary),
                    (K::AdmissionTemporaryBytesGlobalMax, temporary),
                ],
            )?;
            let destination = definition.input.execution().resolve_target(
                mapping.target(),
                &[],
                mapping.artifact(),
            )?;
            if destination.len() > mapping.configuration().target_capacity() {
                return Err(invalid());
            }
            Some(
                OutboundDestination::try_with_funding(destination, backing)
                    .map_err(|rejection| rejection.error().error().clone())?,
            )
        } else {
            None
        };
        definition.check_dependencies()?;
        if !self.state.authority.current() {
            return Err(stale());
        }
        Ok(ConsumerPropertyRead {
            authority: self.state.authority.clone(),
            definition,
            bank,
            destination,
            _funding: funding,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn start_selected(
        turn: &mut ConsumerTurn,
        authority: &Rc<AssociationAuthority>,
        definition: Arc<Definition>,
        association_bank: Arc<HostResourceAccounts>,
        bound_destination: Option<&OutboundDestination>,
        calls: &ConsumerCalls,
        input: CallInput<'_>,
        variables: &[(&str, &str)],
        deadline: Deadline,
        now: MonotonicInstant,
    ) -> Result<ConsumerCall, BindingInputRejection<Option<Payload>>> {
        let (input, members) = match input {
            CallInput::Value(input) => (input, None),
            CallInput::Members(members) => (None, Some(members)),
        };
        let operation = definition.input.operation();
        let state = &calls.state;
        if !state.current() || !authority.current() {
            return Err(reject(input, stale()));
        }
        let mut reserved = match state.reserve_slot(turn) {
            Ok(reserved) => reserved,
            Err(error) => return Err(reject(input, error)),
        };
        let control = match CallControl::new(&state.bank, authority.clone(), deadline, now) {
            Ok(control) => control,
            Err(error) => return Err(reject(input, error)),
        };
        reserved.attach(control.clone());
        let checked = (|| -> CoreResult<_> {
            if !state.current() || !authority.current() {
                return Err(stale());
            }
            match deadline.checked_is_elapsed_at(now) {
                Some(false) => {}
                Some(true) => return Err(CoreError::TimedOut(context())),
                None => return Err(invalid()),
            }
            if variables.len() > uri_variables::MAX_VARIABLES {
                return Err(invalid());
            }
            let variable_meaning = definition.input.definition().content().uri_variables();
            variable_meaning.validate(variables)?;
            let selection = match (definition.input.definition().content().schemas(), members) {
                (ConsumerFiniteSchemas::ReadMultipleProperties(schema), Some(names)) => {
                    if names.len() > collection::PropertyCollectionSchema::MAX_MEMBERS {
                        return Err(invalid());
                    }
                    Some(schema.select(names)?)
                }
                (ConsumerFiniteSchemas::ReadMultipleProperties(_), None) | (_, Some(_)) => {
                    return Err(invalid());
                }
                _ => None,
            };
            // Native lifetime, complete result opportunity and callback scratch are
            // acquired before invocation; unread/late results retain this charge.
            let resource = definition.resources();
            let policy = definition.data_policy();
            let (body, media) = definition.configuration().result_limits();
            let input_bytes = if selection.is_some() {
                policy.encoded_selection_bytes
            } else {
                clinkz_wot_core::notification::notification_payload_backing(input.as_ref())
                    .ok_or_else(invalid)? as u64
            };
            // The Engine retains an input view after native exchange retirement.
            // Its body shares the original allocation; only cloned media strings
            // need additional backing. For encoded selections the declared bound
            // also bounds those strings before the encoder is entered.
            let input_metadata = if selection.is_some() {
                policy.encoded_selection_bytes
            } else {
                input.as_ref().map_or(0, |p| {
                    (p.content_type.len() + p.content_coding.as_ref().map_or(0, |c| c.len())) as u64
                })
            };
            let lifetime = resource
                .admitted()
                .retained_bytes()
                .checked_add(body)
                .and_then(|n| n.checked_add(input_bytes))
                .and_then(|n| n.checked_add(input_metadata))
                .and_then(|n| n.checked_add(media.checked_mul(2)?))
                .and_then(|n| n.checked_add(core::mem::size_of::<Call>() as u64 + 256))
                .and_then(|n| {
                    n.checked_add(if bound_destination.is_some() {
                        0
                    } else {
                        OutboundDestination::backing_bytes(
                            definition.configuration().target_capacity(),
                        )?
                    })
                })
                .and_then(|n| {
                    n.checked_add(if variables.is_empty() {
                        0
                    } else {
                        // Original lexical snapshot plus the native request's
                        // strings and conservative Host map/vector allowance.
                        (uri_variables::MAX_VARIABLES
                            * (2 * (uri_variables::MAX_NAME_BYTES
                                + uri_variables::MAX_VALUE_BYTES)
                                + 256)) as u64
                    })
                })
                .ok_or_else(invalid)?;
            let temporary = resource
                .transient()
                .peak_bytes()
                .max(policy.temporary_bytes);
            if temporary
                > state
                    .bank
                    .account(K::BindingPollTemporaryBytesPerCallMax)
                    .limit()
            {
                return Err(CoreError::LimitExceeded {
                    resource: K::BindingPollTemporaryBytesPerCallMax,
                    limit: state
                        .bank
                        .account(K::BindingPollTemporaryBytesPerCallMax)
                        .limit(),
                    requested: Some(temporary),
                    observed: None,
                    context: context(),
                });
            }
            let mut funding = reserve(
                &state.bank,
                &[
                    (
                        K::EngineLiveBytesGlobalMax,
                        lifetime.checked_add(temporary).ok_or_else(invalid)?,
                    ),
                    (K::BindingPollTemporaryBytesGlobalMax, temporary),
                    (K::CleanupBytesMax, lifetime),
                    (K::CleanupItemsMax, 1),
                    (K::PendingHandlerCallsGlobalMax, 1),
                    (K::BindingResponseBufferBytesGlobalMax, body),
                ],
            )?;
            // A separate instance domain constrains outstanding obligations,
            // including unread results. This is a quota debit, not another RAM
            // reservation. An identical bank is charged only once.
            if !Arc::ptr_eq(&association_bank, &state.bank) {
                funding.try_reserve_exact(1).map_err(|_| busy())?;
                funding.extend(reserve(
                    &association_bank,
                    &[(K::PendingHandlerCallsGlobalMax, 1)],
                )?);
            }
            definition.check_dependencies()?;
            let destination = match bound_destination {
                Some(destination) => destination.clone(),
                None => OutboundDestination::from(definition.input.execution().resolve_target(
                    definition.input.definition().target(),
                    variables,
                    definition.input.definition().artifact(),
                )?),
            };
            if destination.len() > definition.configuration().target_capacity() {
                return Err(invalid());
            }
            definition.check_current(&authority.consumer, None, &destination)?;
            let encoded =
                if let (ConsumerFiniteSchemas::ReadMultipleProperties(schema), Some(selected)) =
                    (definition.input.definition().content().schemas(), selection)
                {
                    definition.input.check_dependencies()?;
                    let payload = definition
                        .input
                        .data()
                        .encode_property_selection(schema, selected)?;
                    if notification::notification_payload_backing(Some(&payload))
                        .ok_or_else(invalid)? as u64
                        > input_bytes
                    {
                        return Err(invalid());
                    }
                    Some(payload)
                } else {
                    None
                };
            if selection.is_some() {
                definition.check_current(&authority.consumer, None, &destination)?;
            }
            let payload = encoded.as_ref().or(input.as_ref());
            let input_selection = definition.validate_payload(payload)?;
            // Codec callbacks may change current policy as well as authority.
            if payload.is_some() {
                definition.check_current(
                    &authority.consumer,
                    input_selection.or(selection),
                    &destination,
                )?;
            }
            control.check_admission()?;
            Ok((
                definition,
                funding,
                input_selection.or(selection),
                encoded,
                destination,
            ))
        })();
        let (definition, funding, selection, encoded, destination) = match checked {
            Ok(checked) => checked,
            Err(e) => return Err(reject(input, e)),
        };
        let retained_input = encoded.as_ref().or(input.as_ref()).cloned();
        let retained_variables = variables
            .iter()
            .map(|(n, v)| ((*n).into(), (*v).into()))
            .collect();
        let raw = match definition.start(
            &control,
            encoded.or(input),
            variables,
            &destination,
            deadline.instant().map(|_| deadline),
        ) {
            Ok(raw) => raw,
            Err(rejection) if operation == Operation::ReadMultipleProperties => {
                let (payload, error) = rejection.into_parts();
                drop(payload); // encoded input dies before its original reservation
                return Err(BindingInputRejection::new(None, error));
            }
            Err(rejection) => return Err(rejection),
        };
        let slot = reserved.index;
        let sequence = reserved.sequence;
        let mut call = Call {
            progress: FiniteCallState::default(),
            work: CallWork {
                consumer: authority.consumer.clone(),
                control: control.clone(),
                effect: ConsumerEffect::NotAttempted,
                sequence,
                definition,
                raw: Some(raw),
                outcome: None,
                validated: false,
                rejected_output: None,
                cleanup_error: None,
                refused_transfer: None,
                selection,
                destination,
                variables: retained_variables,
                input: retained_input,
                _funding: funding,
            },
        };
        // Native construction is local, but can revoke/close through a linked
        // callback. Retain that complete work for cancellation before any poll.
        call.work.fence(state);
        reserved.call = Some(call);
        drop(reserved);
        Ok(ConsumerCall {
            state: calls.state.clone(),
            slot,
            sequence,
            control,
        })
    }
    /// Original identity only; this reference cannot revoke the instance.
    pub fn consumer(&self) -> ConsumerInstanceRef {
        self.state.authority.consumer.clone()
    }
    pub fn is_current(&self) -> bool {
        self.state.authority.current()
    }
    fn fence(&self) {
        self.state.authority.active.set(false);
    }
    fn close(&self) {
        let _turn = ConsumerTurn::scope();
        self.fence();
        // End the borrow before linked service/artifact destructors can reenter.
        let mappings = self.state.mappings.borrow_mut().take();
        drop(mappings);
    }
}
impl StandaloneConsumerAssociation {
    /// Recoverable, source-free construction. The original bank funds this
    /// mapping set and limits its outstanding calls across independent stores.
    pub fn try_new(
        consumer: ConsumerInstanceRef,
        definitions: Vec<ConsumerBinding>,
        funding: Vec<HostCapacityReservation>,
        bank: Arc<HostResourceAccounts>,
    ) -> Result<Self, BindingInputRejection<(Vec<ConsumerBinding>, Vec<HostCapacityReservation>)>>
    {
        let error = if !consumer.is_current()
            || definitions.is_empty()
            || definitions.len() > 128
            || definitions.iter().any(|d| !Arc::ptr_eq(d.bank(), &bank))
            || definitions.iter().enumerate().any(|(i, d)| {
                definitions[..i].iter().any(|old| {
                    old.affordance() == d.affordance() && old.operation() == d.operation()
                })
            }) {
            Some(invalid())
        } else {
            None
        };
        if let Some(error) = error {
            return Err(reject((definitions, funding), error));
        }
        let header_funding = match bank.reserve(
            K::EngineLiveBytesGlobalMax,
            (core::mem::size_of::<Association>() + 2 * core::mem::size_of::<usize>()) as u64,
        ) {
            Some(funding) => funding,
            None => return Err(reject((definitions, funding), busy())),
        };
        let bytes = (definitions.len() * core::mem::size_of::<Arc<Definition>>()) as u64;
        let extra = match reserve(&bank, &[(K::EngineLiveBytesGlobalMax, bytes)]) {
            Ok(extra) => extra,
            Err(e) => return Err(reject((definitions, funding), e)),
        };
        let authority_funding = match reserve(
            &bank,
            &[(
                K::EngineLiveBytesGlobalMax,
                (core::mem::size_of::<AssociationAuthority>() + 2 * core::mem::size_of::<usize>())
                    as u64,
            )],
        ) {
            Ok(funding) => funding,
            Err(e) => return Err(reject((definitions, funding), e)),
        };
        let mut records = Vec::new();
        let mut entries = Vec::new();
        if records.try_reserve_exact(definitions.len()).is_err()
            || entries.try_reserve_exact(definitions.len()).is_err()
        {
            return Err(reject((definitions, funding), busy()));
        }
        for _ in &definitions {
            match bank.reserve(
                K::EngineLiveBytesGlobalMax,
                (core::mem::size_of::<Definition>() + 32) as u64,
            ) {
                Some(record) => records.push(record),
                None => return Err(reject((definitions, funding), busy())),
            }
        }
        entries.extend(
            definitions
                .into_iter()
                .zip(records)
                .map(|(definition, record)| {
                    Arc::new(Definition::from_installed(definition, record))
                }),
        );
        Ok(Self {
            association: ConsumerAssociation {
                state: Rc::new(Association {
                    authority: Rc::new(AssociationAuthority {
                        consumer,
                        active: Cell::new(true),
                        _funding: authority_funding,
                    }),
                    mappings: RefCell::new(Some(AssociationMappings {
                        definitions: entries,
                        bank,
                        input_funding: funding,
                        _association_funding: extra,
                    })),
                    _funding: header_funding,
                }),
            },
        })
    }
    pub(crate) fn try_into_parts(
        self,
    ) -> Option<(Vec<ConsumerBinding>, Vec<HostCapacityReservation>)> {
        let mappings = self.association.state.mappings.borrow_mut().take()?;
        let mut bindings = Vec::new();
        if bindings.try_reserve_exact(mappings.definitions.len()).is_err() {
            return None;
        }
        for def in mappings.definitions {
            let def = Arc::try_unwrap(def).ok()?;
            bindings.push(def.into_installed());
        }
        Some((bindings, mappings.input_funding))
    }
    pub fn handle(&self) -> ConsumerAssociation {
        self.association.clone()
    }
    /// Immediate passive fencing, not native drain or a scheduled cleanup turn.
    pub fn begin_close(&self) {
        self.association.close();
    }
}
impl Drop for StandaloneConsumerAssociation {
    fn drop(&mut self) {
        self.begin_close();
    }
}

#[path = "consumer_managed.rs"]
mod managed;
pub use managed::{
    ConsumedThing, ConsumerAdmitError, ConsumerKeySpec, ConsumerOwner, ConsumerThingKey,
};

impl ConsumerCalls {
    /// Fund bounded call storage independently of any logical association.
    /// This bank also funds admitted work and its outstanding-call quota through
    /// settlement disposal. It need not be the association's record/quota bank.
    pub fn try_new(bank: Arc<HostResourceAccounts>, calls: usize) -> CoreResult<Self> {
        if !(1..=MAX_CALLS).contains(&calls) {
            return Err(invalid());
        }
        let bytes = (core::mem::size_of::<State>()
            + 2 * core::mem::size_of::<usize>()
            + calls * core::mem::size_of::<Slot>()) as u64;
        let funding = reserve(&bank, &[(K::EngineLiveBytesGlobalMax, bytes)])?;
        let mut slots = Vec::new();
        slots.try_reserve_exact(calls).map_err(|_| busy())?;
        slots.resize_with(calls, || Slot::Vacant);
        Ok(Self {
            state: Rc::new(State {
                bank,
                active: Cell::new(true),
                controller_present: Cell::new(true),
                registry: RefCell::new(Registry {
                    slots,
                    sequence: 0,
                    next_slot: 0,
                }),
                _funding: funding,
            }),
        })
    }
    /// Fence this capacity owner's admitted work and wake its registered waiters.
    /// Associations and other work owners remain independent.
    pub fn begin_close(&self) {
        self.state.close();
    }
    /// Visit one slot in rotation. The application supplies independent turns
    /// for deadlines, runnable transitions, blocked retirement and lost handles.
    /// Recursive entry returns a lifecycle error before observing time or a waker.
    pub fn step(&self, cx: &mut Context<'_>, now: MonotonicInstant) -> CoreResult<()> {
        let mut turn = ConsumerTurn::enter()?;
        let index = {
            let mut registry = self.state.registry.borrow_mut();
            // Observe all deadlines before selecting one original slot to drive.
            for control in registry.slots.iter().filter_map(Slot::control) {
                control.observe_time(now);
            }
            let index = registry.next_slot;
            registry.next_slot = (index + 1) % registry.slots.len();
            index
        };
        if let Some(mut lease) = self.state.checkout(&mut turn, index, None) {
            let call = lease.call.as_mut().unwrap();
            let _ = call.step(&self.state, cx);
            if call.work.control.abandoned.get() && call.progress.is_terminal() {
                drop(lease.take());
            }
        }
        Ok(())
    }
    pub fn is_idle(&self) -> bool {
        self.state
            .registry
            .borrow()
            .slots
            .iter()
            .all(|s| matches!(s, Slot::Vacant))
    }

    /// Configured concurrent finite call slots owned by this `ConsumerCalls`.
    pub fn capacity(&self) -> usize {
        self.state.registry.borrow().slots.len()
    }

    /// Verify that the configured resource ceilings on this `ConsumerCalls`
    /// and `binding`'s bank can serve at least one legal call of `binding`.
    /// Checks configured ceilings (not transient occupancy) so temporary
    /// saturation does not block admission while impossible ceilings refuse.
    pub fn check_binding_feasibility(&self, binding: &ConsumerBinding) -> CoreResult<()> {
        if !self.state.active.get() || self.capacity() == 0 {
            return Err(CoreError::LimitExceeded {
                resource: K::PendingHandlerCallsGlobalMax,
                limit: 0,
                requested: Some(1),
                observed: None,
                context: context(),
            });
        }
        let call_bank = &self.state.bank;
        let check_ceiling = |bank: &HostResourceAccounts, kind: K, required: u64| -> CoreResult<()> {
            let limit = bank.account(kind).limit();
            if required > limit {
                return Err(CoreError::LimitExceeded {
                    resource: kind,
                    limit,
                    requested: Some(required),
                    observed: None,
                    context: context(),
                });
            }
            Ok(())
        };
        let resource = binding.execution().resources();
        let policy = binding.data_policy();
        let (body, media) = binding.definition().configuration().result_limits();
        let is_read_multiple = matches!(
            binding.definition().content().schemas(),
            ConsumerFiniteSchemas::ReadMultipleProperties(_)
        );
        let input_bytes = if is_read_multiple {
            policy.encoded_selection_bytes
        } else {
            0
        };
        let input_metadata = if is_read_multiple {
            policy.encoded_selection_bytes
        } else {
            0
        };
        let target_backing = if binding.definition().content().uri_variables().is_dynamic() {
            OutboundDestination::backing_bytes(
                binding.definition().configuration().target_capacity(),
            )
            .ok_or_else(invalid)?
        } else {
            0
        };
        let min_lifetime = resource
            .admitted()
            .retained_bytes()
            .checked_add(body)
            .and_then(|n| n.checked_add(input_bytes))
            .and_then(|n| n.checked_add(input_metadata))
            .and_then(|n| n.checked_add(media.checked_mul(2)?))
            .and_then(|n| n.checked_add(core::mem::size_of::<Call>() as u64 + 256))
            .and_then(|n| n.checked_add(target_backing))
            .ok_or_else(invalid)?;
        let temporary = resource
            .transient()
            .peak_bytes()
            .max(policy.temporary_bytes);
        let total_live = min_lifetime.checked_add(temporary).ok_or_else(invalid)?;

        check_ceiling(call_bank, K::PendingHandlerCallsGlobalMax, 1)?;
        if !Arc::ptr_eq(binding.bank(), call_bank) {
            check_ceiling(binding.bank(), K::PendingHandlerCallsGlobalMax, 1)?;
        }
        check_ceiling(call_bank, K::CleanupItemsMax, 1)?;
        check_ceiling(call_bank, K::BindingResponseBufferBytesGlobalMax, body)?;
        check_ceiling(call_bank, K::BindingPollTemporaryBytesPerCallMax, temporary)?;
        check_ceiling(call_bank, K::BindingPollTemporaryBytesGlobalMax, temporary)?;
        check_ceiling(call_bank, K::CleanupBytesMax, min_lifetime)?;
        check_ceiling(call_bank, K::EngineLiveBytesGlobalMax, total_live)?;
        Ok(())
    }

    /// Verify that configured execution ceilings can serve at least one legal
    /// call for every binding in `qualified`, returning the index of the first
    /// infeasible binding if any ceiling is insufficient.
    pub fn check_interface_feasibility(
        &self,
        qualified: &QualifiedConsumerInterface,
    ) -> Result<(), (Option<usize>, CoreError)> {
        for (index, binding) in qualified.bindings().iter().enumerate() {
            self.check_binding_feasibility(binding)
                .map_err(|err| (Some(index), err))?;
        }
        Ok(())
    }
}
impl Drop for ConsumerCalls {
    fn drop(&mut self) {
        let _turn = ConsumerTurn::scope();
        self.state.controller_present.set(false);
        self.state.revoke();
        self.state.abort_abandoned();
    }
}

/// A logical call handle. Cancellation and abandonment remain reachable while
/// its native work is checked out; each incarnation has a distinct control.
pub struct ConsumerCall {
    state: Rc<State>,
    slot: usize,
    sequence: u64,
    control: Rc<CallControl>,
}
impl ConsumerCall {
    /// Record cancellation and notify the currently registered driver, if any.
    /// The notification requests a poll; it performs no native cleanup itself.
    pub fn cancel(&self) {
        let _turn = ConsumerTurn::scope();
        self.control.record(CoreError::Cancelled(context()));
        self.control.observer.wake();
    }
    /// Observe native settlement without polling or entering a service. Handoff
    /// still checks original authority, dependencies and permission.
    pub fn is_settled(&self) -> bool {
        matches!(&self.state.registry.borrow().slots[self.slot],
            Slot::Ready(call) if call.work.sequence == self.sequence && call.progress.is_terminal())
    }
    /// Drive one bounded turn while retaining the result in its original slot.
    /// A ready observation grants no future permission to collect the value.
    /// Synchronous entry from a Host Consumer callback returns a lifecycle error.
    pub fn progress(&self, cx: &mut Context<'_>, now: MonotonicInstant) -> Poll<CoreResult<()>> {
        self.drive(cx, now, |_| ())
    }
    /// Drive and collect a settled call under current permission. The application
    /// supplies independent turns for deadlines and retirement. Only a successful
    /// handoff takes the original call.
    pub fn poll(
        &mut self,
        cx: &mut Context<'_>,
        now: MonotonicInstant,
    ) -> Poll<CoreResult<ConsumerSettlement>> {
        self.drive(cx, now, |lease| ConsumerSettlement {
            call: Some(lease.take()),
        })
    }
    fn drive<T>(
        &self,
        cx: &mut Context<'_>,
        now: MonotonicInstant,
        ready: impl FnOnce(SlotLease<'_>) -> T,
    ) -> Poll<CoreResult<T>> {
        let mut turn = ConsumerTurn::enter()?;
        let Some(mut lease) = self
            .state
            .checkout(&mut turn, self.slot, Some(self.sequence))
        else {
            return Poll::Ready(Err(stale()));
        };
        self.control.observe_time(now);
        if lease
            .call
            .as_mut()
            .unwrap()
            .step(&self.state, cx)
            .is_pending()
        {
            return Poll::Pending;
        }
        Poll::Ready(Ok(ready(lease)))
    }
}
impl Drop for ConsumerCall {
    fn drop(&mut self) {
        let _turn = ConsumerTurn::scope();
        self.control.abandoned.set(true);
        self.control.record(CoreError::Cancelled(context()));
        self.state.abort_slot(self.slot, Some(self.sequence));
    }
}
/// The original result, first cause and evidence of native retirement.
/// Dropping this owner performs finite local disposal, then releases funding.
/// A cancellation cause does not overwrite a late result or claim remote success.
/// Payload access lends slices; share this owner to retain original funded bytes.
///
/// Neither normal nor rejected nor late/native outputs lend a cloneable body owner:
///
/// ```compile_fail,E0308
/// use clinkz_wot_servient_finite::consumer::ConsumerSettlement;
/// use std::sync::Arc;
/// fn detach(s: &ConsumerSettlement) -> Arc<[u8]> {
///     Arc::clone(&s.result().unwrap().data().unwrap().body)
/// }
/// ```
///
/// ```compile_fail,E0308
/// use clinkz_wot_servient_finite::consumer::ConsumerSettlement;
/// use std::sync::Arc;
/// fn detach(s: &ConsumerSettlement) -> Arc<[u8]> {
///     Arc::clone(&s.rejected_output().unwrap().data().unwrap().body)
/// }
/// ```
///
/// ```compile_fail,E0308
/// use clinkz_wot_servient_finite::consumer::{ConsumerNativeOutcome, ConsumerSettlement};
/// use std::sync::Arc;
/// fn detach(s: &ConsumerSettlement) -> Arc<[u8]> {
///     match s.native_outcome() {
///         ConsumerNativeOutcome::Returned(Ok(output)) => Arc::clone(&output.data().unwrap().body),
///         _ => panic!(),
///     }
/// }
/// ```
///
/// ```compile_fail,E0515
/// use clinkz_wot_servient_finite::consumer::ConsumerSettlement;
/// fn escape(s: ConsumerSettlement) -> &'static [u8] {
///     s.result().unwrap().data().unwrap().body
/// }
/// ```
pub struct ConsumerSettlement {
    call: Option<Call>,
}
impl Drop for ConsumerSettlement {
    fn drop(&mut self) {
        let _turn = ConsumerTurn::scope();
        drop(self.call.take());
    }
}

/// Read-only original native outcome. A returned value may be late and does
/// not override the settlement's authoritative error. Cancellation keeps its
/// exact retry and cleanup evidence, without granting cleanup ownership.
#[derive(Clone, Copy, Debug)]
pub enum ConsumerNativeOutcome<'a> {
    /// Normal or late native result, independent of application acceptance.
    Returned(Result<InteractionOutputView<'a>, &'a CoreError>),
    /// Original native cancellation evidence under this settlement's lifetime.
    Cancelled {
        /// Original retry classification.
        retry_class: RetryClass,
        /// Original cleanup disposition; this borrow grants no ownership.
        disposition: &'a BindingCancellationDisposition<NoCleanupSuccessor>,
    },
}

impl ConsumerSettlement {
    fn call(&self) -> &Call {
        self.call
            .as_ref()
            .expect("settlement retains its call until disposal")
    }
    /// Original resolved destination; it never follows a successor association.
    pub fn destination(&self) -> &str {
        &self.call().work.destination
    }
    /// Original lexical operands, independent of caller storage and native retirement.
    pub fn uri_variables(&self) -> impl ExactSizeIterator<Item = (&str, &str)> {
        self.call()
            .work
            .variables
            .iter()
            .map(|(n, v)| (n.as_ref(), v.as_ref()))
    }
    /// Original finite input, including an encoded member selection, as slices.
    pub fn input(&self) -> Option<PayloadView<'_>> {
        self.call().work.input.as_ref().map(Payload::view)
    }
    /// Original writable meaning and invocation set, retained even after source
    /// destruction, replacement or native-report rejection. Report indices must
    /// be resolved through this schema, never through a successor definition.
    pub fn property_write_members(
        &self,
    ) -> Option<(
        &collection::PropertyCollectionSchema,
        collection::PropertySelection,
    )> {
        match (
            self.call()
                .work
                .definition
                .input
                .definition()
                .content()
                .schemas(),
            self.call().work.selection,
        ) {
            (
                ConsumerFiniteSchemas::WriteAllProperties(schema)
                | ConsumerFiniteSchemas::WriteMultipleProperties(schema),
                Some(selected),
            ) => Some((schema, selected)),
            _ => None,
        }
    }
    pub fn effect(&self) -> ConsumerEffect {
        self.call().work.effect
    }
    pub fn consumer(&self) -> &ConsumerInstanceRef {
        &self.call().work.consumer
    }
    pub fn operation(&self) -> Operation {
        self.call().work.definition.input.operation()
    }
    /// Lends the original coordinate without exposing its shared name owner.
    pub fn affordance(&self) -> AffordanceSite<'_> {
        match self.call().work.definition.input.affordance() {
            AffordanceTarget::Thing => AffordanceSite::Thing,
            AffordanceTarget::Property(name) => AffordanceSite::Property(name),
            AffordanceTarget::Action(name) => AffordanceSite::Action(name),
            AffordanceTarget::Event(name) => AffordanceSite::Event(name),
        }
    }
    pub fn first_cause(&self) -> Option<&CoreError> {
        self.call().progress.first_cause()
    }
    /// Lends original native output rejected by captured result validation.
    pub fn rejected_output(&self) -> Option<InteractionOutputView<'_>> {
        self.call()
            .work
            .rejected_output
            .as_ref()
            .map(InteractionOutput::view)
    }
    pub fn refused_transfer(&self) -> Option<&CleanupTransferRequest> {
        self.call().work.refused_transfer.as_ref()
    }
    pub fn cleanup_error(&self) -> Option<&CoreError> {
        self.call().work.cleanup_error.as_ref()
    }
    /// Lends the complete original outcome without exposing payload owners.
    pub fn native_outcome(&self) -> ConsumerNativeOutcome<'_> {
        match self.call().work.outcome.as_ref().unwrap() {
            BindingCallSettlement::Returned(result) => {
                ConsumerNativeOutcome::Returned(result.as_ref().map(InteractionOutput::view))
            }
            BindingCallSettlement::Cancelled {
                retry_class,
                disposition,
            } => ConsumerNativeOutcome::Cancelled {
                retry_class: *retry_class,
                disposition,
            },
        }
    }
    /// Authoritative application outcome. A retained late native success does
    /// not override cancellation, revocation, policy or validation failure.
    pub fn result(&self) -> CoreResult<InteractionOutputView<'_>> {
        if let Some(error) = self.call().progress.first_cause() {
            return Err(error.clone());
        }
        match self.native_outcome() {
            ConsumerNativeOutcome::Returned(Ok(output)) => {
                if let Some(report) = output.metadata().property_write_report() {
                    report.completion()?;
                }
                Ok(output)
            }
            ConsumerNativeOutcome::Returned(Err(error)) => Err(error.clone()),
            _ => Err(CoreError::Cancelled(context())),
        }
    }
    pub fn binding(&self) -> BindingRegistrationIdentity {
        self.call().work.definition.binding()
    }
}
impl Call {
    fn step(&mut self, state: &State, cx: &mut Context<'_>) -> Poll<()> {
        self.work.control.observer.register(cx.waker());
        let mut driver = HostCallDriver {
            work: &mut self.work,
            state,
        };
        if self.progress.step(&mut driver, cx).is_pending() {
            return Poll::Pending;
        }
        // Set the kernel's terminal bit before linked disposal can unwind.
        if !driver.work.control.abandoned.get() {
            drop(driver.work.raw.take());
        }
        // Native polling and destruction may both revoke permission before decoding.
        if !driver.work.validated && driver.has_success() {
            self.progress.check_current(&mut driver);
        } else {
            self.progress.fence(&mut driver);
        }
        if !driver.work.validated
            && driver.has_success()
            && (self.progress.first_cause().is_none() || driver.has_empty_write_reply())
        {
            match driver.validate_output() {
                Ok(()) => driver.work.validated = true,
                Err(error) => driver.record(error),
            }
            self.progress.check_current(&mut driver);
        }
        Poll::Ready(())
    }
}
impl CallWork {
    fn fence(&mut self, state: &State) -> Option<CoreError> {
        if !state.current() || !self.control.association.current() {
            self.control.record(stale());
        }
        self.control.cause()
    }
}
struct HostCallDriver<'a> {
    work: &'a mut CallWork,
    state: &'a State,
}
impl FiniteCallDriver for HostCallDriver<'_> {
    fn fence(&mut self) -> Option<CoreError> {
        self.work.fence(self.state)
    }
    fn record(&mut self, error: CoreError) {
        self.work.control.record(error);
    }
    fn check_current(&mut self) -> CoreResult<()> {
        self.work.definition.check_current(
            &self.work.consumer,
            self.work.selection,
            &self.work.destination,
        )
    }
    fn poll_native(
        &mut self,
        cx: &mut Context<'_>,
        cancel: Option<(&CoreError, bool)>,
    ) -> NativeProgress {
        let work = &mut self.work;
        work.effect = ConsumerEffect::Unknown;
        let raw = work.raw.as_mut().unwrap();
        let mut progress = NativeProgress::Pending;
        work.outcome = if let Some((cause, started)) = cancel {
            if started {
                match raw.as_pin_mut().poll_cancel(cx) {
                    Poll::Pending => None,
                    Poll::Ready(Ok(value)) => Some(value),
                    Poll::Ready(Err(error)) => {
                        work.cleanup_error.get_or_insert(error);
                        None
                    }
                }
            } else {
                let cleanup = CleanupPhaseContext::bind(
                    CleanupReservation::new(
                        CleanupSlotId::new(SlotIndex::new(0), Generation::INITIAL),
                        work.definition.resources().admitted(),
                        0,
                    ),
                    CleanupOperation::CancelRequest,
                    cause.clone(),
                    Deadline::NONE,
                );
                match raw.as_pin_mut().start_cancel(cx, cleanup) {
                    Ok(StartStatus::Pending) => {
                        progress = NativeProgress::Cancelling;
                        None
                    }
                    Ok(StartStatus::Ready(value)) => Some(value),
                    Err(error) => {
                        work.cleanup_error.get_or_insert(error);
                        None
                    }
                }
            }
        } else {
            match raw.as_pin_mut().poll_result(cx) {
                Poll::Pending => None,
                Poll::Ready(result) => {
                    if let Err(error) = &result {
                        work.control.record(error.clone());
                    }
                    Some(BindingCallSettlement::Returned(result))
                }
            }
        };
        if matches!(
            work.outcome,
            Some(BindingCallSettlement::Cancelled {
                disposition: BindingCancellationDisposition::TransferRequired(_),
                ..
            })
        ) {
            // No external destination was granted. Keep original work and drive
            // its cleanup; a request alone acknowledges no ownership transfer.
            if let Some(BindingCallSettlement::Cancelled {
                disposition: BindingCancellationDisposition::TransferRequired(request),
                ..
            }) = work.outcome.take()
            {
                work.refused_transfer = Some(request);
            }
            work.cleanup_error
                .get_or_insert(CoreError::InternalInvariant(ErrorContext::new(
                    ErrorPhase::Cleanup,
                    RetryClass::Never,
                )));
            return NativeProgress::Cancelling;
        }
        if work.outcome.is_some() {
            NativeProgress::Settled
        } else {
            progress
        }
    }
}
impl HostCallDriver<'_> {
    fn has_empty_write_reply(&self) -> bool {
        matches!(
            self.work.definition.input.operation(),
            Operation::WriteProperty
                | Operation::WriteAllProperties
                | Operation::WriteMultipleProperties
        ) && matches!(&self.work.outcome, Some(BindingCallSettlement::Returned(Ok(output))) if output.data().is_none())
    }
    fn has_success(&self) -> bool {
        matches!(
            self.work.outcome,
            Some(BindingCallSettlement::Returned(Ok(_)))
        )
    }
    fn validate_output(&mut self) -> CoreResult<()> {
        let work = &mut self.work;
        let outcome = work.outcome.as_mut().unwrap();
        let BindingCallSettlement::Returned(Ok(output)) = outcome else {
            unreachable!()
        };
        match work.definition.validate(output, work.selection) {
            Ok(()) => {
                if output.status() == InteractionStatus::Ok
                    && output.metadata().response_selection() == ResponseSelection::Primary
                    && matches!(
                        work.definition.input.operation(),
                        Operation::WriteProperty
                            | Operation::WriteAllProperties
                            | Operation::WriteMultipleProperties
                    )
                {
                    work.effect = if output
                        .metadata()
                        .property_write_report()
                        .is_some_and(|r| !r.is_complete())
                    {
                        ConsumerEffect::Reported
                    } else {
                        ConsumerEffect::Completed
                    };
                }
                Ok(())
            }
            Err(error) => {
                if let BindingCallSettlement::Returned(Ok(original)) =
                    core::mem::replace(outcome, BindingCallSettlement::Returned(Err(error.clone())))
                {
                    work.rejected_output = Some(original);
                }
                Err(error)
            }
        }
    }
}
fn stale() -> CoreError {
    CoreError::StaleHandle(context())
}
fn clock_error() -> CoreError {
    CoreError::InternalInvariant(ErrorContext::new(ErrorPhase::Binding, RetryClass::Never))
}
fn unsupported() -> CoreError {
    CoreError::UnsupportedOperation(context())
}
fn reject<T>(input: T, e: CoreError) -> BindingInputRejection<T> {
    BindingInputRejection::new(input, BindingOperationalError::new(e))
}
