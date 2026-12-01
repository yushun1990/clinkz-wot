//! Pure HTTP Action lowering. No socket, behavior or logical permission is
//! obtained here; every described operation has its own selected definition.
use crate::{
    HttpActionDefinition, HttpActionProgram, HttpConsumerConfig, HttpProducerConfig, Target,
    producer::producer_unsupported,
};
use clinkz_wot_core::{
    BindingGeneration, BindingId, CoreResult, Operation,
    consumer_action::{ConsumerActionProgram, ConsumerActionRequirements},
    data_schema::ValueSchemas,
    security::SecurityRequirement,
};
use clinkz_wot_foundation::{WorkBudget, WorkClass};
use clinkz_wot_planning::{
    open_consumer::{
        ConsumerActionPreparation, ConsumerActionPreparationInput, ConsumerActionRegistration,
        ConsumerPreparationBounds,
    },
    producer_composition::{
        FormSite, ProducerCapability, ProducerOperationInput, PublicationObserver,
    },
    type_schema::{matches_schema, preparation_work, prepare_schema, prepare_type_schema},
};
use clinkz_wot_td::semantic::{FormOwner, SemanticScope, SemanticValue, UriVariableScope};
use std::{any::Any, sync::Arc};

/// Pure target for the existing cleartext IP-literal HTTP Action mapping.
pub struct HttpActionPreparation {
    config: HttpConsumerConfig,
    binding: BindingId,
}
impl HttpActionPreparation {
    pub fn new(config: HttpConsumerConfig, binding: BindingId) -> Self {
        Self { config, binding }
    }

    pub fn supports(requirements: ConsumerActionRequirements<'_>) -> bool {
        *requirements.security == SecurityRequirement::NOSEC
            && requirements
                .input
                .is_none_or(|(_, media)| media == "application/json")
            && requirements
                .output
                .is_none_or(|(_, media)| media == "application/json")
    }

    pub fn target(config: HttpConsumerConfig, binding: BindingId) -> ConsumerActionRegistration {
        ConsumerActionRegistration::new(Self::new(config, binding), Self::supports)
    }
}
impl ConsumerActionPreparation for HttpActionPreparation {
    fn binding(&self) -> BindingId {
        self.binding
    }

    fn bounds(&self) -> ConsumerPreparationBounds {
        ConsumerPreparationBounds {
            work: 4096,
            temporary_bytes: 8192,
            retained_bytes: 1024,
        }
    }

    fn compile_action(
        &self,
        input: ConsumerActionPreparationInput<'_>,
    ) -> CoreResult<Option<Box<dyn ConsumerActionProgram>>> {
        if self.config.secure || !Self::supports(input.requirements) {
            return Ok(None);
        }
        let base = match input.operation {
            Operation::InvokeAction => input.endpoint,
            Operation::QueryAction | Operation::CancelAction => {
                let Some(base) = input.endpoint.strip_suffix("{?id}") else {
                    return Ok(None);
                };
                base
            }
            _ => return Ok(None),
        };
        if Target::parse(base).is_err() {
            return Ok(None);
        }
        let (address, path, _) = qualify_action(
            input.document,
            input.name,
            input.form,
            input.operation,
            input.endpoint,
        )?;
        let program = HttpActionProgram::from_target(
            self.config,
            input.endpoint,
            input.operation,
            address,
            path,
        )?;
        Ok(Some(Box::new(program)))
    }
}

/// Actual HTTP registration, independent of any particular logical Thing.
pub struct HttpActionProducer {
    listen: HttpProducerConfig,
    identity: (BindingId, BindingGeneration),
}
impl HttpActionProducer {
    pub fn new(listen: HttpProducerConfig, id: BindingId, generation: BindingGeneration) -> Self {
        Self {
            listen,
            identity: (id, generation),
        }
    }

    fn lower(
        &self,
        input: ProducerOperationInput<'_>,
        budget: &mut WorkBudget,
    ) -> CoreResult<Option<HttpActionDefinition>> {
        if self.listen.secure {
            return Err(producer_unsupported());
        }
        let name = match input.site {
            FormSite::Action(name) => name.as_str(),
            FormSite::Thing if input.operation == Operation::QueryAllActions => "",
            _ => return Ok(None),
        };
        let control = match input.operation {
            Operation::InvokeAction => false,
            Operation::QueryAction => true,
            Operation::CancelAction => true,
            Operation::QueryAllActions => false,
            _ => return Ok(None),
        };
        // Eligibility is native and must precede HTTP-specific schema/security
        // refusals. Another registered Binding may legitimately own a different
        // Action Form (or a different control mapping of this same Action).
        let base = if control {
            input.target.strip_suffix("{?id}").unwrap_or(input.target)
        } else {
            input.target
        };
        let Ok(target) = Target::parse(base) else {
            return Ok(None);
        };
        if target.address != self.listen.listen_address() {
            return Ok(None);
        }
        if control && !input.target.ends_with("{?id}") {
            return Err(producer_unsupported());
        }
        budget
            .consume(WorkClass::BindingPolls, 4096)
            .map_err(|_| producer_unsupported())?;
        if input.operation == Operation::QueryAllActions {
            return lower_action_collection(
                input.document,
                input.form,
                input.target,
                self.identity,
            )
            .map(Some);
        }
        lower_action(
            input.document,
            name,
            input.form,
            input.operation,
            input.target,
            self.identity,
            budget,
            None,
        )
        .map(Some)
    }
}
impl ProducerCapability for HttpActionProducer {
    fn observe_configuration(&self, _: &mut PublicationObserver<'_>) -> CoreResult<()> {
        Ok(())
    }

    fn identity(&self) -> (BindingId, BindingGeneration) {
        self.identity
    }
    fn definition_bytes(&self, definition: &dyn Any) -> Option<usize> {
        definition.downcast_ref::<HttpActionDefinition>().map(|d| {
            std::mem::size_of::<HttpActionDefinition>()
                + d.action.len()
                + d.path.len()
                + d.schemas.retained_bytes()
                + std::mem::size_of::<ValueSchemas>()
                + 2 * std::mem::size_of::<usize>()
                + d.collection.as_ref().map_or(0, |s| s.retained_bytes())
                + 4 * std::mem::size_of::<usize>()
        })
    }
    fn prepare(
        &self,
        input: ProducerOperationInput<'_>,
        budget: &mut WorkBudget,
    ) -> CoreResult<Option<Box<dyn Any>>> {
        Ok(self
            .lower(input, budget)?
            .map(|d| Box::new(d) as Box<dyn Any>))
    }
    fn supports(
        &self,
        input: ProducerOperationInput<'_>,
        budget: &mut WorkBudget,
    ) -> CoreResult<bool> {
        Ok(self.lower(input, budget)?.is_some())
    }
    fn final_check_temporary_bytes(&self) -> Option<usize> {
        // Unselected support probes may construct both supported data roles.
        // Selected final checking only compares borrowed facts in place.
        Some(8192 + 2 * clinkz_wot_core::data_schema::PreparedSchema::BACKING_BOUND)
    }
    fn check_final(
        &self,
        input: ProducerOperationInput<'_>,
        definition: &dyn Any,
        budget: &mut WorkBudget,
    ) -> CoreResult<bool> {
        let Some(expected) = definition.downcast_ref::<HttpActionDefinition>() else {
            return Ok(false);
        };
        if let FormSite::Action(name) = input.site {
            if self.listen.secure
                || expected.instance_binding != self.identity
                || expected.address != self.listen.listen_address()
            {
                return Ok(false);
            }
            budget
                .consume(WorkClass::BindingPolls, 4096)
                .map_err(|_| producer_unsupported())?;
            return Ok(&lower_action(
                input.document,
                name,
                input.form,
                input.operation,
                input.target,
                self.identity,
                budget,
                Some(expected),
            )? == expected);
        }
        Ok(self.lower(input, budget)?.as_ref() == Some(expected))
    }
}

// Construct semantic backing only for Producer definitions. The Consumer uses
// Planning's original schemas and this same native qualification without a
// second schema compilation hidden inside the Binding callback.
#[allow(clippy::too_many_arguments)]
fn lower_action(
    doc: &clinkz_wot_td::semantic::ResolvedSemanticDocument<'_>,
    name: &str,
    form_index: u32,
    operation: Operation,
    endpoint: &str,
    identity: (BindingId, BindingGeneration),
    budget: &mut WorkBudget,
    expected: Option<&HttpActionDefinition>,
) -> CoreResult<HttpActionDefinition> {
    let (address, path, control) = qualify_action(doc, name, form_index, operation, endpoint)?;
    let role = |role| doc.affordance_schema(FormOwner::Action(name), role);
    let input = role("input");
    let output = role("output");
    for schema in input.into_iter().chain(output) {
        budget
            .consume(WorkClass::BindingPolls, preparation_work(schema)?)
            .map_err(|_| producer_unsupported())?;
    }
    let schemas = if let Some(original) = expected {
        let agrees = |actual, expected: &Option<_>| match (actual, expected) {
            (None, None) => Ok(true),
            (Some(a), Some(e)) => matches_schema(a, e),
            _ => Ok(false),
        };
        if !agrees(input, &original.schemas.input)? || !agrees(output, &original.schemas.output)? {
            return Err(producer_unsupported());
        }
        Arc::clone(&original.schemas)
    } else {
        Arc::new(ValueSchemas {
            input: input.map(prepare_schema).transpose()?,
            output: output.map(prepare_schema).transpose()?,
        })
    };
    Ok(HttpActionDefinition {
        instance_binding: identity,
        action: Arc::from(name),
        operation,
        form: form_index,
        address,
        path,
        schemas,
        control,
        collection: None,
    })
}

/// Shared native contract for the existing POST/GET/DELETE Action mapping.
/// Schema interpretation is Planning-owned; native URI variables, methods,
/// response conventions and this participant's NoSec profile are checked here.
pub(crate) fn qualify_action(
    doc: &clinkz_wot_td::semantic::ResolvedSemanticDocument<'_>,
    name: &str,
    form_index: u32,
    operation: Operation,
    endpoint: &str,
) -> CoreResult<(std::net::SocketAddr, Arc<str>, bool)> {
    let (method, control) = match operation {
        Operation::InvokeAction => ("POST", false),
        Operation::QueryAction => ("GET", true),
        Operation::CancelAction => ("DELETE", true),
        _ => return Err(producer_unsupported()),
    };
    let base = if control {
        endpoint
            .strip_suffix("{?id}")
            .ok_or_else(producer_unsupported)?
    } else {
        endpoint
    };
    let target = Target::parse(base)?;
    let form = doc
        .form(FormOwner::Action(name), form_index)
        .ok_or_else(producer_unsupported)?;
    if form.effective_operations != [operation]
        || form.content_type != "application/json"
        || form.subprotocol.is_some()
        || form.content_coding.is_some()
        || form.scopes.is_some()
        || form.additional_responses
        || form
            .response_content_type
            .is_some_and(|m| m != "application/json")
        || doc.action_synchronous(name) == Some(Some(true))
        || doc.uri_variables(UriVariableScope::Thing).is_some()
        || doc.scope(SemanticScope::Thing).is_none_or(|n| {
            n.children()
                .any(|n| !crate::producer_compiler::class_assertion(n))
        })
    {
        return Err(producer_unsupported());
    }
    let action_scope = doc
        .scope(SemanticScope::Action(name))
        .ok_or_else(producer_unsupported)?;
    for role in ["input", "output"] {
        let iri = if role == "input" {
            "https://www.w3.org/2019/wot/td#input"
        } else {
            "https://www.w3.org/2019/wot/td#output"
        };
        if action_scope.children().filter(|n| n.name().is(iri)).count()
            != usize::from(
                doc.affordance_schema(FormOwner::Action(name), role)
                    .is_some(),
            )
        {
            return Err(producer_unsupported());
        }
    }
    if action_scope.children().any(|n| {
        !crate::producer_compiler::class_assertion(n)
            && !n.name().is("https://www.w3.org/2019/wot/td#input")
            && !n.name().is("https://www.w3.org/2019/wot/td#output")
    }) {
        return Err(producer_unsupported());
    }
    match doc.uri_variables(UriVariableScope::Action) {
        None if !control => {}
        Some(vars) => {
            let mut vars = vars;
            let Some(("id", schema)) = vars.next() else {
                return Err(producer_unsupported());
            };
            if vars.next().is_some()
                || prepare_type_schema(schema)?
                    != clinkz_wot_core::data_schema::PreparedSchema::Type(
                        clinkz_wot_core::data_schema::ValueType::String,
                    )
            {
                return Err(producer_unsupported());
            }
        }
        _ => return Err(producer_unsupported()),
    }
    let [security_name] = form.effective_security else {
        return Err(producer_unsupported());
    };
    let security = doc
        .security(security_name)
        .map_err(|_| producer_unsupported())?;
    if security.scheme != "nosec"
        || security.proxy.is_some()
        || security
            .semantics
            .children()
            .any(|n| !crate::producer_compiler::class_assertion(n))
    {
        return Err(producer_unsupported());
    }
    let form_scope = doc
        .scope(SemanticScope::AffordanceForm {
            owner: FormOwner::Action(name),
            index: form_index,
        })
        .ok_or_else(producer_unsupported)?;
    let mut seen_method = false;
    for node in form_scope.children() {
        if seen_method
            || !node.name().is("http://www.w3.org/2011/http#methodName")
            || node.value() != SemanticValue::Text(method)
        {
            return Err(producer_unsupported());
        }
        seen_method = true;
    }
    if let Some(response) = doc.scope(SemanticScope::AffordanceResponse {
        owner: FormOwner::Action(name),
        index: form_index,
    }) {
        let mut seen = false;
        for node in response.children() {
            if seen
                || !node
                    .name()
                    .is("http://www.w3.org/2011/http#statusCodeValue")
                || !matches!(node.value(), SemanticValue::Number(n) if n.as_u64() == Some(if control {200} else {202}))
            {
                return Err(producer_unsupported());
            }
            seen = true;
        }
    }
    let path = target.uri.path_and_query().map_or("/", |p| p.as_str());
    if path.len() > 64 || (control && path.contains('?')) {
        return Err(producer_unsupported());
    }
    Ok((target.address, Arc::from(path), control))
}

fn lower_action_collection(
    doc: &clinkz_wot_td::semantic::ResolvedSemanticDocument<'_>,
    form_index: u32,
    endpoint: &str,
    identity: (BindingId, BindingGeneration),
) -> CoreResult<HttpActionDefinition> {
    let target = Target::parse(endpoint)?;
    let form = doc
        .form(FormOwner::Thing, form_index)
        .ok_or_else(producer_unsupported)?;
    if form.effective_operations != [Operation::QueryAllActions]
        || form.content_type != "application/json"
        || form.subprotocol.is_some()
        || form.content_coding.is_some()
        || form.scopes.is_some()
        || form.additional_responses
        || form
            .response_content_type
            .is_some_and(|m| m != "application/json")
        || doc.uri_variables(UriVariableScope::Thing).is_some()
        || doc.scope(SemanticScope::Thing).is_none_or(|n| {
            n.children()
                .any(|n| !crate::producer_compiler::class_assertion(n))
        })
    {
        return Err(producer_unsupported());
    }
    let [name] = form.effective_security else {
        return Err(producer_unsupported());
    };
    let security = doc.security(name).map_err(|_| producer_unsupported())?;
    if security.scheme != "nosec"
        || security.proxy.is_some()
        || security
            .semantics
            .children()
            .any(|n| !crate::producer_compiler::class_assertion(n))
    {
        return Err(producer_unsupported());
    }
    let scope = doc
        .scope(SemanticScope::AffordanceForm {
            owner: FormOwner::Thing,
            index: form_index,
        })
        .ok_or_else(producer_unsupported)?;
    let mut nodes = scope.children();
    let method = nodes.next().ok_or_else(producer_unsupported)?;
    if !method.name().is("http://www.w3.org/2011/http#methodName")
        || method.value() != SemanticValue::Text("GET")
        || nodes.next().is_some()
    {
        return Err(producer_unsupported());
    }
    if let Some(response) = doc.scope(SemanticScope::AffordanceResponse {
        owner: FormOwner::Thing,
        index: form_index,
    }) {
        let mut seen = false;
        for node in response.children() {
            if seen
                || !node
                    .name()
                    .is("http://www.w3.org/2011/http#statusCodeValue")
                || !matches!(node.value(), SemanticValue::Number(n) if n.as_u64() == Some(200))
            {
                return Err(producer_unsupported());
            }
            seen = true;
        }
    }
    let path = target.uri.path_and_query().map_or("/", |p| p.as_str());
    if path.len() > 64 || path.contains('?') {
        return Err(producer_unsupported());
    }
    Ok(HttpActionDefinition {
        instance_binding: identity,
        action: Arc::from(""),
        operation: Operation::QueryAllActions,
        form: form_index,
        address: target.address,
        path: Arc::from(path),
        schemas: Arc::new(ValueSchemas {
            input: None,
            output: None,
        }),
        control: false,
        collection: Some(clinkz_wot_planning::type_schema::prepare_action_collection_schema(doc)?),
    })
}
