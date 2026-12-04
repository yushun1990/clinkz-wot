use super::*;

const MAX_REGISTRATIONS: usize = 32;
const MAX_OPERATIONS: usize = 128;

pub struct ConsumerExecutionInput {
    pub execution: HostConsumerBindingRegistration,
    pub services: ConsumerServices,
}
/// Explicit service ownership for composition across independently funded
/// registries/Servients. Clone the same owner for shared backing; unrelated
/// data and access owners (and their original banks) may be combined freely.
/// Retention grants no credentials, permission or logical interaction authority.
pub struct RetainedConsumerExecutionInput {
    pub execution: HostConsumerBindingRegistration,
    pub data: Arc<ConsumerServiceOwner<dyn ConsumerDataService>>,
    pub access: Arc<ConsumerServiceOwner<dyn ConsumerAccessService>>,
}
type DataOwner = Arc<ConsumerServiceOwner<dyn ConsumerDataService>>;
type AccessOwner = Arc<ConsumerServiceOwner<dyn ConsumerAccessService>>;
type RegistrationFunding = (DataOwner, AccessOwner, Vec<HostCapacityReservation>);

// One admission/rollback implementation for raw startup adoption and explicit
// retained composition. Only the service-ownership acquisition differs.
trait RegistryInput: Sized {
    fn execution(&self) -> &HostConsumerBindingRegistration;
    fn into_execution(self) -> HostConsumerBindingRegistration;
    fn service_owners(
        &self,
        previous: &[Self],
        funded: &[RegistrationFunding],
        bank: &Arc<HostResourceAccounts>,
    ) -> CoreResult<(DataOwner, AccessOwner)>;
}
impl RegistryInput for ConsumerExecutionInput {
    fn execution(&self) -> &HostConsumerBindingRegistration {
        &self.execution
    }
    fn into_execution(self) -> HostConsumerBindingRegistration {
        self.execution
    }
    fn service_owners(
        &self,
        previous: &[Self],
        funded: &[RegistrationFunding],
        bank: &Arc<HostResourceAccounts>,
    ) -> CoreResult<(DataOwner, AccessOwner)> {
        // Raw aliases are recognized only within this construction. A caller
        // sharing services across constructions must propagate retained owners.
        let data = match previous
            .iter()
            .position(|old| Arc::ptr_eq(&old.services.data, &self.services.data))
        {
            Some(first) => funded[first].0.clone(),
            None => ConsumerServiceOwner::retain_data(self.services.data.clone(), bank)
                .map_err(|e| e.error().error().clone())?,
        };
        let access = match previous
            .iter()
            .position(|old| Arc::ptr_eq(&old.services.access, &self.services.access))
        {
            Some(first) => funded[first].1.clone(),
            None => ConsumerServiceOwner::retain_access(self.services.access.clone(), bank)
                .map_err(|e| e.error().error().clone())?,
        };
        Ok((data, access))
    }
}
impl RegistryInput for RetainedConsumerExecutionInput {
    fn execution(&self) -> &HostConsumerBindingRegistration {
        &self.execution
    }
    fn into_execution(self) -> HostConsumerBindingRegistration {
        self.execution
    }
    fn service_owners(
        &self,
        _: &[Self],
        _: &[RegistrationFunding],
        _: &Arc<HostResourceAccounts>,
    ) -> CoreResult<(DataOwner, AccessOwner)> {
        if self.data.policy().retained_bytes != self.data.backing_bytes()
            || self.access.retained_bytes() != self.access.backing_bytes()
        {
            return Err(invalid());
        }
        Ok((self.data.clone(), self.access.clone()))
    }
}
pub(super) struct ConsumerExecution {
    pub(super) registration: HostConsumerBindingRegistration,
    pub(super) data: DataOwner,
    _funding: Vec<HostCapacityReservation>,
}

struct Registration {
    execution: Arc<ConsumerExecution>,
    access: AccessOwner,
}

/// Actual executor and service owners for source-free finite installation.
pub struct ConsumerExecutionRegistry {
    registrations: Vec<Registration>,
    _records: Vec<HostCapacityReservation>,
}
impl ConsumerExecutionRegistry {
    /// Adopt raw services at this bank, matching aliases within these inputs.
    /// The caller must not independently adopt the same backing elsewhere. Use
    /// `try_from_retained` for services shared across registry/Servient roots.
    pub fn try_new(
        inputs: Vec<ConsumerExecutionInput>,
        bank: &Arc<HostResourceAccounts>,
    ) -> Result<Self, BindingInputRejection<Vec<ConsumerExecutionInput>>> {
        Self::build(inputs, bank)
    }

    /// Import original service owners without acquiring or moving their backing
    /// reservations. This bank funds this registry's records, references and
    /// actual native registrations. Refusal returns every protected input.
    pub fn try_from_retained(
        inputs: Vec<RetainedConsumerExecutionInput>,
        bank: &Arc<HostResourceAccounts>,
    ) -> Result<Self, BindingInputRejection<Vec<RetainedConsumerExecutionInput>>> {
        Self::build(inputs, bank)
    }

    fn build<T: RegistryInput>(
        inputs: Vec<T>,
        bank: &Arc<HostResourceAccounts>,
    ) -> Result<Self, BindingInputRejection<Vec<T>>> {
        let valid = !inputs.is_empty()
            && inputs.len() <= MAX_REGISTRATIONS
            && inputs.iter().enumerate().all(|(i, input)| {
                !inputs[..i].iter().any(|old| {
                    old.execution().identity().binding_id()
                        == input.execution().identity().binding_id()
                })
            });
        if !valid {
            return Err(BindingInputRejection::new(
                inputs,
                BindingOperationalError::new(invalid()),
            ));
        }
        let records = match reserve(
            bank,
            &[(
                ResourceKind::EngineLiveBytesGlobalMax,
                ::core::mem::size_of::<Self>() as u64
                    + inputs.len() as u64 * ::core::mem::size_of::<Registration>() as u64
                    + 128,
            )],
        ) {
            Ok(records) => records,
            Err(error) => {
                return Err(BindingInputRejection::new(
                    inputs,
                    BindingOperationalError::new(error),
                ));
            }
        };
        let mut registrations = Vec::new();
        if registrations.try_reserve_exact(inputs.len()).is_err() {
            return Err(BindingInputRejection::new(
                inputs,
                BindingOperationalError::new(busy()),
            ));
        }
        let mut services: Vec<RegistrationFunding> = Vec::new();
        if services.try_reserve_exact(inputs.len()).is_err() {
            return Err(BindingInputRejection::new(
                inputs,
                BindingOperationalError::new(busy()),
            ));
        }
        for (i, input) in inputs.iter().enumerate() {
            let owners = (|| {
                let (data, access) = input.service_owners(&inputs[..i], &services, bank)?;
                Ok::<_, CoreError>((
                    data,
                    access,
                    reserve(
                        bank,
                        &[(
                            ResourceKind::EngineLiveBytesGlobalMax,
                            input
                                .execution()
                                .resources()
                                .admitted()
                                .retained_bytes()
                                .checked_add(
                                    ::core::mem::size_of::<ConsumerExecution>() as u64 + 128,
                                )
                                .ok_or_else(invalid)?,
                        )],
                    )?,
                ))
            })();
            match owners {
                Ok(owners) => services.push(owners),
                Err(error) => {
                    return Err(BindingInputRejection::new(
                        inputs,
                        BindingOperationalError::new(error),
                    ));
                }
            }
        }
        for (input, (data, access, execution_funding)) in inputs.into_iter().zip(services) {
            registrations.push(Registration {
                execution: Arc::new(ConsumerExecution {
                    registration: input.into_execution(),
                    data,
                    _funding: execution_funding,
                }),
                access,
            });
        }
        Ok(Self {
            registrations,
            _records: records,
        })
    }

    /// Qualify a single definition against an explicitly supplied live
    /// registration. The preparation selection label can differ from this ID.
    pub fn install_definition(
        &self,
        definition: &Arc<ConsumerDefinition>,
        executor: BindingId,
        bank: Arc<HostResourceAccounts>,
    ) -> CoreResult<ConsumerBinding> {
        let entry = self.registration(executor)?;
        ConsumerBinding::install(
            definition.clone(),
            entry.execution.clone(),
            entry.access.clone(),
            bank,
        )
    }

    /// Attach an original access owner for this instance while sharing the
    /// registered executor and data backing with other installations.
    pub fn install_with_access(
        &self,
        definition: &Arc<ConsumerDefinition>,
        executor: BindingId,
        access: &Arc<ConsumerServiceOwner<dyn ConsumerAccessService>>,
        bank: Arc<HostResourceAccounts>,
    ) -> CoreResult<ConsumerBinding> {
        let entry = self.registration(executor)?;
        ConsumerBinding::install(
            definition.clone(),
            entry.execution.clone(),
            access.clone(),
            bank,
        )
    }

    fn registration(&self, executor: BindingId) -> CoreResult<&Registration> {
        self.registrations
            .iter()
            .find(|entry| entry.execution.registration.identity().binding_id() == executor)
            .ok_or_else(|| CoreError::NotFound(context()))
    }

    /// Qualify an intact [`PreparedConsumerInterface`] against actual execution
    /// workers, returning a move-only [`QualifiedConsumerInterface`] carrying
    /// the installed bindings, their backing, and the described TD ID.
    pub fn qualify_interface(
        &self,
        interface: &PreparedConsumerInterface,
        bank: Arc<HostResourceAccounts>,
    ) -> Result<QualifiedConsumerInterface, (Option<usize>, CoreError)> {
        let (bindings, funding) = self.install_located(interface.definitions(), bank)?;
        let described_id = interface.described_id().map(Box::from);
        Ok(QualifiedConsumerInterface {
            described_id,
            bindings,
            funding,
        })
    }

    /// Install a set using matching selection labels, returning the failing
    /// definition index if actual-worker qualification fails. A refusal drops
    /// every provisional attachment cleanly.
    #[allow(clippy::type_complexity)]
    pub fn install_located(
        &self,
        definitions: &[Arc<ConsumerDefinition>],
        bank: Arc<HostResourceAccounts>,
    ) -> Result<(Vec<ConsumerBinding>, Vec<HostCapacityReservation>), (Option<usize>, CoreError)>
    {
        if definitions.is_empty() || definitions.len() > MAX_OPERATIONS {
            return Err((None, invalid()));
        }
        let funding = reserve(
            &bank,
            &[(
                ResourceKind::EngineLiveBytesGlobalMax,
                (definitions.len() * core::mem::size_of::<ConsumerBinding>()) as u64 + 128,
            )],
        )
        .map_err(|e| (None, e))?;
        let mut installed = Vec::new();
        installed
            .try_reserve_exact(definitions.len())
            .map_err(|_| (None, busy()))?;
        for (index, definition) in definitions.iter().enumerate() {
            installed.push(
                self.install_definition(definition, definition.binding(), bank.clone())
                    .map_err(|e| (Some(index), e))?,
            );
        }
        for (index, binding) in installed.iter().enumerate() {
            binding.check_dependencies().map_err(|e| (Some(index), e))?;
        }
        Ok((installed, funding))
    }

    /// Install a set using matching selection labels. The result owns its
    /// runtime vector backing. A refusal drops every provisional attachment.
    pub fn install(
        &self,
        definitions: &[Arc<ConsumerDefinition>],
        bank: Arc<HostResourceAccounts>,
    ) -> CoreResult<(Vec<ConsumerBinding>, Vec<HostCapacityReservation>)> {
        self.install_located(definitions, bank).map_err(|(_, e)| e)
    }
}
