//! v6 authority: current Property Read carriers and route-stage/plan-set APIs
//! are restricted implementations, not the general capability SPI. See
//! docs/spec/authority.toml and ADR-0025; no compatibility facade is promised.
//!
//! Deterministic, bounded compilation of validated Thing Descriptions.

#![no_std]

extern crate alloc;
#[cfg(all(feature = "std", feature = "validated-thing"))]
pub mod finite_producer;
#[cfg(all(feature = "std", feature = "validated-thing"))]
pub mod open_consumer;
#[cfg(all(feature = "std", feature = "validated-thing"))]
pub mod producer_composition;
#[cfg(all(feature = "std", feature = "validated-thing"))]
pub mod producer_execution;
#[cfg(all(feature = "std", feature = "validated-thing"))]
pub mod type_schema;
#[cfg(all(feature = "std", feature = "validated-thing"))]
mod uri_variables;
#[cfg(any(test, feature = "std"))]
extern crate std;

use alloc::vec::Vec;

use clinkz_wot_core::{
    BindingArtifactEnvelope, BindingArtifactRef, CoreError, CoreResult, LogicalInteractionPlan,
    PlanSetGeneration,
};
use clinkz_wot_td::thing::Thing;

mod property_read;
pub use property_read::{PropertyReadBuildCursor, PropertyReadPlanCompiler};

// The two linked planners count actual native starts and polls within one job.
const DEFAULT_COMPILER_CALLS: usize = 1024;

#[derive(Debug, Eq, PartialEq)]
struct CompilerCalls {
    used: usize,
    limit: usize,
}

impl CompilerCalls {
    fn new(limit: usize) -> Self {
        Self { used: 0, limit }
    }

    fn enter(&mut self, input: &BindingCompilerInput<'_>) -> CoreResult<()> {
        use clinkz_wot_core::{ErrorContext, ErrorPhase, RetryClass, SelectionFailureReason};
        if self.used == self.limit {
            return Err(CoreError::Selection {
                reason: SelectionFailureReason::CompilerStepLimit { limit: self.limit },
                context: ErrorContext::new(ErrorPhase::Admission, RetryClass::Never)
                    .with_operation(input.operation())
                    .with_form_index(input.form_index())
                    .with_binding(
                        input.candidate().binding_id(),
                        input.candidate().binding_generation(),
                    ),
            });
        }
        self.used += 1;
        Ok(())
    }
}

/// Borrowed immutable inputs for one plan-build transaction.
#[derive(Clone, Copy)]
pub struct PlanBuildInput<'a, R: ?Sized> {
    validated_td: &'a Thing,
    registrations: &'a R,
    plan_set_generation: PlanSetGeneration,
}

impl<'a, R: ?Sized> PlanBuildInput<'a, R> {
    /// Captures one validated TD, registration snapshot, and plan-set generation.
    pub const fn new(
        validated_td: &'a Thing,
        registrations: &'a R,
        plan_set_generation: PlanSetGeneration,
    ) -> Self {
        Self {
            validated_td,
            registrations,
            plan_set_generation,
        }
    }

    /// Returns the validated TD borrowed for this build transaction.
    pub const fn validated_td(&self) -> &'a Thing {
        self.validated_td
    }

    /// Returns the immutable registration snapshot.
    pub const fn registrations(&self) -> &'a R {
        self.registrations
    }

    /// Returns the generation reserved for the resulting immutable plan set.
    pub const fn plan_set_generation(&self) -> PlanSetGeneration {
        self.plan_set_generation
    }
}

/// Owned immutable output of one completed plan-build transaction.
#[derive(Debug, Eq, PartialEq)]
pub struct PlanBuildOutput<A> {
    logical_plans: Vec<LogicalInteractionPlan>,
    artifacts: Vec<BindingArtifactEnvelope<A>>,
    artifact_refs: Vec<BindingArtifactRef>,
}

impl<A> PlanBuildOutput<A> {
    /// Creates an owned output from its bounded plan-set projections.
    pub fn new(
        logical_plans: Vec<LogicalInteractionPlan>,
        artifacts: Vec<BindingArtifactEnvelope<A>>,
        artifact_refs: Vec<BindingArtifactRef>,
    ) -> Self {
        Self {
            logical_plans,
            artifacts,
            artifact_refs,
        }
    }

    /// Returns the owned immutable logical plans.
    pub fn logical_plans(&self) -> &[LogicalInteractionPlan] {
        &self.logical_plans
    }

    /// Returns the admitted immutable artifact envelopes.
    pub fn artifacts(&self) -> &[BindingArtifactEnvelope<A>] {
        &self.artifacts
    }

    /// Returns the compact plan-to-artifact references.
    pub fn artifact_refs(&self) -> &[BindingArtifactRef] {
        &self.artifact_refs
    }

    /// Consumes the output and returns every owned collection.
    pub fn into_parts(
        self,
    ) -> (
        Vec<LogicalInteractionPlan>,
        Vec<BindingArtifactEnvelope<A>>,
        Vec<BindingArtifactRef>,
    ) {
        (self.logical_plans, self.artifacts, self.artifact_refs)
    }
}

/// Build failure that preserves its caller-owned resumable cursor.
#[derive(Debug, Eq, PartialEq)]
pub struct PlanBuildFailure<C> {
    error: CoreError,
    cursor: C,
}

impl<C> PlanBuildFailure<C> {
    /// Creates an ownership-preserving build failure.
    pub const fn new(error: CoreError, cursor: C) -> Self {
        Self { error, cursor }
    }

    /// Borrows the structured failure.
    pub const fn error(&self) -> &CoreError {
        &self.error
    }

    /// Borrows the returned cursor.
    pub const fn cursor(&self) -> &C {
        &self.cursor
    }

    /// Consumes the failure and returns both owned values.
    pub fn into_parts(self) -> (CoreError, C) {
        (self.error, self.cursor)
    }
}

/// One bounded step of a shared plan compiler.
#[derive(Debug, Eq, PartialEq)]
#[must_use]
pub enum PlanBuildStep<C, A> {
    /// More work remains and the owned cursor is returned.
    Pending(C),
    /// The transaction completed with a TD-lifetime-free output.
    Complete(PlanBuildOutput<A>),
    /// The transaction failed and the owned cursor is returned.
    Failed(PlanBuildFailure<C>),
}

/// Shared incremental planning contract over one registration snapshot type.
pub trait PlanCompiler<R: ?Sized> {
    /// Pure caller-owned resumable build state.
    type Cursor;
    /// Immutable protocol-specific artifact payload.
    type Artifact;

    /// Creates pure build cursor state.
    fn start(&self, input: &PlanBuildInput<'_, R>) -> CoreResult<Self::Cursor>;

    /// Performs bounded deterministic progress.
    fn step(
        &self,
        input: &PlanBuildInput<'_, R>,
        cursor: Self::Cursor,
    ) -> PlanBuildStep<Self::Cursor, Self::Artifact>;
}

pub mod binding_compiler;
pub mod binding_registration;
pub use binding_compiler::*;
pub use binding_registration::*;

#[cfg(all(feature = "std", feature = "validated-thing"))]
mod producer_property_read;
#[cfg(all(feature = "std", feature = "validated-thing"))]
pub use producer_property_read::{
    ProducerPropertyReadAdmission, ProducerPropertyReadStep, ResolvedProducerInput,
};

#[cfg(all(feature = "std", feature = "validated-thing"))]
pub mod security;

/// Common finite response preparation; native identification stays Binding-owned.
#[cfg(all(feature = "std", feature = "validated-thing"))]
pub mod responses;
