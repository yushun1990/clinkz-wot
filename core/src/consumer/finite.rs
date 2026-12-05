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
pub struct ConsumerDefinition {
    input: ConsumerDefinitionInput,
    // A complete-interface builder owns this allocation through the last Arc.
    allocation: Option<HostCapacityReservation>,
}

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
    /// Construct a definition in caller-owned storage. A complete-interface
    /// builder funds its own allocation when it installs a fresh entry.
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
        Ok(Self {
            input,
            allocation: None,
        })
    }

    pub fn content(&self) -> &Arc<PreparedConsumerContent> {
        &self.input.content
    }
    pub fn name(&self) -> Option<&str> {
        self.affordance().name()
    }
    pub fn affordance(&self) -> &AffordanceTarget {
        self.input.content.affordance()
    }
    pub fn operation(&self) -> Operation {
        self.input.content.operation()
    }
    pub fn form(&self) -> u32 {
        self.input.form
    }
    pub fn plan(&self) -> PlanId {
        self.input.plan
    }
    pub fn request_media(&self) -> &str {
        &self.input.content_type
    }
    pub fn target(&self) -> &str {
        &self.input.target
    }
    /// Selection label from the supplied preparation targets.
    pub fn binding(&self) -> BindingId {
        self.input.binding
    }
    pub fn artifact(&self) -> &BindingArtifact<HostBindingArtifact> {
        &self.input.artifact
    }
    pub fn configuration(&self) -> ConsumerBindingConfiguration {
        self.input.configuration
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
        // A complete publication must be able to examine the original leases
        // of every entry within a fixed bound.
        if input.funding.len() > K::ALL.len() {
            return Err(invalid());
        }
        let mut definition = ConsumerDefinition::try_new(input)
            .map_err(|rejection| rejection.error().error().clone())?;
        let len = self.definitions.len();
        if len == MAX_CONSUMER_OPERATIONS {
            return Err(busy());
        }
        // The entry can outlive the interface through a cloned reference.
        let entry_bytes = core::alloc::Layout::new::<[usize; 2]>()
            .extend(core::alloc::Layout::new::<ConsumerDefinition>())
            .map_err(|_| busy())?
            .0
            .pad_to_align()
            .size();
        self.bank.check_allocation(entry_bytes)?;
        definition.allocation = Some(
            self.bank
                .reserve_checked(K::EngineLiveBytesGlobalMax, entry_bytes as u64)?,
        );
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

    /// Revalidate the complete live dependency set for passive publication.
    pub fn check_dependencies(&self) -> Result<(), (Option<usize>, CoreError)> {
        let _turn = registration::QualificationTurn::enter().map_err(|error| (None, error))?;
        ConsumerBinding::check_dependency_set(&self.bindings)
            .map_err(|(index, error)| (Some(index), error))
    }

    /// Original charges this complete interface must retain while starting a call.
    /// Physical content and worker owners may be shared by multiple entries.
    pub fn retained_on<const N: usize>(
        &self,
        bank: &HostResourceAccounts,
        kinds: [ResourceKind; N],
    ) -> [u64; N] {
        let mut retained = [0; N];
        let mut add = |lease: &HostCapacityReservation| {
            for (total, kind) in retained.iter_mut().zip(kinds) {
                *total += lease.amount_on(bank, kind);
            }
        };
        let prepared = &self.prepared.0;
        add(&self._backing);
        add(&prepared._bytes);
        add(&prepared._cleanup);
        for (index, binding) in self.bindings.iter().enumerate() {
            let owner = &binding.0;
            let previous = &self.bindings[..index];
            // Each binding and its freshly lowered definition belong to a
            // different obligation. The dependencies below can be shared.
            add(&owner._funding);
            owner.definition.input.funding.iter().for_each(&mut add);
            owner.definition.allocation.iter().for_each(&mut add);
            if !previous
                .iter()
                .any(|old| Arc::ptr_eq(old.definition().content(), owner.definition.content()))
            {
                owner
                    .definition
                    .content()
                    ._funding
                    .iter()
                    .for_each(&mut add);
            }
            if !previous
                .iter()
                .any(|old| Arc::ptr_eq(&old.0.execution, &owner.execution))
            {
                owner.execution._funding.iter().for_each(&mut add);
            }
            if !previous
                .iter()
                .any(|old| Arc::ptr_eq(&old.0.execution.data, &owner.execution.data))
            {
                owner.execution.data._funding.iter().for_each(&mut add);
            }
            if !previous
                .iter()
                .any(|old| Arc::ptr_eq(&old.0.access, &owner.access))
            {
                owner.access._funding.iter().for_each(&mut add);
            }
        }
        retained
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
    minimum_request_body: Option<u64>,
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
        let minimum_request_body = definition.content().qualify_bodies(
            data.service(),
            data_policy,
            definition.configuration(),
            definition.request_media(),
        )?;
        if let Some(body) = minimum_request_body {
            if definition.operation() == Operation::ReadMultipleProperties
                && Payload::backing_bytes(
                    usize::try_from(body).map_err(|_| invalid())?,
                    definition.request_media().len(),
                    0,
                )
                .ok_or_else(invalid)? as u64
                    > data_policy.encoded_selection_bytes
            {
                return Err(invalid());
            }
        }
        if !access.supports_security(definition.content().security()) {
            return Err(CoreError::UnsupportedOperation(context()));
        }
        execution
            .registration
            .qualify_finite(&definition, data.service(), access.service())?;
        let bytes = size_of::<ConsumerBindingInner>() + 2 * size_of::<usize>();
        bank.check_allocation(bytes)?;
        let funding = bank.reserve_checked(ResourceKind::EngineLiveBytesGlobalMax, bytes as u64)?;
        let binding = Self(Arc::new(ConsumerBindingInner {
            identity: BindingArtifactIdentity::new(
                PlanSetGeneration::INITIAL,
                definition.plan(),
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
            minimum_request_body,
            data_revision,
            execution_revision,
            security_revision,
            bank,
            _funding: funding,
        }));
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
    /// Body bytes of the codec's qualified mandatory request, when present.
    pub fn minimum_request_body_bytes(&self) -> Option<u64> {
        self.0.minimum_request_body
    }
    pub fn request_body_limit(&self) -> u64 {
        self.0
            .definition
            .configuration()
            .request_body_bytes()
            .min(self.0.data_policy.body_bytes)
    }
    pub fn access(&self) -> &dyn ConsumerAccessService {
        self.0.access.service()
    }
    pub fn bank(&self) -> &Arc<HostResourceAccounts> {
        &self.0.bank
    }

    /// Check live invalidation without repeating static qualification.
    pub fn check_dependencies(&self) -> CoreResult<()> {
        self.linked_availability().map(|_| ())
    }

    fn linked_availability(&self) -> CoreResult<ConsumerAvailability> {
        let policy = self.data().policy();
        let captured = self.0.data_policy;
        let availability = self.data().availability();
        if self.execution().consumer_configuration() != Some(self.0.definition.configuration())
            || policy.body_bytes != captured.body_bytes
            || policy.temporary_bytes != captured.temporary_bytes
            || policy.retained_bytes != captured.retained_bytes
            || policy.encoded_selection_bytes != captured.encoded_selection_bytes
            || policy.retained_bytes != self.0.execution.data.backing_bytes()
            || self.access().retained_bytes() != self.0.access.backing_bytes()
            || !availability.is_available()
            || self.data().qualification_revision() != self.0.data_revision
            || self.execution().qualification_revision() != self.0.execution_revision
            || self.access().qualification_revision() != self.0.security_revision
        {
            return Err(invalid());
        }
        Ok(availability)
    }

    fn check_dependency_set(bindings: &[Self]) -> Result<(), (usize, CoreError)> {
        // Two collects of non-reusable revisions establish one common instant
        // between the passes. All executable support revisions must match the
        // installed revisions in both passes; availability can recover between
        // turns, but must retain its generation throughout this observation.
        let mut first = [ConsumerAvailability::AVAILABLE; MAX_CONSUMER_OPERATIONS];
        for (index, binding) in bindings.iter().enumerate() {
            first[index] = binding
                .linked_availability()
                .map_err(|error| (index, error))?;
        }
        for (index, binding) in bindings.iter().enumerate() {
            let current = binding
                .linked_availability()
                .map_err(|error| (index, error))?;
            if current != first[index] {
                return Err((index, invalid()));
            }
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
            if request.operation() == self.operation()
                && request.artifact() == self.artifact_ref()
                && request
                    .input()
                    .is_none_or(|payload| payload.body.len() as u64 <= self.request_body_limit())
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
