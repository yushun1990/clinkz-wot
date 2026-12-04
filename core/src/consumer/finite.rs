//! Immutable finite definitions and their source-free installation.
use super::*;
use clinkz_wot_foundation::SlotIndex;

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

/// Intact, immutable whole-interface result of complete-TD preparation.
///
/// Carries all selected definitions of a complete described Thing interface
/// together with its optional described public ID (`thing.id`) and exact
/// demand-sized container backing. Ordinary admission accepts this intact
/// bundle rather than arbitrary slices or subsets from `prepare_required`.
#[derive(Clone)]
pub struct PreparedConsumerInterface(Arc<PreparedConsumerInterfaceInner>);

struct PreparedConsumerInterfaceInner {
    described_id: Option<Box<str>>,
    definitions: Vec<Arc<ConsumerDefinition>>,
    _funding: Vec<HostCapacityReservation>,
}

impl PreparedConsumerInterface {
    /// Assemble an intact whole-interface bundle from complete-interface
    /// preparation or a trusted source-free preparation boundary.
    pub fn try_from_complete_preparation(
        described_id: Option<Box<str>>,
        definitions: Vec<Arc<ConsumerDefinition>>,
        funding: Vec<HostCapacityReservation>,
    ) -> CoreResult<Self> {
        if definitions.is_empty() || definitions.len() > 128 {
            return Err(invalid());
        }
        if let Some(id) = &described_id {
            if id.is_empty() || id.len() > 2048 {
                return Err(invalid());
            }
        }
        for (i, def) in definitions.iter().enumerate() {
            if definitions[..i].iter().any(|prev| {
                prev.operation() == def.operation() && prev.affordance() == def.affordance()
            }) {
                return Err(invalid());
            }
        }
        Ok(Self(Arc::new(PreparedConsumerInterfaceInner {
            described_id,
            definitions,
            _funding: funding,
        })))
    }

    /// Returns the TD's described public `id`, if present.
    pub fn described_id(&self) -> Option<&str> {
        self.0.described_id.as_deref()
    }

    /// Returns all executable definitions covering the complete interface.
    pub fn definitions(&self) -> &[Arc<ConsumerDefinition>] {
        &self.0.definitions
    }
}

/// Move-only, worker-qualified whole-interface bundle carrying installed
/// bindings together with their exact backing reservations and described ID.
///
/// Returned by [`ConsumerExecutionRegistry::qualify_interface`]. On admission
/// or replacement refusal, this complete bundle is returned intact so the
/// caller retains every binding and reservation.
pub struct QualifiedConsumerInterface {
    described_id: Option<Box<str>>,
    bindings: Vec<ConsumerBinding>,
    funding: Vec<HostCapacityReservation>,
}

impl QualifiedConsumerInterface {
    /// Reconstruct from parts (e.g., when recovering from a failed attachment).
    pub fn try_from_parts(
        described_id: Option<Box<str>>,
        bindings: Vec<ConsumerBinding>,
        funding: Vec<HostCapacityReservation>,
    ) -> Result<Self, BindingInputRejection<(Vec<ConsumerBinding>, Vec<HostCapacityReservation>)>>
    {
        if bindings.is_empty() || bindings.len() > 128 {
            return Err(BindingInputRejection::new(
                (bindings, funding),
                BindingOperationalError::new(invalid()),
            ));
        }
        if let Some(id) = &described_id {
            if id.is_empty() || id.len() > 2048 {
                return Err(BindingInputRejection::new(
                    (bindings, funding),
                    BindingOperationalError::new(invalid()),
                ));
            }
        }
        let bank = bindings[0].bank();
        if bindings.iter().any(|b| !Arc::ptr_eq(b.bank(), bank)) {
            return Err(BindingInputRejection::new(
                (bindings, funding),
                BindingOperationalError::new(invalid()),
            ));
        }
        for (i, binding) in bindings.iter().enumerate() {
            if bindings[..i].iter().any(|prev| {
                prev.operation() == binding.operation()
                    && prev.affordance() == binding.affordance()
            }) {
                return Err(BindingInputRejection::new(
                    (bindings, funding),
                    BindingOperationalError::new(invalid()),
                ));
            }
        }
        Ok(Self {
            described_id,
            bindings,
            funding,
        })
    }

    pub fn described_id(&self) -> Option<&str> {
        self.described_id.as_deref()
    }

    pub fn bindings(&self) -> &[ConsumerBinding] {
        &self.bindings
    }

    pub fn bank(&self) -> &Arc<HostResourceAccounts> {
        self.bindings[0].bank()
    }

    /// Re-verify live dependency revisions and availability across all bindings.
    pub fn check_dependencies(&self) -> CoreResult<()> {
        self.check_dependencies_located().map_err(|(_, e)| e)
    }

    /// Located dependency check returning the index of the first stale binding.
    pub fn check_dependencies_located(&self) -> Result<(), (Option<usize>, CoreError)> {
        for (index, binding) in self.bindings.iter().enumerate() {
            binding
                .check_dependencies()
                .map_err(|e| (Some(index), e))?;
        }
        Ok(())
    }

    pub fn into_parts(
        self,
    ) -> (
        Option<Box<str>>,
        Vec<ConsumerBinding>,
        Vec<HostCapacityReservation>,
    ) {
        (self.described_id, self.bindings, self.funding)
    }
}

/// Checked attachment of a definition to actual native, data and access
/// owners. Servient attaches it to a logical instance and admits each call.
pub struct ConsumerBinding {
    definition: Arc<ConsumerDefinition>,
    execution: Arc<ConsumerExecution>,
    access: Arc<ConsumerServiceOwner<dyn ConsumerAccessService>>,
    identity: BindingArtifactIdentity,
    data_policy: ConsumerDataPolicy,
    data_revision: u64,
    execution_revision: u64,
    security_revision: u64,
    bank: Arc<HostResourceAccounts>,
    _funding: Vec<HostCapacityReservation>,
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
        let funding = reserve(
            &bank,
            &[(
                ResourceKind::EngineLiveBytesGlobalMax,
                core::mem::size_of::<Self>() as u64 + 128,
            )],
        )?;
        let binding = Self {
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
        };
        binding.check_dependencies()?;
        if !binding
            .definition
            .content()
            .supports_data(binding.data(), binding.definition.request_media())
            || !binding
                .access()
                .supports_security(binding.definition.content().security())
        {
            return Err(CoreError::UnsupportedOperation(context()));
        }
        binding.execution().qualify_finite(
            &binding.definition,
            binding.data(),
            binding.access(),
        )?;
        binding.check_dependencies()?;
        Ok(binding)
    }

    pub fn definition(&self) -> &Arc<ConsumerDefinition> {
        &self.definition
    }
    pub fn name(&self) -> Option<&str> {
        self.definition.name()
    }
    pub fn affordance(&self) -> &AffordanceTarget {
        self.definition.affordance()
    }
    pub fn operation(&self) -> Operation {
        self.definition.operation()
    }
    pub fn form(&self) -> u32 {
        self.definition.form()
    }
    pub fn binding(&self) -> BindingRegistrationIdentity {
        self.execution().identity()
    }
    pub fn artifact_ref(&self) -> BindingArtifactRef {
        BindingArtifactRef::new(self.identity, SlotIndex::new(0))
    }
    pub fn execution(&self) -> &HostConsumerBindingRegistration {
        &self.execution.registration
    }
    pub fn data(&self) -> &dyn ConsumerDataService {
        self.execution.data.service()
    }
    pub fn data_policy(&self) -> ConsumerDataPolicy {
        self.data_policy
    }
    pub fn access(&self) -> &dyn ConsumerAccessService {
        self.access.service()
    }
    pub fn bank(&self) -> &Arc<HostResourceAccounts> {
        &self.bank
    }

    /// Check live invalidation without repeating static qualification.
    pub fn check_dependencies(&self) -> CoreResult<()> {
        let policy = self.data().policy();
        let captured = self.data_policy;
        if self.execution().consumer_configuration() != Some(self.definition.configuration())
            || policy.body_bytes != captured.body_bytes
            || policy.temporary_bytes != captured.temporary_bytes
            || policy.retained_bytes != captured.retained_bytes
            || policy.encoded_selection_bytes != captured.encoded_selection_bytes
            || policy.retained_bytes != self.execution.data.backing_bytes()
            || self.access().retained_bytes() != self.access.backing_bytes()
            || !self.data().available()
            || self.data().qualification_revision() != self.data_revision
            || self.execution().qualification_revision() != self.execution_revision
            || self.access().qualification_revision() != self.security_revision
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
            self.identity,
            self.definition.artifact(),
            self.definition.configuration().result_limits(),
        )
    }
}
