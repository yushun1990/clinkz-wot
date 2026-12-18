//! Direct lowering for a determined continuing convention. The three effects
//! may share a Form. Multiple competing Forms for one effect, split providers
//! and reply-selected targets are outside this assignment.
use super::*;
use alloc::borrow::Cow;
use clinkz_wot_core::{
    ErrorPhase,
    host_consumer::action::{ActionData, PreparedAction},
};
use clinkz_wot_td::{
    affordance::ActionAffordance,
    td_defaults::{FormContext, effective_form_operations},
};

pub struct ActionForm<'a> {
    pub index: u32,
    pub target: Cow<'a, str>,
    pub document: ResolvedSemanticDocument<'a>,
    pub security: Vec<SecurityRequirement>,
}

pub struct ActionForms<'a> {
    pub name: &'a str,
    pub invoke: ActionForm<'a>,
    pub query: ActionForm<'a>,
    pub cancel: ActionForm<'a>,
    pub data: ActionData,
}

/// The compiler locates a failed role. Planning owns its actual Form index.
#[derive(Debug)]
pub enum ActionCompileError {
    Invoke(CoreError),
    Query(CoreError),
    Cancel(CoreError),
    Tuple(CoreError),
}

type Compile = dyn Fn(&ActionForms<'_>) -> Result<PreparedAction, ActionCompileError> + Send + Sync;

pub struct ActionProvider {
    pub(super) id: ProviderId,
    compile: Box<Compile>,
}

impl ActionProvider {
    /// Successful lowering covers the entire tuple, including both data
    /// directions, all response branches and the common continuation.
    pub fn new<P: NativeAction>(
        id: ProviderId,
        compile: impl Fn(&ActionForms<'_>) -> Result<ExplicitControls<P>, ActionCompileError>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self {
            id,
            compile: Box::new(move |forms| {
                Ok(PreparedAction::new(id, compile(forms)?, forms.data.clone()))
            }),
        }
    }
}

impl ConsumerTarget {
    pub fn with_action_provider(mut self, provider: ActionProvider) -> CoreResult<Self> {
        self.check_action_provider(&provider)?;
        self.action = Some(provider);
        Ok(self)
    }

    pub(super) fn check_action_provider(&self, provider: &ActionProvider) -> CoreResult<()> {
        if self.action.is_some()
            || self.providers.len() >= MAX_PROVIDERS
            || provider.id.is_empty()
            || provider.id.len() > MAX_NAME_BYTES
            || self.providers.iter().any(|p| p.id == provider.id)
        {
            return Err(CoreError::Validation(context(
                ErrorPhase::Prepare,
                "Invalid or competing Host Action provider",
            )));
        }
        Ok(())
    }

    pub(super) fn lower_action(
        &self,
        individual: &Individual<'_>,
        name: &str,
        action: &ActionAffordance,
        allowance: &mut usize,
    ) -> Result<PreparedAction, PrepareError> {
        use Operation::{CancelAction, InvokeAction, QueryAction};
        let owner = FormOwner::Action(name);
        let forms = &action._interaction.forms;
        let location = |reason| uncovered(owner, None, None, reason);
        if name.len() > MAX_NAME_BYTES {
            return Err(location(Refusal::DecisionLimit));
        }
        let provider = self
            .action
            .as_ref()
            .ok_or_else(|| location(Refusal::Unsupported))?;
        if action.synchronous == Some(true) {
            return Err(location(Refusal::Unsupported));
        }
        // Derive the obligations from effective operations, including
        // default Invoke. Never infer a missing control from another Form.
        let mut indices = [None; 3];
        for (index, form) in forms.iter().enumerate() {
            for &op in effective_form_operations(FormContext::Action(action), form).iter() {
                let slot = match op {
                    InvokeAction => &mut indices[0],
                    QueryAction => &mut indices[1],
                    CancelAction => &mut indices[2],
                    _ => {
                        return Err(uncovered(
                            owner,
                            Some(op),
                            Some(index),
                            Refusal::Unsupported,
                        ));
                    }
                };
                if slot.replace(index).is_some() {
                    return Err(uncovered(
                        owner,
                        Some(op),
                        Some(index),
                        Refusal::Unsupported,
                    ));
                }
            }
        }
        let resolve = |op, index: Option<usize>| {
            let at = |reason| uncovered(owner, Some(op), index, reason);
            let index = index.ok_or_else(|| at(Refusal::Unsupported))? as u32;
            let (target, document) = individual
                .action_form(name, index)
                .map_err(|e| at(semantic_error(e)))?;
            let security = crate::security::prepare_security(&document, owner, index)
                .and_then(|r| r.alternatives())
                .map_err(|e| at(compile_error(e)))?;
            if security.is_empty() {
                return Err(at(Refusal::Unsupported));
            }
            Ok(ActionForm {
                index,
                target,
                document,
                security,
            })
        };
        let invoke = resolve(InvokeAction, indices[0])?;
        let query = resolve(QueryAction, indices[1])?;
        let cancel = resolve(CancelAction, indices[2])?;
        let range = |form: &ActionForm<'_>, op, role| {
            let at = |reason| uncovered(owner, Some(op), Some(form.index as usize), reason);
            let schema = form
                .document
                .affordance_schema(owner, role)
                .ok_or_else(|| at(Refusal::Unsupported))?;
            if (role == "input" && schema.facts().read_only)
                || (role == "output" && schema.facts().write_only)
            {
                return Err(at(Refusal::Unsupported));
            }
            let schema =
                crate::type_schema::prepare_schema(schema).map_err(|e| at(compile_error(e)))?;
            let Some((Some(min), Some(max))) = schema.integer_bounds() else {
                return Err(at(Refusal::Unsupported));
            };
            let endpoint = |n| i64::try_from(n).map_err(|_| at(Refusal::Unsupported));
            Ok(endpoint(min)?..=endpoint(max)?)
        };
        let data = ActionData {
            input: range(&invoke, InvokeAction, "input")?,
            output: range(&query, QueryAction, "output")?,
        };
        *allowance = allowance
            .checked_sub(1)
            .ok_or_else(|| location(Refusal::DecisionLimit))?;
        (provider.compile)(&ActionForms {
            name,
            invoke,
            query,
            cancel,
            data,
        })
        .map_err(|failure| {
            use ActionCompileError::*;
            let (op, index, error) = match failure {
                Invoke(e) => (InvokeAction, indices[0], e),
                Query(e) => (QueryAction, indices[1], e),
                Cancel(e) => (CancelAction, indices[2], e),
                Tuple(e) => return location(compile_error(e)),
            };
            uncovered(owner, Some(op), index, compile_error(error))
        })
    }
}
