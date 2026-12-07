//! Explicit HTTP compile-once / checked-bind-many through the existing owned SPI.
use super::*;
use clinkz_wot_planning::{open_consumer::ConsumerPreparationTarget, *};
enum Mode {
    Compile,
    Bind(HttpRequestDefinition),
}
struct Compiler {
    config: HttpConsumerConfig,
    mode: Mode,
    compilations: AtomicUsize,
    checks: AtomicUsize,
    bindings: AtomicUsize,
}

/// Explicit preparation capability, independent of any Thing or executor.
/// `new` lowers each selected mapping; `with_definition` only checks dependencies
/// and binds destinations, refusing changed dependencies without recompiling.
/// Keep a clone to observe actual work; no lookup table or automatic cache exists.
#[derive(Clone)]
pub struct HttpDefinitionCompiler(Arc<Compiler>);
impl HttpDefinitionCompiler {
    pub fn new(config: HttpConsumerConfig) -> Self {
        Self::create(config, Mode::Compile)
    }
    pub fn with_definition(
        config: HttpConsumerConfig,
        definition: &HttpRequestDefinition,
    ) -> CoreResult<Self> {
        if definition.0.configuration != config.configuration {
            return Err(crate::compiler::unsupported());
        }
        Ok(Self::create(config, Mode::Bind(definition.clone())))
    }
    fn create(config: HttpConsumerConfig, mode: Mode) -> Self {
        Self(Arc::new(Compiler {
            config,
            mode,
            compilations: AtomicUsize::new(0),
            checks: AtomicUsize::new(0),
            bindings: AtomicUsize::new(0),
        }))
    }
    /// Number of actual native lowerings, including unsuccessful attempts.
    pub fn native_compilations(&self) -> usize {
        self.0.compilations.load(Ordering::Relaxed)
    }
    pub fn dependency_checks(&self) -> usize {
        self.0.checks.load(Ordering::Relaxed)
    }
    pub fn instance_bindings(&self) -> usize {
        self.0.bindings.load(Ordering::Relaxed)
    }
    /// Supply this compiler as a target without creating any execution owner.
    pub fn preparation_target(
        &self,
        id: BindingId,
        security: HttpConsumerSecurity,
    ) -> CoreResult<ConsumerPreparationTarget> {
        let compiler = HostBindingCompilerRegistration::try_new_semantic(self.clone())
            .map_err(|e| e.error().error().clone())?;
        Ok(super::preparation_target(id, compiler, security))
    }
    fn construct(&self, input: ResolvedBindingInput<'_>) -> CoreResult<HttpBoundRequest> {
        // Concrete destination/template syntax is always instance work. In
        // particular, a template is never silently retargeted into a collection.
        HttpCompiler::for_finite(self.0.config).qualify_target(input)?;
        if input.target.len() > self.0.config.configuration.target_capacity() {
            return Err(crate::compiler::unsupported());
        }
        let definition = match &self.0.mode {
            Mode::Bind(definition) => {
                self.0.checks.fetch_add(1, Ordering::Relaxed);
                let current = HttpCompiler::for_finite(self.0.config).extract(input)?;
                if current != definition.0.input {
                    return Err(crate::compiler::unsupported());
                }
                definition.clone()
            }
            Mode::Compile => {
                let normalized = HttpCompiler::for_finite(self.0.config).extract(input)?;
                self.0.compilations.fetch_add(1, Ordering::Relaxed);
                let instructions = normalized.lower()?;
                let normalized = normalized.into_owned();
                HttpRequestDefinition(Arc::new(CompiledRequest {
                    configuration: self.0.config.configuration,
                    instructions,
                    input: normalized,
                }))
            }
        };
        let mut target = [0; 256];
        target[..input.target.len()].copy_from_slice(input.target.as_bytes());
        self.0.bindings.fetch_add(1, Ordering::Relaxed);
        Ok(HttpBoundRequest {
            definition,
            target,
            target_len: input.target.len() as u16,
        })
    }
}

impl HostSemanticCompiler for HttpDefinitionCompiler {
    type Artifact = HttpBoundRequest;
    fn compatibility(&self) -> BindingArtifactCompatibility {
        COMPATIBILITY
    }
    fn configuration(&self) -> ConsumerBindingConfiguration {
        self.0.config.configuration
    }
    fn compile(&self, input: ResolvedBindingInput<'_>) -> CoreResult<Self::Artifact> {
        self.construct(input)
    }
}
