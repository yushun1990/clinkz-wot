//! Ordinary Host consumption. This entry composes the direct preparer with
//! scoped installation. To install without document dependencies, use
//! `clinkz_wot_servient_finite::host_consumer` with feature `host-consumer`.
use clinkz_wot_core::CoreResult;
use core::fmt;

pub use clinkz_wot_core::host_read::ReadWorkers;
pub use clinkz_wot_planning::host_read::{
    Inspection, PrepareError, ReadProvider, ReadSelection, ReadTarget,
};
pub use clinkz_wot_servient_finite::host_consumer::{
    ConsumedThing, ConsumerClient, ConsumerLimits, ConsumerScope, InstallFailure, ReadOutcome,
    RegistrationId, RemovedThing, TokioDriver,
};
pub use clinkz_wot_td::individual::IndividualSource;

/// The intended providers and independently supplied actual workers of the
/// application. The same target can prepare before these workers are present.
pub struct ReadDeployment {
    pub target: ReadTarget,
    pub workers: ReadWorkers,
}

/// Integrated management authority for one consumed namespace.
pub struct HostConsumer {
    scope: ConsumerScope,
    operator: ConsumerClient,
}

impl HostConsumer {
    pub fn new(timer: TokioDriver) -> CoreResult<Self> {
        Self::with_limits(timer, ConsumerLimits::default())
    }

    pub fn with_limits(timer: TokioDriver, limits: ConsumerLimits) -> CoreResult<Self> {
        let scope = ConsumerScope::with_limits(timer, limits)?;
        let operator = scope.client();
        Ok(Self { scope, operator })
    }

    pub fn consume(
        &self,
        source: IndividualSource<'_>,
        deployment: &ReadDeployment,
        alias: Option<&str>,
    ) -> Result<ConsumedThing, ConsumeError> {
        let definition = deployment
            .target
            .prepare(source)
            .map_err(ConsumeError::Prepare)?;
        self.scope
            .install(alias, definition, &deployment.workers)
            .map_err(ConsumeError::Install)
    }

    pub fn replace(
        &self,
        key: &str,
        incumbent: &RegistrationId,
        source: IndividualSource<'_>,
        deployment: &ReadDeployment,
    ) -> Result<ConsumedThing, ConsumeError> {
        let definition = deployment
            .target
            .prepare(source)
            .map_err(ConsumeError::Prepare)?;
        self.scope
            .replace(key, incumbent, definition, &deployment.workers)
            .map_err(ConsumeError::Install)
    }

    pub fn client(&self) -> ConsumerClient {
        self.scope.client()
    }

    pub fn lookup(&self, key: &str) -> CoreResult<Option<ConsumedThing>> {
        self.operator.lookup(key)
    }

    pub fn list(&self) -> CoreResult<std::vec::Vec<std::sync::Arc<str>>> {
        self.operator.list()
    }

    pub fn remove(&self, key: &str, incumbent: &RegistrationId) -> CoreResult<RemovedThing> {
        self.scope.remove(key, incumbent)
    }

    pub fn scope(&self) -> &ConsumerScope {
        &self.scope
    }
}

#[derive(Debug)]
pub enum ConsumeError {
    Prepare(PrepareError),
    Install(InstallFailure),
}

impl fmt::Display for ConsumeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prepare(error) => error.fmt(f),
            Self::Install(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ConsumeError {}
