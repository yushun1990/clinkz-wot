//! Consumer meaning, service contracts and source-free finite installation.
use crate::collection::{PropertyCollectionSchema, PropertySelection};
use crate::data_schema::PreparedSchema;
pub use crate::data_schema::ValueSchemas;
use crate::host_accounts::{HostCapacityReservation, HostResourceAccounts};
use crate::notification::NotificationSchemas;
use crate::*;
use alloc::{boxed::Box, sync::Arc, vec::Vec};
use clinkz_wot_foundation::{ResourceKind, WorkBudget, WorkClass};
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Actual codec and type-validation implementation. Installation checks the
/// entire schema subset of each used value role; the service paired with the
/// returning operation validates its normal/late result representation.
/// Callbacks are trusted, pure and bounded by their captured declared policy.
/// Metadata/support/availability queries are bounded allocation-free passive
/// inspection; they acquire no credentials, source documents or native I/O.
/// Implementations must explicitly adopt qualification invalidation:
/// ```compile_fail,E0046
/// use clinkz_wot_core::{consumer::*, data_schema::PreparedSchema, *};
/// struct PreviousData;
/// impl ConsumerDataService for PreviousData {
///     fn content_type(&self) -> &str { "application/json" }
///     fn policy(&self) -> ConsumerDataPolicy { unimplemented!() }
///     fn validate(&self, _: &PreparedSchema, _: &Payload) -> CoreResult<()> { Ok(()) }
/// }
/// ```
pub trait ConsumerDataService: Send + Sync {
    /// Revision of executable schema/media support. Support answers MUST stay
    /// stable within a revision. Advance before changing them; never reuse a
    /// revision while a qualified definition survives. Wrappers must preserve
    /// invalidation by their actual dependencies. An explicit zero declares
    /// fixed support; there is no default or implicit adoption of this contract.
    /// Media, codec limits and backing declarations are part of the captured
    /// executable support. Transient availability has its own revision.
    fn qualification_revision(&self) -> u64;
    fn content_type(&self) -> &str;
    /// Complete executable media support, separately qualified for each used
    /// scalar request/response role, for every supported schema. Collection and
    /// status facets retain content_type() as their exact representation.
    fn supports_media(&self, media: &str) -> bool {
        self.content_type() == media
    }

    fn validate(&self, schema: &PreparedSchema, payload: &Payload) -> CoreResult<()>;
    fn policy(&self) -> ConsumerDataPolicy;

    /// Body length of a legal finite representation in this media without
    /// content coding. The codec constructs this witness logically, without
    /// allocating a payload; None means it cannot establish a legal body.
    /// Selection requests and selected maps use the same empty member set.
    fn minimum_body_bytes(&self, _body: ConsumerDataBody<'_>, _media: &str) -> Option<u64> {
        None
    }
    /// Bounded validation of a continuing Action's exact value loan. A
    /// service that qualifies this facet provides its own validation workspace.
    fn action_validator(&self) -> Option<&dyn crate::execution::ValueValidator> {
        None
    }
    /// Actual status representation support. Scalar Object support cannot
    /// validate invocation identity, state or each Action's completed output.
    fn supports_action_statuses(&self, _schema: &crate::action::ActionCollectionSchema) -> bool {
        false
    }
    fn validate_action_statuses(
        &self,
        _schema: &crate::action::ActionCollectionSchema,
        _payload: &Payload,
    ) -> CoreResult<()> {
        Err(CoreError::UnsupportedOperation(context()))
    }
    /// Complete support of the prepared assertions. The default qualifies only
    /// type assertions; structured validators must opt in explicitly.
    fn supports_schema(&self, schema: &PreparedSchema) -> bool {
        schema.is_type_only()
    }
    /// Complete native representation of a named Property map. Scalar/type
    /// support alone does not establish collection support.
    fn supports_property_map(&self, _schema: &PropertyCollectionSchema) -> bool {
        false
    }
    fn validate_property_map(
        &self,
        _schema: &PropertyCollectionSchema,
        _payload: &Payload,
    ) -> CoreResult<()> {
        Err(CoreError::UnsupportedOperation(context()))
    }
    /// Validate every supplied writable value and return exactly its member set.
    /// Generic Object or all-map support does not imply selected-write support.
    fn supports_property_write_selection(&self, _schema: &PropertyCollectionSchema) -> bool {
        false
    }
    fn validate_property_write_map(
        &self,
        _schema: &PropertyCollectionSchema,
        _payload: &Payload,
    ) -> CoreResult<PropertySelection> {
        Err(CoreError::UnsupportedOperation(context()))
    }
    /// Both the default TD name-array request and exact selected response must
    /// be executable. ReadAllProperties support does not imply this facet.
    /// The generic input-schema validator is qualified separately.
    fn supports_property_selection(&self, _schema: &PropertyCollectionSchema) -> bool {
        false
    }
    /// Encode precisely this set with the selected Form's media type. Pure,
    /// bounded by the admitted member, body and temporary-storage limits. The caller
    /// reserves policy.encoded_selection_bytes of complete returned payload
    /// backing (body, Arc and media/coding capacities) before entry.
    fn encode_property_selection(
        &self,
        _schema: &PropertyCollectionSchema,
        _selection: PropertySelection,
    ) -> CoreResult<Payload> {
        Err(CoreError::UnsupportedOperation(context()))
    }
    fn validate_selected_property_map(
        &self,
        _schema: &PropertyCollectionSchema,
        _selection: PropertySelection,
        _payload: &Payload,
    ) -> CoreResult<()> {
        Err(CoreError::UnsupportedOperation(context()))
    }
    /// One passive snapshot of availability and its monotonic generation.
    /// Providers with changing availability must advance the generation on
    /// each transition, including a recovery, and sample it with the value.
    fn availability(&self) -> ConsumerAvailability {
        ConsumerAvailability::AVAILABLE
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConsumerAvailability {
    available: bool,
    generation: u64,
}

impl ConsumerAvailability {
    pub const AVAILABLE: Self = Self::at_generation(true, 0);

    /// Project availability from an existing atomic, versioned facility state.
    pub const fn at_generation(available: bool, generation: u64) -> Self {
        Self {
            available,
            generation,
        }
    }

    pub const fn is_available(self) -> bool {
        self.available
    }
}

/// An availability owner for a service that can pause and recover. Exhausting
/// the generation space leaves the service unavailable permanently.
#[derive(Default)]
pub struct ConsumerAvailabilityState(AtomicUsize);

impl ConsumerAvailabilityState {
    pub const fn new(available: bool) -> Self {
        Self(AtomicUsize::new(!available as usize))
    }

    pub fn snapshot(&self) -> ConsumerAvailability {
        let state = self.0.load(Ordering::Acquire);
        ConsumerAvailability::at_generation(state % 2 == 0, state as u64)
    }

    pub fn set_available(&self, available: bool) {
        let _ = self
            .0
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |state| {
                if (state % 2 == 0) == available {
                    None
                } else {
                    state.checked_add(1)
                }
            });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConsumerDataPolicy {
    pub retained_bytes: u64,
    pub temporary_bytes: u64,
    pub body_bytes: u64,
    /// Complete returned selection-payload backing, reserved before encoding.
    /// Zero declines selection encoding. Separate from transient encoder scratch.
    pub encoded_selection_bytes: u64,
    /// Legacy callback allowance for notifications and preparation.
    pub validation_work: u64,
}

/// Live destination and authorization policy. NoSec still requires current
/// permission for the selected destination and instance.
/// Existing credential-only revisions do not implicitly adopt qualification:
/// ```compile_fail
/// use clinkz_wot_core::{consumer::*, *};
/// struct PreviousAccess;
/// impl ConsumerAccessService for PreviousAccess {
///     fn security_revision(&self) -> u64 { 0 }
///     fn authorize(&self, _: BindingRegistrationIdentity, _: &str, _: Operation) -> CoreResult<()> { Ok(()) }
///     fn authorize_instance(&self, _: &ConsumerInstanceRef, _: BindingRegistrationIdentity, _: &str, _: Operation) -> CoreResult<()> { Ok(()) }
///     fn retained_bytes(&self) -> u64 { 0 }
///     fn work(&self) -> u64 { 1 }
/// }
/// ```
pub trait ConsumerAccessService: Send + Sync {
    /// Required passive revision of complete security support AND its live
    /// dependencies. Changes invalidate bindings and unread results; rebinding
    /// qualifies the new service state. Complete supports_security answers MUST
    /// stay stable within a revision. An explicit zero declares fixed support
    /// and dependencies, not a lasting permission grant. Authorization remains
    /// fresh. This replaces the optional security_revision contract so existing
    /// credential-only overrides cannot silently adopt support invalidation.
    /// Revisions must not be reused while original bindings/grants remain live.
    /// Wrappers must preserve invalidation by each actual service dependency.
    fn qualification_revision(&self) -> u64;
    /// Passive complete requirement qualification. Existing services explicitly
    /// support NoSec only. Scheme names alone do not qualify parameters.
    fn supports_security(&self, requirement: &crate::security::SecurityRequirement) -> bool {
        *requirement == crate::security::SecurityRequirement::NOSEC
    }
    /// Passive Action security compatibility with the actual executor registration.
    /// This answer is covered by the qualification revision. Current permission
    /// and credentials must not influence it.
    fn supports_action_security(
        &self,
        _binding: BindingRegistrationIdentity,
        _operation: Operation,
        requirement: &crate::security::SecurityRequirement,
    ) -> bool {
        self.supports_security(requirement)
    }

    /// Passive compatibility of an issued per-call capability with a concrete
    /// executor. Inspect the selected requirement and the Binding's native
    /// grant type without issuing a grant or inspecting current credentials.
    /// Wrappers preserve this answer and its qualification revision.
    fn supports_native_grant(
        &self,
        _requirement: &crate::security::SecurityRequirement,
        _representation: core::any::TypeId,
    ) -> bool {
        false
    }

    /// Called after fresh destination/instance permission. Issuance is a separate
    /// bounded callback and may invalidate the captured configuration.
    /// Live material is scoped to one call, never stored in reusable definitions.
    fn outbound_security(
        &self,
        _consumer: &ConsumerInstanceRef,
        _binding: BindingRegistrationIdentity,
        _target: &str,
        _operation: Operation,
        requirement: &crate::security::SecurityRequirement,
    ) -> CoreResult<Option<crate::security::OutboundSecurity>> {
        if *requirement == crate::security::SecurityRequirement::NOSEC {
            Ok(None)
        } else {
            Err(CoreError::Security {
                reason: SecurityFailureReason::UnsupportedScheme,
                context: context(),
            })
        }
    }
    fn authorize(
        &self,
        binding: BindingRegistrationIdentity,
        target: &str,
        operation: Operation,
    ) -> CoreResult<()>;
    /// Fresh application permission for this original logical incarnation.
    /// The resolved actual destination and operation are part of this decision.
    fn authorize_instance(
        &self,
        consumer: &ConsumerInstanceRef,
        binding: BindingRegistrationIdentity,
        target: &str,
        operation: Operation,
    ) -> CoreResult<()>;
    /// Fresh notification policy, with the original occurrence coordinate at
    /// acceptance and delayed delivery/response. The default checks the whole
    /// conversation. Occurrence-specific policies return RejectOccurrence for
    /// an individual refusal; errors withdraw authority/fence the conversation.
    /// Deliver/Respond always carry an occurrence; Maintain never does. No
    /// authenticated source claim is implied by an affordance name.
    fn authorize_notification(
        &self,
        binding: BindingRegistrationIdentity,
        endpoint: &str,
        request: crate::notification::NotificationAuthorization<'_>,
    ) -> CoreResult<crate::notification::NotificationDecision> {
        self.authorize_instance(
            &request.recipient.consumer,
            binding,
            endpoint,
            request.operation(),
        )
        .map(|()| crate::notification::NotificationDecision::Allow)
    }
    /// Fresh permission for the complete original writable set, before native
    /// effects and on result handoff. Default group permission covers every
    /// member; policies with member restrictions override this callback.
    /// The admitted bounded member set limits synchronous inspection.
    fn authorize_property_write(
        &self,
        consumer: &ConsumerInstanceRef,
        binding: BindingRegistrationIdentity,
        target: &str,
        operation: Operation,
        members: (&PropertyCollectionSchema, PropertySelection),
    ) -> CoreResult<()> {
        let _ = members;
        self.authorize_instance(consumer, binding, target, operation)
    }
    fn retained_bytes(&self) -> u64;
    fn work(&self) -> u64;
}

#[derive(Clone)]
pub struct ConsumerServices {
    pub data: Arc<dyn ConsumerDataService>,
    pub access: Arc<dyn ConsumerAccessService>,
}

/// Original physical service owners for composition across definitions and
/// independently funded registries. Adopt raw services once, then clone these
/// references; reference/association costs are funded by each retained user.
#[derive(Clone)]
pub struct RetainedConsumerServices {
    pub data: Arc<ConsumerServiceOwner<dyn ConsumerDataService>>,
    pub access: Arc<ConsumerServiceOwner<dyn ConsumerAccessService>>,
}
impl RetainedConsumerServices {
    pub fn check_backing(&self) -> CoreResult<()> {
        if self.data.policy().retained_bytes != self.data.backing_bytes()
            || self.access.retained_bytes() != self.access.backing_bytes()
        {
            return Err(invalid());
        }
        Ok(())
    }
}

/// An explicitly retained actual service and its original physical funding.
/// Sharing this owner is distinct from selecting it for a logical instance.
/// Raw startup service construction remains caller-funded; retained references
/// use this owner rather than refunding its backing when one instance retires.
/// Adopt a physical service once at the composition root, then pass this owner
/// to every retained user, including independently constructed registries. A
/// second adoption of a raw alias creates another charge, not another backing.
/// Equal configuration does not establish shared ownership. Native resources
/// and any backing shared internally between distinct services remain the
/// concrete service's responsibility.
pub struct ConsumerServiceOwner<S: ?Sized> {
    service: Arc<S>,
    backing_bytes: u64,
    _funding: Vec<HostCapacityReservation>,
}
impl<S: ?Sized> ConsumerServiceOwner<S> {
    fn retain(
        service: Arc<S>,
        bytes: u64,
        bank: &Arc<HostResourceAccounts>,
    ) -> Result<Arc<Self>, BindingInputRejection<Arc<S>>> {
        let funding = bytes
            .checked_add(core::mem::size_of::<Self>() as u64 + 128)
            .ok_or_else(invalid)
            .and_then(|retained| {
                reserve(bank, &[(ResourceKind::EngineLiveBytesGlobalMax, retained)])
            });
        let funding = match funding {
            Ok(funding) => funding,
            Err(error) => {
                return Err(BindingInputRejection::new(
                    service,
                    BindingOperationalError::new(error),
                ));
            }
        };
        Ok(Arc::new(Self {
            service,
            backing_bytes: bytes,
            _funding: funding,
        }))
    }
    pub fn service(&self) -> &S {
        self.service.as_ref()
    }
    pub fn backing_bytes(&self) -> u64 {
        self.backing_bytes
    }
}
impl ConsumerServiceOwner<dyn ConsumerDataService> {
    /// Adopt this physical service at its original bank. On refusal the entire
    /// raw service is returned, including the caller's last reference.
    pub fn retain_data(
        service: Arc<dyn ConsumerDataService>,
        bank: &Arc<HostResourceAccounts>,
    ) -> Result<Arc<Self>, BindingInputRejection<Arc<dyn ConsumerDataService>>> {
        let bytes = service.policy().retained_bytes;
        Self::retain(service, bytes, bank)
    }
}
impl ConsumerServiceOwner<dyn ConsumerAccessService> {
    /// Adopt this physical service at its original bank. Share the returned
    /// owner for reuse; refusal preserves the complete raw input for retry.
    pub fn retain_access(
        service: Arc<dyn ConsumerAccessService>,
        bank: &Arc<HostResourceAccounts>,
    ) -> Result<Arc<Self>, BindingInputRejection<Arc<dyn ConsumerAccessService>>> {
        let bytes = service.retained_bytes();
        Self::retain(service, bytes, bank)
    }
}
impl<S: ?Sized> core::ops::Deref for ConsumerServiceOwner<S> {
    type Target = S;
    fn deref(&self) -> &S {
        self.service()
    }
}

/// One local logical Consumer authority, independent of any capability, TD or
/// physical connection. Startup construction is caller-funded Host work.
/// Drop/revoke is immediate and allocation/callback free; there is no reactivation.
///
/// ```compile_fail
/// fn duplicate(instance: clinkz_wot_core::consumer::ConsumerInstance) {
///     let _second_owner = instance.clone();
/// }
/// ```
pub struct ConsumerInstance(ConsumerInstanceRef);
struct InstanceAuthority {
    current: AtomicBool,
    _funding: Option<HostCapacityReservation>,
}
impl ConsumerInstance {
    pub fn new(slot: ThingSlotId) -> Self {
        Self(ConsumerInstanceRef {
            slot,
            authority: Arc::new(InstanceAuthority {
                current: AtomicBool::new(true),
                _funding: None,
            }),
        })
    }
    /// Account-backed construction for owners that create authority internally.
    /// Original backing remains charged through the final passive reference,
    /// including accepted work after logical removal. `new` remains caller-funded.
    pub fn try_new_funded(slot: ThingSlotId, bank: &Arc<HostResourceAccounts>) -> CoreResult<Self> {
        let bytes = core::mem::size_of::<InstanceAuthority>() + 2 * core::mem::size_of::<usize>();
        bank.check_allocation(bytes)?;
        let funding = bank
            .reserve(ResourceKind::EngineLiveBytesGlobalMax, bytes as u64)
            .ok_or_else(busy)?;
        Ok(Self(ConsumerInstanceRef {
            slot,
            authority: Arc::new(InstanceAuthority {
                current: AtomicBool::new(true),
                _funding: Some(funding),
            }),
        }))
    }
    pub fn reference(&self) -> ConsumerInstanceRef {
        self.0.clone()
    }
    pub fn revoke(&self) {
        self.0.authority.current.store(false, Ordering::Release);
    }
}
impl Drop for ConsumerInstance {
    fn drop(&mut self) {
        self.revoke();
    }
}
/// Retention/identity and passive currentness only. Cloning cannot revoke the
/// instance, keep it current after its owner disappears, or shut down native I/O.
#[derive(Clone)]
pub struct ConsumerInstanceRef {
    slot: ThingSlotId,
    authority: Arc<InstanceAuthority>,
}
impl ConsumerInstanceRef {
    pub fn slot(&self) -> ThingSlotId {
        self.slot
    }
    pub fn is_current(&self) -> bool {
        self.authority.current.load(Ordering::Acquire)
    }

    pub fn retained_bytes_on(&self, bank: &HostResourceAccounts) -> u64 {
        self.authority._funding.as_ref().map_or(0, |funding| {
            funding.amount_on(bank, ResourceKind::EngineLiveBytesGlobalMax)
        })
    }
}
impl PartialEq for ConsumerInstanceRef {
    fn eq(&self, other: &Self) -> bool {
        self.slot == other.slot && Arc::ptr_eq(&self.authority, &other.authority)
    }
}
impl Eq for ConsumerInstanceRef {}
impl core::fmt::Debug for ConsumerInstanceRef {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ConsumerInstanceRef")
            .field("slot", &self.slot)
            .finish_non_exhaustive()
    }
}

impl ValueSchemas {
    pub fn supports(&self, data: &dyn ConsumerDataService) -> bool {
        self.input
            .iter()
            .chain(self.output.iter())
            .all(|schema| data.supports_schema(schema))
    }
}

/// Data roles for the implemented finite operations. Collection meaning is
/// retained explicitly rather than disguised as an unconstrained object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConsumerFiniteSchemas {
    Value(ValueSchemas),
    QueryAllActions(crate::action::ActionCollectionSchema),
    ReadAllProperties(PropertyCollectionSchema),
    ReadMultipleProperties(PropertyCollectionSchema),
    /// Complete writable-member input; the value-free result may carry a report.
    WriteAllProperties(PropertyCollectionSchema),
    /// Writable eligibility is immutable; the input map determines each call's set.
    WriteMultipleProperties(PropertyCollectionSchema),
}
impl ConsumerFiniteSchemas {
    pub fn has_output(&self) -> bool {
        match self {
            Self::Value(s) => s.output.is_some(),
            Self::WriteAllProperties(_) | Self::WriteMultipleProperties(_) => false,
            _ => true,
        }
    }
    pub fn input(&self) -> Option<&PreparedSchema> {
        match self {
            Self::Value(s) => s.input.as_ref(),
            Self::ReadAllProperties(_) | Self::QueryAllActions(_) => None,
            Self::WriteAllProperties(_) | Self::WriteMultipleProperties(_) => {
                Some(&PreparedSchema::Type(crate::data_schema::ValueType::Object))
            }
            Self::ReadMultipleProperties(_) => {
                Some(&PreparedSchema::Type(crate::data_schema::ValueType::Array))
            }
        }
    }
    /// Called under the captured data policy's complete validation allowance.
    /// A writable map is validated in full before native admission.
    pub fn validate_input(
        &self,
        data: &dyn ConsumerDataService,
        payload: Option<&Payload>,
    ) -> CoreResult<()> {
        self.validate_input_selection(data, payload).map(|_| ())
    }
    /// The selected-write set must outlive transfer of its native input.
    pub fn validate_input_selection(
        &self,
        data: &dyn ConsumerDataService,
        payload: Option<&Payload>,
    ) -> CoreResult<Option<PropertySelection>> {
        match (self, payload) {
            (Self::WriteMultipleProperties(schema), Some(p)) => {
                let selected = data.validate_property_write_map(schema, p)?;
                schema.selection_from_bits(selected.bits())?;
                Ok(Some(selected))
            }
            (Self::WriteAllProperties(schema), Some(p)) => {
                data.validate_property_map(schema, p)?;
                Ok(Some(schema.all()))
            }
            (_, Some(p)) => data
                .validate(self.input().ok_or_else(invalid)?, p)
                .map(|_| None),
            (_, None) if self.input().is_none() => Ok(None),
            _ => Err(invalid()),
        }
    }
    pub fn validate_output(
        &self,
        data: &dyn ConsumerDataService,
        selection: Option<PropertySelection>,
        payload: Option<&Payload>,
    ) -> CoreResult<()> {
        match (self, payload) {
            (Self::QueryAllActions(s), Some(p)) => data.validate_action_statuses(s, p),
            (
                Self::Value(ValueSchemas { output: None, .. })
                | Self::WriteAllProperties(_)
                | Self::WriteMultipleProperties(_),
                None,
            ) => Ok(()),
            (
                Self::Value(ValueSchemas {
                    output: Some(s), ..
                }),
                Some(p),
            ) => data.validate(s, p),
            (Self::ReadAllProperties(s), Some(p)) => data.validate_property_map(s, p),
            (Self::ReadMultipleProperties(s), Some(p)) => {
                data.validate_selected_property_map(s, selection.ok_or_else(invalid)?, p)
            }
            _ => Err(invalid()),
        }
    }
    pub fn retained_bytes(&self) -> usize {
        match self {
            Self::QueryAllActions(s) => s.retained_bytes(),
            Self::Value(s) => s.retained_bytes(),
            Self::ReadAllProperties(s)
            | Self::ReadMultipleProperties(s)
            | Self::WriteAllProperties(s)
            | Self::WriteMultipleProperties(s) => s.retained_bytes(),
        }
    }
    pub fn drop_work(&self) -> u64 {
        match self {
            Self::QueryAllActions(s) => {
                s.members()
                    .iter()
                    .map(|m| m.output.as_ref().map_or(0, |s| s.drop_work()))
                    .sum::<u64>()
                    + s.members().len() as u64
                    + 1
            }
            Self::Value(s) => s.drop_work(),
            Self::ReadAllProperties(s)
            | Self::ReadMultipleProperties(s)
            | Self::WriteAllProperties(s)
            | Self::WriteMultipleProperties(s) => {
                s.members()
                    .iter()
                    .map(|m| m.schema.drop_work())
                    .sum::<u64>()
                    + s.members().len() as u64
                    + 1
            }
        }
    }
}

/// Meaning of one encoded finite request or response body.
#[derive(Clone, Copy)]
pub enum ConsumerDataBody<'a> {
    Value(&'a PreparedSchema),
    PropertyMap(&'a PropertyCollectionSchema),
    ReadSelection(&'a PropertyCollectionSchema),
    SelectedPropertyMap(&'a PropertyCollectionSchema),
    WriteSelection(&'a PropertyCollectionSchema),
    ActionStatuses(&'a crate::action::ActionCollectionSchema),
}

impl ConsumerDataBody<'_> {
    fn supports(self, data: &dyn ConsumerDataService, media: &str) -> bool {
        if let Self::Value(schema) = self {
            return data.supports_media(media) && data.supports_schema(schema);
        }
        data.content_type() == media
            && match self {
                Self::Value(_) => unreachable!(),
                Self::PropertyMap(schema) => data.supports_property_map(schema),
                Self::ReadSelection(schema) => {
                    data.policy().encoded_selection_bytes > 0
                        && data.supports_schema(&PreparedSchema::Type(
                            crate::data_schema::ValueType::Array,
                        ))
                        && data.supports_property_selection(schema)
                }
                // ReadSelection already qualifies the paired selected response.
                Self::SelectedPropertyMap(_) => true,
                Self::WriteSelection(schema) => data.supports_property_write_selection(schema),
                Self::ActionStatuses(schema) => data.supports_action_statuses(schema),
            }
    }
}

/// Source-free typed notification handoff. The actual linked Binding checks
/// its owned program/configuration; numeric tags alone grant no capability.
/// Field order retains original funding until every executable owner is gone.
pub struct ConsumerNotificationDefinition<B: crate::notification::ConsumerNotificationBinding> {
    input: ConsumerNotificationDefinitionInput<B>,
}
pub struct ConsumerNotificationDefinitionInput<B: crate::notification::ConsumerNotificationBinding>
{
    pub binding: B,
    pub program: B::Program,
    pub configuration: B::Configuration,
    pub identity: BindingRegistrationIdentity,
    pub target: AffordanceTarget,
    pub endpoint: Box<str>,
    pub form: u32,
    pub schemas: NotificationSchemas,
    pub data: Arc<ConsumerServiceOwner<dyn ConsumerDataService>>,
    /// Admission declarations, captured before compilation and never refreshed
    /// by association/capacity construction. Changed metadata requires new
    /// qualification and funding, even when the new declaration is smaller.
    pub data_policy: ConsumerDataPolicy,
    pub content_type: Box<str>,
    pub support: crate::notification::NotificationSupport,
    pub funding: Vec<HostCapacityReservation>,
    pub bank: Arc<HostResourceAccounts>,
}
impl<B: crate::notification::ConsumerNotificationBinding> ConsumerNotificationDefinition<B> {
    /// Trusted source-free construction, not a TD support certificate. Refusal
    /// returns every original owner; successful definitions expose no mutation.
    pub fn try_new(
        input: ConsumerNotificationDefinitionInput<B>,
    ) -> Result<Self, BindingInputRejection<ConsumerNotificationDefinitionInput<B>>> {
        let definition = Self { input };
        match definition.check_dependencies() {
            Ok(()) => Ok(definition),
            Err(e) => Err(BindingInputRejection::new(
                definition.input,
                BindingOperationalError::new(e),
            )),
        }
    }
    pub fn check_dependencies(&self) -> CoreResult<()> {
        let input = &self.input;
        let data = input.data.service();
        if input.binding.identity()
            != (
                input.identity.binding_id(),
                input.identity.binding_generation(),
            )
            || input.binding.configuration() != &input.configuration
            || !input.schemas.kind().accepts_target(&input.target)
            || !input.data.availability().is_available()
            || input.data.policy() != input.data_policy
            || input.data_policy.retained_bytes != input.data.backing_bytes()
            || input.data_policy.validation_work == 0
            || !input.schemas.supports_start_data(data, &input.content_type)
            || !input
                .schemas
                .supports_optional_data(data, &input.content_type, input.support)
        {
            return Err(invalid());
        }
        let support = input
            .binding
            .support(&input.program, input.schemas.kind())?;
        if support != input.support {
            return Err(invalid());
        }
        input.schemas.check_control_inputs(support.cancellation)
    }
    pub fn input(&self) -> &ConsumerNotificationDefinitionInput<B> {
        &self.input
    }
    pub fn into_input(self) -> ConsumerNotificationDefinitionInput<B> {
        self.input
    }
}

pub use crate::execution::ConsumerEffect;

/// Immutable semantic execution content. It contains no endpoint, executor,
/// service, policy, authority or account. Its existing coordinate/schema storage
/// remains Host-oriented. `value_execution` lends the shared meaning without
/// imposing that storage on another execution representation.
pub struct ConsumerExecutionContent {
    affordance: AffordanceTarget,
    operation: Operation,
    schemas: ConsumerFiniteSchemas,
    security: crate::security::SecurityRequirement,
    responses: Option<crate::execution::responses::FiniteResponses>,
    uri_variables: crate::uri_variables::PreparedUriVariables,
}
impl ConsumerExecutionContent {
    pub fn try_new(
        affordance: AffordanceTarget,
        operation: Operation,
        schemas: ConsumerFiniteSchemas,
    ) -> CoreResult<Self> {
        Self::try_new_with_security(
            affordance,
            operation,
            schemas,
            crate::security::SecurityRequirement::NOSEC,
        )
    }
    pub fn try_new_with_security(
        affordance: AffordanceTarget,
        operation: Operation,
        schemas: ConsumerFiniteSchemas,
        security: crate::security::SecurityRequirement,
    ) -> CoreResult<Self> {
        if !security.is_conjunction() {
            return Err(invalid());
        }
        if !matches!(
            (&affordance, operation),
            (
                AffordanceTarget::Property(_),
                Operation::ReadProperty | Operation::WriteProperty
            ) | (AffordanceTarget::Action(_), Operation::InvokeAction)
                | (
                    AffordanceTarget::Thing,
                    Operation::ReadAllProperties
                        | Operation::ReadMultipleProperties
                        | Operation::WriteAllProperties
                        | Operation::WriteMultipleProperties
                        | Operation::QueryAllActions
                )
        ) || !matches!(
            (&schemas, operation),
            (ConsumerFiniteSchemas::Value(_), Operation::ReadProperty)
                | (ConsumerFiniteSchemas::Value(_), Operation::WriteProperty)
                | (ConsumerFiniteSchemas::Value(_), Operation::InvokeAction)
                | (
                    ConsumerFiniteSchemas::QueryAllActions(_),
                    Operation::QueryAllActions
                )
                | (
                    ConsumerFiniteSchemas::ReadAllProperties(_),
                    Operation::ReadAllProperties
                )
                | (
                    ConsumerFiniteSchemas::ReadMultipleProperties(_),
                    Operation::ReadMultipleProperties
                )
                | (
                    ConsumerFiniteSchemas::WriteAllProperties(_),
                    Operation::WriteAllProperties
                )
                | (
                    ConsumerFiniteSchemas::WriteMultipleProperties(_),
                    Operation::WriteMultipleProperties
                )
        ) {
            return Err(invalid());
        }
        if let ConsumerFiniteSchemas::Value(values) = &schemas {
            let site = match &affordance {
                AffordanceTarget::Property(n) => AffordanceSite::Property(n),
                AffordanceTarget::Action(n) => AffordanceSite::Action(n),
                _ => return Err(invalid()),
            };
            crate::execution::ValueExecution::try_new(site, operation, values, &security)?;
        }
        Ok(Self {
            affordance,
            operation,
            schemas,
            security,
            responses: None,
            uri_variables: Default::default(),
        })
    }
    pub fn with_responses(
        mut self,
        responses: crate::execution::responses::FiniteResponses,
    ) -> Self {
        self.responses = Some(responses);
        self
    }
    pub fn with_uri_variables(
        mut self,
        variables: crate::uri_variables::PreparedUriVariables,
    ) -> Self {
        self.uri_variables = variables;
        self
    }
    pub fn uri_variables(&self) -> &crate::uri_variables::PreparedUriVariables {
        &self.uri_variables
    }
    pub fn responses(&self) -> Option<&crate::execution::responses::FiniteResponses> {
        self.responses.as_ref()
    }
    pub fn response_shape(&self) -> crate::execution::responses::FiniteResponseShape {
        self.responses.as_ref().map_or_else(
            || crate::execution::responses::FiniteResponseShape::primary(self.operation),
            |r| r.shape(self.schemas.has_output()),
        )
    }
    pub fn supports_data(&self, data: &dyn ConsumerDataService, request_media: &str) -> bool {
        self.request_body()
            .is_none_or(|body| body.supports(data, request_media))
            && self
                .response_bodies(request_media)
                .all(|(body, media)| body.supports(data, media))
    }

    fn request_body(&self) -> Option<ConsumerDataBody<'_>> {
        use ConsumerDataBody as Body;
        match &self.schemas {
            ConsumerFiniteSchemas::Value(schemas) => schemas.input.as_ref().map(Body::Value),
            ConsumerFiniteSchemas::WriteAllProperties(schema) => Some(Body::PropertyMap(schema)),
            ConsumerFiniteSchemas::WriteMultipleProperties(schema) => {
                Some(Body::WriteSelection(schema))
            }
            ConsumerFiniteSchemas::ReadMultipleProperties(schema) => {
                Some(Body::ReadSelection(schema))
            }
            _ => None,
        }
    }

    fn response_bodies<'a>(
        &'a self,
        request_media: &'a str,
    ) -> impl Iterator<Item = (ConsumerDataBody<'a>, &'a str)> {
        use crate::execution::responses::ResponseData;
        use ConsumerDataBody as Body;
        let ordinary = match &self.schemas {
            ConsumerFiniteSchemas::Value(schemas) => schemas.output.as_ref().map(Body::Value),
            ConsumerFiniteSchemas::ReadAllProperties(schema) => Some(Body::PropertyMap(schema)),
            ConsumerFiniteSchemas::ReadMultipleProperties(schema) => {
                Some(Body::SelectedPropertyMap(schema))
            }
            ConsumerFiniteSchemas::QueryAllActions(schema) => Some(Body::ActionStatuses(schema)),
            _ => None,
        };
        ordinary
            .filter(|_| self.responses.is_none())
            .map(|body| (body, request_media))
            .into_iter()
            .chain(
                self.responses
                    .iter()
                    .flat_map(|responses| responses.iter())
                    .filter_map(move |response| {
                        let body = match &response.data {
                            ResponseData::Operation => ordinary?,
                            ResponseData::Value(schema) => Body::Value(schema),
                        };
                        Some((body, response.content_type.as_ref()))
                    }),
            )
    }

    fn qualify_bodies(
        &self,
        data: &dyn ConsumerDataService,
        policy: ConsumerDataPolicy,
        configuration: ConsumerBindingConfiguration,
        request_media: &str,
    ) -> CoreResult<Option<u64>> {
        let unsupported = || CoreError::UnsupportedOperation(context());
        let qualify = |body: ConsumerDataBody<'_>, media, limit| {
            if !body.supports(data, media) {
                return Err(unsupported());
            }
            data.minimum_body_bytes(body, media)
                .filter(|bytes| *bytes <= policy.body_bytes.min(limit))
                .ok_or_else(unsupported)
        };
        let request = self
            .request_body()
            .map(|body| qualify(body, request_media, configuration.request_body_bytes()))
            .transpose()?;
        let (response_limit, media_limit) = configuration.result_limits();
        for (body, media) in self.response_bodies(request_media) {
            if media.len() as u64 > media_limit {
                return Err(unsupported());
            }
            qualify(body, media, response_limit)?;
        }
        Ok(request)
    }
    pub fn drop_work(&self) -> u64 {
        self.schemas.drop_work()
            + self.security.drop_work()
            + self.responses.as_ref().map_or(0, |r| r.drop_work())
            + self.uri_variables.drop_work()
    }
    pub fn security(&self) -> &crate::security::SecurityRequirement {
        &self.security
    }
    pub fn affordance(&self) -> &AffordanceTarget {
        &self.affordance
    }
    pub fn operation(&self) -> Operation {
        self.operation
    }
    pub fn schemas(&self) -> &ConsumerFiniteSchemas {
        &self.schemas
    }
    /// Loan shared value meaning without exposing the Host content owner.
    /// Collection operations retain their separate member contracts.
    pub fn value_execution(&self) -> Option<crate::execution::ValueExecution<'_>> {
        let ConsumerFiniteSchemas::Value(values) = &self.schemas else {
            return None;
        };
        let site = match &self.affordance {
            AffordanceTarget::Property(n) => AffordanceSite::Property(n),
            AffordanceTarget::Action(n) => AffordanceSite::Action(n),
            _ => return None,
        };
        crate::execution::ValueExecution::try_new(site, self.operation, values, &self.security)
            .map(|meaning| {
                meaning
                    .with_responses(self.responses.as_ref())
                    .with_uri_variables(&self.uri_variables)
            })
            .ok()
    }
}

/// Physical Host owner of common prepared content. References never transfer
/// or duplicate its original backing reservations. Drop order keeps every name
/// and member funded through its last actual user, including late results.
pub struct PreparedConsumerContent {
    content: ConsumerExecutionContent,
    _funding: Vec<HostCapacityReservation>,
}
impl PreparedConsumerContent {
    /// The caller funds temporary construction and prepays content destruction
    /// before entry. This acquires persistent backing before Host publication.
    pub fn try_new(
        content: ConsumerExecutionContent,
        bank: &Arc<HostResourceAccounts>,
    ) -> Result<Arc<Self>, BindingInputRejection<ConsumerExecutionContent>> {
        let bytes = core::mem::size_of::<Self>() as u64
            + content.schemas.retained_bytes() as u64
            + content.security.retained_bytes() as u64
            + content.responses.as_ref().map_or(0, |r| r.retained_bytes()) as u64
            + content.uri_variables.retained_bytes() as u64
            + content.affordance.name().map_or(0, str::len) as u64
            + 128; // Arc and reservation-vector backing
        let funding = match reserve(bank, &[(ResourceKind::EngineLiveBytesGlobalMax, bytes)]) {
            Ok(f) => f,
            Err(e) => {
                return Err(BindingInputRejection::new(
                    content,
                    BindingOperationalError::new(e),
                ));
            }
        };
        Ok(Arc::new(Self {
            content,
            _funding: funding,
        }))
    }
    pub fn content(&self) -> &ConsumerExecutionContent {
        &self.content
    }
}
impl core::ops::Deref for PreparedConsumerContent {
    type Target = ConsumerExecutionContent;
    fn deref(&self) -> &Self::Target {
        &self.content
    }
}

mod finite;
pub use finite::*;

/// Atomic prepayment of one cooperative callback. Short credit never invokes it.
pub fn pay(budget: &mut WorkBudget, class: WorkClass, amount: u64) -> bool {
    budget.consume(class, amount).is_ok()
}
/// Reuse the original bank; failure rolls back already acquired leases.
pub fn reserve(
    bank: &Arc<HostResourceAccounts>,
    amounts: &[(ResourceKind, u64)],
) -> CoreResult<Vec<HostCapacityReservation>> {
    let mut leases = Vec::new();
    leases
        .try_reserve_exact(amounts.len())
        .map_err(|_| busy())?;
    for &(kind, amount) in amounts {
        leases.push(bank.reserve_checked(kind, amount)?);
    }
    Ok(leases)
}
pub fn context() -> ErrorContext {
    ErrorContext::new(ErrorPhase::Admission, RetryClass::Never)
}
pub fn busy() -> CoreError {
    CoreError::Backpressure(context())
}
pub fn invalid() -> CoreError {
    CoreError::Validation(context())
}
