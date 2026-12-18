//! Ordinary Host consumption. This entry composes the direct preparer with
//! scoped installation. To install without document dependencies, use
//! `clinkz_wot_servient_finite::host_consumer` with feature `host-consumer`.
use clinkz_wot_core::CoreResult;
use core::fmt;

pub use clinkz_wot_core::host_consumer::ConsumerWorkers;
pub use clinkz_wot_planning::host_consumer::{
    ActionCompileError, ActionProvider, ConsumerBinding, ConsumerTarget, Inspection, PrepareError,
    ReadProvider, ReadSelection,
};
pub use clinkz_wot_servient_finite::host_consumer::{
    ActionEvidence, ActionFailure, ActionResponse, ConsumedThing, ConsumerClient, ConsumerDrain,
    ConsumerLimits, ConsumerScope, ControlResult, InstallFailure, InstallLocation, Invocation,
    InvocationId, InvocationState, PropertyValue, ReadFailure, RegistrationId, Terminal,
};
pub use clinkz_wot_td::individual::IndividualSource;

/// Integrated Host Servient for complete individual interfaces. Configured Bindings
/// serve subsequent admissions. Workers for a source-free deployment can use
/// the same scoped installation directly.
#[derive(Default)]
pub struct Servient {
    consumed: ConsumerScope,
    target: ConsumerTarget,
    workers: ConsumerWorkers,
}

impl Servient {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_limits(limits: ConsumerLimits) -> Self {
        Self {
            consumed: ConsumerScope::with_limits(limits),
            target: ConsumerTarget::default(),
            workers: ConsumerWorkers::default(),
        }
    }

    pub fn with_binding(mut self, binding: ConsumerBinding) -> CoreResult<Self> {
        self.add_binding(binding)?;
        Ok(self)
    }

    /// Add a capability to a running site. Committed assignments keep their workers.
    pub fn add_binding(&mut self, binding: ConsumerBinding) -> CoreResult<()> {
        binding.register(&mut self.target, &mut self.workers)
    }

    /// Configure the same restricted mixed deployment as source-free installation.
    pub fn with_pair<R, A>(mut self, check: fn(&R::Worker, &A::Worker) -> CoreResult<()>) -> Self
    where
        R: clinkz_wot_core::host_consumer::NativePropertyRead,
        A: clinkz_wot_core::host_consumer::action::NativeAction,
    {
        self.workers.pair::<R, A>(check);
        self
    }

    /// Select among configured Read implementations for future admissions.
    pub fn with_selection(mut self, selection: ReadSelection) -> Self {
        self.target = self.target.with_selection(selection);
        self
    }

    pub fn consumed(&self) -> &ConsumerScope {
        &self.consumed
    }

    pub fn inspect(&self, source: IndividualSource<'_>, max_rows: usize) -> Inspection {
        self.target.inspect(source, max_rows)
    }

    pub async fn consume(
        &self,
        source: IndividualSource<'_>,
    ) -> Result<ConsumedThing, ConsumeError> {
        self.install(None, source)
    }

    pub async fn consume_as(
        &self,
        alias: &str,
        source: IndividualSource<'_>,
    ) -> Result<ConsumedThing, ConsumeError> {
        self.install(Some(alias), source)
    }

    fn install(
        &self,
        alias: Option<&str>,
        source: IndividualSource<'_>,
    ) -> Result<ConsumedThing, ConsumeError> {
        let definition = self.target.prepare(source).map_err(ConsumeError::Prepare)?;
        self.consumed
            .install(alias, definition, &self.workers)
            .map_err(ConsumeError::Install)
    }

    pub async fn replace_if_current(
        &self,
        incumbent: &ConsumedThing,
        source: IndividualSource<'_>,
    ) -> Result<(ConsumedThing, ConsumerDrain), ConsumeError> {
        let definition = self.target.prepare(source).map_err(ConsumeError::Prepare)?;
        self.consumed
            .replace_if_current(incumbent, definition, &self.workers)
            .map_err(ConsumeError::Install)
    }

    pub async fn replace(
        &self,
        key: &str,
        source: IndividualSource<'_>,
    ) -> Result<(ConsumedThing, ConsumerDrain), ConsumeError> {
        let incumbent = self.consumed.get(key).map_err(ConsumeError::Management)?;
        self.replace_if_current(&incumbent, source).await
    }
}

#[derive(Debug)]
pub enum ConsumeError {
    Management(clinkz_wot_core::CoreError),
    Prepare(PrepareError),
    Install(InstallFailure),
}

impl fmt::Display for ConsumeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Management(error) => error.fmt(f),
            Self::Prepare(error) => error.fmt(f),
            Self::Install(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ConsumeError {}
