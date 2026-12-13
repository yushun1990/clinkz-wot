//! HTTP-specific immutable compilation, separate from a checked destination.
use crate::*;
use clinkz_wot_core::{consumer::ConsumerDefinition, host_accounts::*};

#[cfg(feature = "prepare")]
pub(crate) mod preparation;

// Field order keeps the original capacity alive through physical destruction.
struct CompiledRequest {
    configuration: ConsumerBindingConfiguration,
    instructions: HttpInstructions,
    #[cfg_attr(not(feature = "prepare"), allow(dead_code))]
    input: crate::program::HttpRequestInput<'static>,
    _funding: [HostCapacityReservation; 5],
}

/// One explicit, source-free HTTP definition. Contains no endpoint, executor,
/// credentials, policy, instance authority or native resource. Clones retain
/// the same physical instructions and their original account; there is no cache.
#[derive(Clone)]
pub struct HttpRequestDefinition(Arc<CompiledRequest>);
impl HttpRequestDefinition {
    /// Extract the immutable compilation from a mapping made with
    /// `HttpDefinitionCompiler`. Ordinary endpoint-specialized artifacts do not
    /// establish a reusable dependency contract and return `None`.
    pub fn from_prepared(mapping: &ConsumerDefinition) -> Option<Self> {
        mapping
            .artifact()
            .try_payload::<HttpBoundRequest>(COMPATIBILITY)
            .map(|bound| bound.definition.clone())
    }
    pub fn shares_compilation_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Opaque owned artifact for one freshly qualified destination. Construction
/// belongs to HTTP preparation; this artifact carries no logical authority.
pub struct HttpBoundRequest {
    definition: HttpRequestDefinition,
    target: [u8; 256],
    target_len: u16,
}

pub(crate) fn matches_configuration(
    artifact: &BindingArtifact<HostBindingArtifact>,
    configuration: ConsumerBindingConfiguration,
) -> bool {
    artifact
        .try_payload::<HttpBoundRequest>(COMPATIBILITY)
        .is_none_or(|bound| bound.definition.0.configuration == configuration)
}

pub(crate) fn instructions(
    artifact: &BindingArtifact<HostBindingArtifact>,
) -> Option<HttpArtifact> {
    if let Some(bound) = artifact.try_payload::<HttpBoundRequest>(COMPATIBILITY) {
        Some(HttpArtifact {
            instructions: bound.definition.0.instructions,
            target: bound.target,
            target_len: bound.target_len,
        })
    } else {
        // Ordinary preparation can specialize the instructions to one destination.
        artifact.try_payload::<HttpArtifact>(COMPATIBILITY).copied()
    }
}
