//! Immutable finite definitions and their source-free installation.
use super::*;
use crate::thing::AffordanceSite;
use clinkz_wot_foundation::SlotIndex;
use core::mem::size_of;

mod registration;
pub use registration::*;

/// Selected WoT meaning and a Binding-owned program for a target configuration.
/// The selection label identifies a preparation target. A caller can install
/// this definition on a different, compatible executor registration.
pub struct ConsumerDefinition(ConsumerDefinitionInput);

pub struct ConsumerDefinitionInput {
    pub content: Arc<PreparedConsumerContent>,
    pub binding: BindingId,
    pub form: u32,
    pub plan: PlanId,
    pub target: Box<str>,
    pub artifact: BindingArtifact<HostBindingArtifact>,
    pub configuration: ConsumerBindingConfiguration,
    pub content_type: Box<str>,
    // Last: the original preparation bank funds the meaning and program
    // through final destruction, independently of installed instances.
    pub funding: Vec<HostCapacityReservation>,
}

impl ConsumerDefinition {
    pub fn try_new(
        input: ConsumerDefinitionInput,
    ) -> Result<Self, BindingInputRejection<ConsumerDefinitionInput>> {
        if input.artifact.compatibility() != input.configuration.native_compatibility()
            || input.artifact.route_reservation().is_some()
            || input.target.len() > input.configuration.target_capacity()
        {
            return Err(BindingInputRejection::new(
                input,
                BindingOperationalError::new(invalid()),
            ));
        }
        Ok(Self(input))
    }

    pub fn content(&self) -> &Arc<PreparedConsumerContent> {
        &self.0.content
    }
    pub fn name(&self) -> Option<&str> {
        self.affordance().name()
    }
    pub fn affordance(&self) -> &AffordanceTarget {
        self.0.content.affordance()
    }
    pub fn operation(&self) -> Operation {
        self.0.content.operation()
    }
    pub fn form(&self) -> u32 {
        self.0.form
    }
    pub fn plan(&self) -> PlanId {
        self.0.plan
    }
    pub fn request_media(&self) -> &str {
        &self.0.content_type
    }
    pub fn target(&self) -> &str {
        &self.0.target
    }
    /// Selection label from the supplied preparation targets.
    pub fn binding(&self) -> BindingId {
        self.0.binding
    }
    pub fn artifact(&self) -> &BindingArtifact<HostBindingArtifact> {
        &self.0.artifact
    }
    pub fn configuration(&self) -> ConsumerBindingConfiguration {
        self.0.configuration
    }
}

pub const MAX_CONSUMER_OPERATIONS: usize = 128;

/// Builds fresh native entries for a complete, independently described interface.
/// The description comes from the whole TD walk or a trusted static author.
/// Existing reusable definitions cannot be imported as fresh native entries.
pub struct ConsumerInterfaceBuilder {
    definitions: Vec<Arc<ConsumerDefinition>>,
    bank: Arc<HostResourceAccounts>,
    bytes: HostCapacityReservation,
    cleanup: HostCapacityReservation,
}

impl ConsumerInterfaceBuilder {
    pub fn new(bank: &Arc<HostResourceAccounts>) -> Self {
        Self {
            definitions: Vec::new(),
            bank: bank.clone(),
            bytes: bank
                .reserve(ResourceKind::EngineLiveBytesGlobalMax, 0)
                .unwrap(),
            cleanup: bank.reserve(ResourceKind::CleanupItemsMax, 0).unwrap(),
        }
    }

    pub fn definitions(&self) -> &[Arc<ConsumerDefinition>] {
        &self.definitions
    }

    /// Accept a newly lowered entry. A reusable definition only lends its native
    /// artifact, so a previously prepared entry cannot be reissued under a
    /// different description.
    pub fn push(&mut self, input: ConsumerDefinitionInput) -> CoreResult<()> {
        use ResourceKind as K;
        let definition = ConsumerDefinition::try_new(input)
            .map_err(|rejection| rejection.error().error().clone())?;
        let len = self.definitions.len();
        if len == MAX_CONSUMER_OPERATIONS {
            return Err(busy());
        }
        self.bank
            .check_allocation(size_of::<ConsumerDefinition>() + 2 * size_of::<usize>())?;
        if len == self.definitions.capacity() {
            let next = (len + 4).min(MAX_CONSUMER_OPERATIONS);
            let bytes = next * size_of::<Arc<ConsumerDefinition>>();
            self.bank.check_allocation(bytes)?;
            let mut backing = self
                .bank
                .reserve(K::EngineLiveBytesGlobalMax, bytes as u64)
                .ok_or_else(busy)?;
            self.definitions
                .try_reserve_exact(next - len)
                .map_err(|_| busy())?;
            // This charge includes the old and new buffers until growth finishes.
            core::mem::swap(&mut self.bytes, &mut backing);
        }
        if !self.cleanup.try_grow(1) {
            return Err(busy());
        }
        self.definitions.push(Arc::new(definition));
        Ok(())
    }

    /// Seal the selected entries against the ID and obligation set of the
    /// authoritative individual description. For a static deployment, supply
    /// the complete authored declaration independently of the native entries.
    pub fn finish(
        mut self,
        described_id: Option<&str>,
        obligations: &[(AffordanceSite<'_>, Operation)],
    ) -> CoreResult<PreparedConsumerInterface> {
        if obligations.is_empty()
            || obligations.len() != self.definitions.len()
            || described_id.is_some_and(|id| id.is_empty() || id.len() > 2048)
        {
            return Err(invalid());
        }
        let mut covered = [false; MAX_CONSUMER_OPERATIONS];
        for (site, operation) in obligations {
            let index = self
                .definitions
                .iter()
                .position(|entry| {
                    entry.operation() == *operation && matches_site(*site, entry.affordance())
                })
                .ok_or_else(invalid)?;
            if core::mem::replace(&mut covered[index], true) {
                return Err(invalid());
            }
        }

        let header = size_of::<PreparedConsumerInterfaceInner>() + 2 * size_of::<usize>();
        let name_bytes = described_id.map_or(0, str::len);
        self.bank.check_allocation(header.max(name_bytes))?;
        if !self.bytes.try_grow((header + name_bytes) as u64) {
            return Err(busy());
        }
        let described_id = described_id
            .map(|id| {
                let mut owned = alloc::string::String::new();
                owned.try_reserve_exact(id.len()).map_err(|_| busy())?;
                owned.push_str(id);
                Ok::<_, CoreError>(owned.into_boxed_str())
            })
            .transpose()?;
        Ok(PreparedConsumerInterface(Arc::new(
            PreparedConsumerInterfaceInner {
                described_id,
                definitions: self.definitions,
                _bytes: self.bytes,
                _cleanup: self.cleanup,
            },
        )))
    }
}

/// An immutable realization of a complete described interface.
///
/// ```compile_fail
/// use clinkz_wot_core::consumer::PreparedConsumerInterface;
/// fn relabel(
///     complete: &PreparedConsumerInterface,
///     mut authoring: clinkz_wot_core::consumer::ConsumerInterfaceBuilder,
/// ) {
///     authoring.push(complete.definitions()[0].clone()).unwrap();
/// }
/// ```
#[derive(Clone)]
pub struct PreparedConsumerInterface(Arc<PreparedConsumerInterfaceInner>);

struct PreparedConsumerInterfaceInner {
    described_id: Option<Box<str>>,
    // The checked entries are also the complete obligation set. Neither their
    // identities nor their native programs are replaceable inside this owner.
    definitions: Vec<Arc<ConsumerDefinition>>,
    _bytes: HostCapacityReservation,
    _cleanup: HostCapacityReservation,
}

impl PreparedConsumerInterface {
    pub fn described_id(&self) -> Option<&str> {
        self.0.described_id.as_deref()
    }

    pub fn definitions(&self) -> &[Arc<ConsumerDefinition>] {
        &self.0.definitions
    }
}

/// A worker-qualified realization of the exact prepared interface with its
/// original backing. Publication can move it in one step or return it intact.
///
/// ```compile_fail
/// use clinkz_wot_core::consumer::QualifiedConsumerInterface;
/// fn reconstruct(qualified: QualifiedConsumerInterface) {
///     let (id, bindings, funding) = qualified.into_parts();
///     QualifiedConsumerInterface::try_from_parts(id, bindings, funding);
/// }
/// ```
pub struct QualifiedConsumerInterface {
    bindings: Vec<ConsumerBinding>,
    prepared: PreparedConsumerInterface,
    _backing: HostCapacityReservation,
}

impl QualifiedConsumerInterface {
    pub fn described_id(&self) -> Option<&str> {
        self.prepared.described_id()
    }

    pub fn bindings(&self) -> &[ConsumerBinding] {
        &self.bindings
    }

    pub fn bank(&self) -> &Arc<HostResourceAccounts> {
        self.bindings[0].bank()
    }
}

/// Checked attachment of a definition to actual native, data and access
/// owners. Servient attaches it to a logical instance and admits each call.
#[derive(Clone)]
pub struct ConsumerBinding(Arc<ConsumerBindingInner>);

struct ConsumerBindingInner {
    definition: Arc<ConsumerDefinition>,
    execution: Arc<ConsumerExecution>,
    access: Arc<ConsumerServiceOwner<dyn ConsumerAccessService>>,
    identity: BindingArtifactIdentity,
    data_policy: ConsumerDataPolicy,
    data_revision: u64,
    execution_revision: u64,
    security_revision: u64,
    bank: Arc<HostResourceAccounts>,
    _funding: HostCapacityReservation,
}

impl ConsumerBinding {
    fn install(
        definition: Arc<ConsumerDefinition>,
        execution: Arc<ConsumerExecution>,
        access: Arc<ConsumerServiceOwner<dyn ConsumerAccessService>>,
        bank: Arc<HostResourceAccounts>,
    ) -> CoreResult<Self> {
        let identity = execution.registration.identity();
        let data = &execution.data;
        let data_policy = data.policy();
        let data_revision = data.qualification_revision();
        let execution_revision = execution.registration.qualification_revision();
        let security_revision = access.qualification_revision();
        let bytes = size_of::<ConsumerBindingInner>() + 2 * size_of::<usize>();
        bank.check_allocation(bytes)?;
        let funding = bank.reserve_checked(ResourceKind::EngineLiveBytesGlobalMax, bytes as u64)?;
        let binding = Self(Arc::new(ConsumerBindingInner {
            identity: BindingArtifactIdentity::new(
                PlanSetGeneration::INITIAL,
                definition.0.plan,
                identity.binding_id(),
                identity.binding_generation(),
                identity.configuration(),
                identity.artifact_compatibility(),
                BindingArtifactRole::ConsumerCall,
            ),
            definition,
            execution,
            access,
            data_policy,
            data_revision,
            execution_revision,
            security_revision,
            bank,
            _funding: funding,
        }));
        binding.check_dependencies()?;
        if !binding
            .0
            .definition
            .content()
            .supports_data(binding.data(), binding.0.definition.request_media())
            || !binding
                .access()
                .supports_security(binding.0.definition.content().security())
        {
            return Err(CoreError::UnsupportedOperation(context()));
        }
        binding.execution().qualify_finite(
            &binding.0.definition,
            binding.data(),
            binding.access(),
        )?;
        binding.check_dependencies()?;
        Ok(binding)
    }

    pub fn definition(&self) -> &Arc<ConsumerDefinition> {
        &self.0.definition
    }
    pub fn name(&self) -> Option<&str> {
        self.0.definition.name()
    }
    pub fn affordance(&self) -> &AffordanceTarget {
        self.0.definition.affordance()
    }
    pub fn operation(&self) -> Operation {
        self.0.definition.operation()
    }
    pub fn form(&self) -> u32 {
        self.0.definition.form()
    }
    pub fn binding(&self) -> BindingRegistrationIdentity {
        self.execution().identity()
    }
    pub fn artifact_ref(&self) -> BindingArtifactRef {
        BindingArtifactRef::new(self.0.identity, SlotIndex::new(0))
    }
    pub fn execution(&self) -> &HostConsumerBindingRegistration {
        &self.0.execution.registration
    }
    pub fn data(&self) -> &dyn ConsumerDataService {
        self.0.execution.data.service()
    }
    pub fn data_policy(&self) -> ConsumerDataPolicy {
        self.0.data_policy
    }
    pub fn access(&self) -> &dyn ConsumerAccessService {
        self.0.access.service()
    }
    pub fn bank(&self) -> &Arc<HostResourceAccounts> {
        &self.0.bank
    }

    /// Check live invalidation without repeating static qualification.
    pub fn check_dependencies(&self) -> CoreResult<()> {
        let policy = self.data().policy();
        let captured = self.0.data_policy;
        if self.execution().consumer_configuration() != Some(self.0.definition.configuration())
            || policy.body_bytes != captured.body_bytes
            || policy.temporary_bytes != captured.temporary_bytes
            || policy.retained_bytes != captured.retained_bytes
            || policy.encoded_selection_bytes != captured.encoded_selection_bytes
            || policy.retained_bytes != self.0.execution.data.backing_bytes()
            || self.access().retained_bytes() != self.0.access.backing_bytes()
            || !self.data().available()
            || self.data().qualification_revision() != self.0.data_revision
            || self.execution().qualification_revision() != self.0.execution_revision
            || self.access().qualification_revision() != self.0.security_revision
        {
            return Err(invalid());
        }
        Ok(())
    }

    /// Native half of call admission. The caller supplies capacity, current
    /// permission and the call's credentials before delegating here.
    pub fn start_finite(
        &self,
        request: OutboundRequest,
    ) -> Result<
        HostBindingCallBox<CoreResult<InteractionOutput>>,
        BindingInputRejection<OutboundRequest>,
    > {
        if let Err(error) = self.check_dependencies().and_then(|()| {
            if request.operation() == self.operation() && request.artifact() == self.artifact_ref()
            {
                Ok(())
            } else {
                Err(invalid())
            }
        }) {
            return Err(BindingInputRejection::new(
                request,
                BindingOperationalError::new(error),
            ));
        }
        self.execution().start_prepared_finite(
            request,
            self.0.identity,
            self.0.definition.artifact(),
            self.0.definition.configuration().result_limits(),
        )
    }
}

fn matches_site(site: AffordanceSite<'_>, target: &AffordanceTarget) -> bool {
    match (site, target) {
        (AffordanceSite::Thing, AffordanceTarget::Thing) => true,
        (AffordanceSite::Property(a), AffordanceTarget::Property(b))
        | (AffordanceSite::Action(a), AffordanceTarget::Action(b))
        | (AffordanceSite::Event(a), AffordanceTarget::Event(b)) => a == b.as_ref(),
        _ => false,
    }
}
