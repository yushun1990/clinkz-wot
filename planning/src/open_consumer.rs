//! Independent Consumer preparation. Common TD admission is shared; native
//! compilation is portable, owned and incremental. Only completed source-free
//! definitions cross into execution. Finite and notification lifecycles remain
//! separate. Continuing Action and notification preparation have separate entry points.
mod action;
mod admission;
pub use admission::ConsumerPreparationBounds;
mod finite;
mod notification;
use crate::producer_composition::FormSite;
use crate::*;
pub use action::*;
use alloc::{sync::Arc, vec::Vec};
use clinkz_wot_core::{consumer::*, *};
use clinkz_wot_foundation::{Generation, SlotIndex};
use clinkz_wot_td::{
    semantic::{SecurityDetails, UriVariableScope},
    thing::Thing,
    *,
};
pub use finite::*;
pub use notification::*;

const MAX_REGISTRATIONS: usize = 32;

type CapabilityCheck = dyn Fn(&ConsumerExecutionContent, &str) -> bool + Send + Sync;

/// An immutable target profile for finite preparation. The native compiler
/// qualifies the exact Form and operation for its target configuration. The
/// capability check covers the complete schema, media and security roles of
/// the candidate. It runs on the bounded semantic input and
/// remains stable throughout preparation. It queries no live services,
/// authorization, credentials or execution availability.
pub struct ConsumerPreparationTarget {
    binding: BindingId,
    compiler: HostBindingCompilerRegistration,
    supports: alloc::boxed::Box<CapabilityCheck>,
}
impl ConsumerPreparationTarget {
    pub fn new(
        binding: BindingId,
        compiler: HostBindingCompilerRegistration,
        supports: impl Fn(&ConsumerExecutionContent, &str) -> bool + Send + Sync + 'static,
    ) -> Self {
        Self {
            binding,
            compiler,
            supports: alloc::boxed::Box::new(supports),
        }
    }
    /// Replace the statically supplied data/security support for this target.
    pub fn with_capabilities(
        mut self,
        supports: impl Fn(&ConsumerExecutionContent, &str) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.supports = alloc::boxed::Box::new(supports);
        self
    }
}

/// Caller-owned set of preparation targets. Each preparation or inspection
/// owns its output and temporary native cursors.
pub struct ConsumerRegistry {
    targets: Vec<ConsumerPreparationTarget>,
    max_report_entries: usize,
    max_compiler_calls: usize,
    traversal: FormTraversalProfile,
}
impl ConsumerRegistry {
    pub fn try_new(
        targets: Vec<ConsumerPreparationTarget>,
    ) -> Result<Self, BindingInputRejection<Vec<ConsumerPreparationTarget>>> {
        let mut ids = std::collections::HashSet::new();
        if ids.try_reserve(targets.len()).is_err() {
            return Err(BindingInputRejection::new(
                targets,
                BindingOperationalError::new(busy()),
            ));
        }
        if targets.is_empty()
            || targets.iter().any(|target| {
                target.compiler.consumer_configuration().is_none() || !ids.insert(target.binding)
            })
        {
            return Err(BindingInputRejection::new(
                targets,
                BindingOperationalError::new(invalid()),
            ));
        }
        Ok(Self {
            targets,
            traversal: FormTraversalProfile::default(),
            max_report_entries: 128,
            max_compiler_calls: crate::DEFAULT_COMPILER_CALLS,
        })
    }

    /// Select the TD reader's reusable source policy for this deployment.
    pub fn with_form_traversal(mut self, traversal: FormTraversalProfile) -> Self {
        self.traversal = traversal;
        self
    }

    /// Set this Host registry's report/required-set size and total native starts
    /// and polls per assessment. Defaults are 128 entries and 1,024 calls.
    /// Zero refuses the first requested entry or native call, respectively.
    pub fn with_search_limits(
        mut self,
        max_report_entries: usize,
        max_compiler_calls: usize,
    ) -> Self {
        self.max_report_entries = max_report_entries;
        self.max_compiler_calls = max_compiler_calls;
        self
    }
}

/// Optional pins within the admitted Form and provider search.
#[derive(Clone, Copy, Debug, Default)]
pub struct ConsumerSelector {
    pub binding: Option<BindingId>,
    pub form: Option<u32>,
}

/// Original native cursor and output of a single effect-free lowering.
pub struct ConsumerCompilation<'a> {
    compiler: &'a HostBindingCompilerRegistration,
    input: BindingCompilerInput<'a>,
    cursor: Option<HostBindingCompilerCursor>,
    outcome: Option<CoreResult<BindingArtifact<HostBindingArtifact>>>,
    calls: &'a mut crate::CompilerCalls,
}
impl<'a> ConsumerCompilation<'a> {
    fn new(
        compiler: &'a HostBindingCompilerRegistration,
        input: BindingCompilerInput<'a>,
        calls: &'a mut crate::CompilerCalls,
    ) -> Self {
        Self {
            compiler,
            input,
            cursor: None,
            outcome: None,
            calls,
        }
    }
    pub fn is_finished(&self) -> bool {
        self.outcome.is_some()
    }
    /// Start or poll once. Observing a finished job invokes no native code.
    pub fn step(&mut self) {
        if self.is_finished() {
            return;
        }
        if let Err(error) = self.calls.enter(&self.input) {
            self.outcome = Some(Err(error));
            return;
        }
        let Some(cursor) = self.cursor.take() else {
            match self.compiler.start(&self.input) {
                Ok(cursor) => self.cursor = Some(cursor),
                Err(error) => self.outcome = Some(Err(error)),
            }
            return;
        };
        match self.compiler.step(&self.input, cursor) {
            BindingCompilerStep::Pending(cursor) => self.cursor = Some(cursor),
            BindingCompilerStep::Failed(failure) => {
                let (error, cursor) = failure.into_parts();
                self.cursor = Some(cursor);
                self.outcome = Some(Err(error));
            }
            BindingCompilerStep::Complete(artifact) => {
                self.outcome = Some(
                    if artifact.compatibility() == self.input.candidate().compatibility()
                        && artifact.route_reservation().is_none()
                    {
                        Ok(artifact)
                    } else {
                        Err(invalid())
                    },
                );
            }
        }
    }
    pub fn cancel(&mut self) {
        if !self.is_finished() {
            self.outcome = Some(Err(CoreError::Cancelled(context())));
        }
    }
    fn finish(self) -> CoreResult<BindingArtifact<HostBindingArtifact>> {
        self.outcome.unwrap_or_else(|| Err(busy()))
    }
}
/// Drive one bounded compiler job to its terminal outcome.
pub fn compile_to_completion(job: &mut ConsumerCompilation<'_>) {
    while !job.is_finished() {
        job.step();
    }
}

#[allow(clippy::too_many_arguments)]
fn common_content(
    security: clinkz_wot_core::security::SecurityRequirement,
    doc: &clinkz_wot_td::semantic::ResolvedSemanticDocument<'_>,
    target: &str,
    site: &FormSite,
    index: u32,
    operation: Operation,
    reuse: Option<&Arc<ConsumerExecutionContent>>,
    constructions: &mut usize,
) -> CoreResult<Arc<ConsumerExecutionContent>> {
    qualify_common_form(doc, site, index)?;
    crate::uri_variables::qualify(doc, target)?;
    if !security.is_conjunction() {
        return Err(unsupported());
    }
    if reuse.is_some_and(|c| c.security() != &security) {
        return Err(unsupported());
    }
    crate::responses::qualify(doc, site.owner(), index)?;
    if let Some(content) = reuse {
        if !crate::uri_variables::matches(doc, target, content.uri_variables())? {
            return Err(unsupported());
        }
        let agrees = match content.schemas() {
            ConsumerFiniteSchemas::ReadAllProperties(schema) => {
                crate::type_schema::matches_property_schema(doc, schema, false)?
            }
            ConsumerFiniteSchemas::Value(expected) => match (site, operation) {
                (FormSite::Property(_), Operation::ReadProperty)
                    if !doc.property().schema.facts().write_only && expected.input.is_none() =>
                {
                    expected.output.as_ref().is_some_and(|s| {
                        crate::type_schema::matches_schema(doc.property().schema, s)
                            .unwrap_or(false)
                    })
                }
                (FormSite::Property(_), Operation::WriteProperty)
                    if !doc.property().schema.facts().read_only && expected.output.is_none() =>
                {
                    expected.input.as_ref().is_some_and(|s| {
                        crate::type_schema::matches_schema(doc.property().schema, s)
                            .unwrap_or(false)
                    })
                }
                _ => return Err(unsupported()),
            },
            _ => return Err(unsupported()),
        };
        if !agrees
            || content.responses().is_none_or(|r| {
                !crate::responses::matches(doc, site.owner(), index, r).unwrap_or(false)
            })
        {
            return Err(unsupported());
        }
        return Ok(content.clone());
    }
    let schemas = common_services(doc, site, operation)?;
    let content = ConsumerExecutionContent::try_new_with_security(
        site_target(site).ok_or_else(unsupported)?,
        operation,
        schemas,
        security,
    )?;
    let content = content.with_responses(crate::responses::prepare(doc, site.owner(), index)?);
    let content = content.with_uri_variables(crate::uri_variables::prepare(doc, target)?);
    *constructions += 1;
    Ok(Arc::new(content))
}

fn qualify_common_form(
    doc: &clinkz_wot_td::semantic::ResolvedSemanticDocument<'_>,
    site: &FormSite,
    index: u32,
) -> CoreResult<()> {
    let facts = doc.form(site.owner(), index).ok_or_else(unsupported)?;
    if facts.content_coding.is_some()
        || (!matches!(site, FormSite::Property(_))
            && doc.effective_uri_variables().next().is_some())
    {
        return Err(unsupported());
    }
    Ok(())
}
fn common_services(
    doc: &clinkz_wot_td::semantic::ResolvedSemanticDocument<'_>,
    site: &FormSite,
    operation: Operation,
) -> CoreResult<ConsumerFiniteSchemas> {
    match (site, operation) {
        (FormSite::Property(_), Operation::ReadProperty)
            if !doc.property().schema.facts().write_only =>
        {
            Ok(ConsumerFiniteSchemas::Value(ValueSchemas {
                input: None,
                output: Some(crate::type_schema::prepare_schema(doc.property().schema)?),
            }))
        }
        (FormSite::Property(_), Operation::WriteProperty)
            if !doc.property().schema.facts().read_only =>
        {
            Ok(ConsumerFiniteSchemas::Value(ValueSchemas {
                input: Some(crate::type_schema::prepare_schema(doc.property().schema)?),
                output: None,
            }))
        }
        (FormSite::Action(_), Operation::InvokeAction) => {
            // Absence makes no synchronous claim. Continuing invocations need
            // their own retained association and controls, not a finite facade.
            if doc.action().is_none_or(|a| a.synchronous != Some(true)) {
                return Err(unsupported());
            }
            Ok(ConsumerFiniteSchemas::Value(ValueSchemas {
                input: doc
                    .affordance_schema(site.owner(), "input")
                    .map(crate::type_schema::prepare_schema)
                    .transpose()?,
                output: doc
                    .affordance_schema(site.owner(), "output")
                    .map(crate::type_schema::prepare_schema)
                    .transpose()?,
            }))
        }
        (FormSite::Thing, Operation::QueryAllActions) => {
            Ok(ConsumerFiniteSchemas::QueryAllActions(
                crate::type_schema::prepare_action_collection_schema(doc)?,
            ))
        }
        (
            FormSite::Thing,
            Operation::ReadAllProperties
            | Operation::ReadMultipleProperties
            | Operation::WriteAllProperties
            | Operation::WriteMultipleProperties,
        ) => {
            let writing = matches!(
                operation,
                Operation::WriteAllProperties | Operation::WriteMultipleProperties
            );
            let schema = if writing {
                crate::type_schema::prepare_writable_property_schema(doc)?
            } else {
                crate::type_schema::prepare_readable_property_schema(doc)?
            };
            Ok(if operation == Operation::WriteMultipleProperties {
                ConsumerFiniteSchemas::WriteMultipleProperties(schema)
            } else if writing {
                ConsumerFiniteSchemas::WriteAllProperties(schema)
            } else if operation == Operation::ReadAllProperties {
                ConsumerFiniteSchemas::ReadAllProperties(schema)
            } else {
                ConsumerFiniteSchemas::ReadMultipleProperties(schema)
            })
        }
        _ => Err(unsupported()),
    }
}
fn site_name(site: &FormSite) -> &str {
    match site {
        FormSite::Thing => "",
        FormSite::Property(n) | FormSite::Action(n) | FormSite::Event(n) => n,
    }
}
fn site_target(site: &FormSite) -> Option<AffordanceTarget> {
    match site {
        FormSite::Thing => Some(AffordanceTarget::Thing),
        FormSite::Property(n) => Some(AffordanceTarget::Property(Arc::from(n.as_str()))),
        FormSite::Action(n) => Some(AffordanceTarget::Action(Arc::from(n.as_str()))),
        _ => None,
    }
}
pub(crate) fn unsupported() -> CoreError {
    CoreError::UnsupportedOperation(context())
}
