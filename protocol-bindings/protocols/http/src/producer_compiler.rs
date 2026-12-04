//! Optional pure preparation. HTTP instructions never enter Engine code.
use super::{producer::*, *};
use clinkz_wot_planning::ResolvedProducerInput;
use clinkz_wot_planning::producer_execution::{ProducerBindingPreparation, ProducerCompiler};

impl ProducerCompiler<HttpProducerExecutor> for HttpProducerConfig {
    fn configuration(&self) -> &HttpProducerConfig {
        self
    }
    fn compile(
        &self,
        input: ResolvedProducerInput<'_>,
        budget: &mut WorkBudget,
    ) -> CoreResult<Option<HttpProducerProgram>> {
        self.compile_property_read(input, budget)
    }
}
/// Pure Producer-only registration. All actual inputs survive pairing refusal.
// Keep complete inputs inline: refusal must not require a new allocation.
#[allow(clippy::type_complexity)]
pub fn try_producer_registration(
    config: HttpProducerConfig,
    id: BindingId,
    generation: BindingGeneration,
    ordinal: u32,
) -> Result<
    ProducerBindingPreparation<HttpProducerConfig, HttpProducerExecutor>,
    BindingInputRejection<(HttpProducerConfig, HttpProducerExecutor, HttpProducerConfig)>,
> {
    ProducerBindingPreparation::try_new(
        config,
        producer_execution(config, id, generation, ordinal),
        config,
    )
}
use clinkz_wot_td::semantic::{
    FormOwner, SemanticName, SemanticNode, SemanticScope, SemanticValue, UriVariableScope,
};

impl HttpProducerConfig {
    /// Lowers completely covered resolved input. Refusal never opens a socket.
    /// Native preparation alone supplies no runtime authority.
    pub fn compile_property_read(
        &self,
        input: ResolvedProducerInput<'_>,
        budget: &mut WorkBudget,
    ) -> CoreResult<Option<HttpProducerProgram>> {
        if self.secure
            || input.operation() != Operation::ReadProperty
            || input.document().property().observable
            // This retained output-only adapter cannot execute handler-selected
            // alternatives. Full response support uses ProducerCapability below.
            || input.document().additional_responses(FormOwner::Property(input.property()), input.form_index())
                .is_none_or(|mut responses| responses.next().is_some())
        {
            return Err(producer_unsupported());
        }
        self.compile_property(input, budget)
    }

    /// Compile one effective Read/Write operation. Each operation retains its
    /// own definition even when TD defaults select both on the same Form.
    pub(crate) fn compile_property(
        &self,
        input: ResolvedProducerInput<'_>,
        budget: &mut WorkBudget,
    ) -> CoreResult<Option<HttpProducerProgram>> {
        self.compile_mapping(
            clinkz_wot_planning::ResolvedBindingInput {
                selected_security: None,
                operation: input.operation(),
                owner: FormOwner::Property(input.property()),
                property: input.property(),
                form_index: input.form_index(),
                target: input.target(),
                content_type: None,
                subprotocol: None,
                document: input.document(),
                related_forms: &[],
                effective_roles: clinkz_wot_planning::EffectiveDataRoles::default(),
            },
            budget,
            None,
        )
    }

    pub(crate) fn compile_mapping(
        &self,
        input: clinkz_wot_planning::ResolvedBindingInput<'_>,
        budget: &mut WorkBudget,
        expected: Option<&HttpProducerProgram>,
    ) -> CoreResult<Option<HttpProducerProgram>> {
        self.compile_mapping_shared(input, budget, expected.map(|p| &p.instructions), None, None)
    }

    pub(crate) fn compile_mapping_shared(
        &self,
        input: clinkz_wot_planning::ResolvedBindingInput<'_>,
        budget: &mut WorkBudget,
        expected: Option<&Arc<HttpProducerInstructions>>,
        accounts: Option<&Arc<clinkz_wot_core::host_accounts::HostResourceAccounts>>,
        compilations: Option<&std::cell::Cell<usize>>,
    ) -> CoreResult<Option<HttpProducerProgram>> {
        if budget
            .consume(
                WorkClass::BindingPolls,
                4096 + clinkz_wot_planning::security::PREPARATION_WORK,
            )
            .is_err()
        {
            return Ok(None);
        }
        let document = input.document;
        let facts = document
            .form(input.owner, input.form_index)
            .ok_or_else(producer_unsupported)?;
        let collection = input.owner == FormOwner::Thing
            && matches!(
                input.operation,
                Operation::ReadAllProperties
                    | Operation::ReadMultipleProperties
                    | Operation::WriteAllProperties
                    | Operation::WriteMultipleProperties
            );
        if !(collection
            || matches!(
                (input.owner, input.operation),
                (
                    FormOwner::Property(_),
                    Operation::ReadProperty | Operation::WriteProperty
                )
            ))
            || !facts.effective_operations.contains(&input.operation)
            || (input.operation != Operation::ReadProperty
                && facts.content_type != "application/json")
            || facts.subprotocol.is_some()
            || facts.content_coding.is_some()
            || document.uri_variables(UriVariableScope::Thing).is_some()
            || document.uri_variables(UriVariableScope::Property).is_some()
        {
            return Err(producer_unsupported());
        }
        if !collection && {
            let flags = document.property().schema.facts();
            (input.operation == Operation::ReadProperty && flags.write_only)
                || (input.operation == Operation::WriteProperty && flags.read_only)
        } {
            return Err(producer_unsupported());
        }
        let security = clinkz_wot_planning::security::compilation_security(&input)?;
        let authentication = crate::security::HttpSecurity::from_requirement(&security)
            .map_err(|_| producer_unsupported())?;
        if (self.secure
            && (collection
                || !matches!(
                    input.operation,
                    Operation::ReadProperty | Operation::WriteProperty
                )))
            || (!self.secure && authentication != crate::security::HttpSecurity::default())
            || document
                .scope(SemanticScope::Thing)
                .ok_or_else(producer_unsupported)?
                .children()
                .any(|n| !class_assertion(n))
        {
            return Err(producer_unsupported());
        }
        let response_input = crate::responses::HttpResponses::extract(
            document,
            input.owner,
            input.form_index,
            input.operation,
        )?;
        let (response_work, _) =
            clinkz_wot_planning::responses::preparation(document, input.owner, input.form_index)?;
        if budget
            .consume(WorkClass::BindingPolls, response_work)
            .is_err()
        {
            return Ok(None);
        }
        // Shared DataSchema meaning is prepared once. HTTP supplies JSON
        // decoding; accepting extension-free schemas is not validation support.
        let mut schema_work = 0;
        if collection {
            let writing = matches!(
                input.operation,
                Operation::WriteAllProperties | Operation::WriteMultipleProperties
            );
            for property in document
                .collection_properties()
                .ok_or_else(producer_unsupported)?
            {
                let facts = property.schema.facts();
                if if writing {
                    !facts.read_only
                } else {
                    !facts.write_only
                } {
                    schema_work +=
                        clinkz_wot_planning::type_schema::preparation_work(property.schema)?;
                }
            }
        } else {
            schema_work =
                clinkz_wot_planning::type_schema::preparation_work(document.property().schema)?;
        }
        if budget
            .consume(WorkClass::BindingPolls, schema_work)
            .is_err()
        {
            return Ok(None);
        }
        let form = document
            .scope(if collection {
                SemanticScope::AffordanceForm {
                    owner: FormOwner::Thing,
                    index: input.form_index,
                }
            } else {
                SemanticScope::Form {
                    property: input.property,
                    index: input.form_index,
                }
            })
            .ok_or_else(producer_unsupported)?;
        let multiple = input.operation == Operation::ReadMultipleProperties;
        let mut method = false;
        for node in form.children() {
            if node.name().is("http://www.w3.org/2011/http#methodName") {
                let expected = if multiple {
                    "POST"
                } else if !matches!(
                    input.operation,
                    Operation::WriteProperty
                        | Operation::WriteAllProperties
                        | Operation::WriteMultipleProperties
                ) {
                    "GET"
                } else {
                    "PUT"
                };
                if method
                    || facts.declared_operations.is_some_and(|ops| ops.len() > 1)
                    || node.value() != SemanticValue::Text(expected)
                {
                    return Err(producer_unsupported());
                }
                method = true;
            } else {
                return Err(producer_unsupported());
            }
        }
        if multiple && !method {
            return Err(producer_unsupported());
        }
        if input.target.len() > 64 {
            return Err(producer_unsupported());
        }
        let target = Target::parse_port(input.target, self.secure, self.address.port() == 0)
            .map_err(|_| producer_unsupported())?;
        if target.address != self.address {
            return Err(producer_unsupported());
        }
        let authority_end =
            if self.secure { 8 } else { 7 } + target.uri.authority().unwrap().as_str().len();
        let origin = target.uri.path_and_query().map_or("/", |p| p.as_str());
        if origin.len() > 64 {
            return Err(producer_unsupported());
        }
        let instructions = if let Some(original) = expected {
            if original.operation != input.operation
                || original.secure != self.secure
                || original.authentication != authentication
                || !original.responses.matches_input(&response_input)
            {
                return Err(producer_unsupported());
            }
            if !clinkz_wot_planning::responses::matches(
                document,
                input.owner,
                input.form_index,
                &original.response_contract,
            )? {
                return Err(producer_unsupported());
            }
            if collection {
                let property_map = original
                    .property_map
                    .as_ref()
                    .ok_or_else(producer_unsupported)?;
                if !clinkz_wot_planning::type_schema::matches_property_schema(
                    document,
                    property_map,
                    matches!(
                        input.operation,
                        Operation::WriteAllProperties | Operation::WriteMultipleProperties
                    ),
                )? || original.value_schema.as_ref()
                    != &clinkz_wot_core::data_schema::PreparedSchema::Type(
                        clinkz_wot_core::data_schema::ValueType::Object,
                    )
                {
                    return Err(producer_unsupported());
                }
            } else if original.property_map.is_some()
                || !clinkz_wot_planning::type_schema::matches_schema(
                    document.property().schema,
                    &original.value_schema,
                )?
            {
                return Err(producer_unsupported());
            }
            Arc::clone(original)
        } else {
            // Reserve the bounded provisional owner before lowering schemas or
            // response instructions. Shrink to actual physical backing below.
            let mut funding = accounts
                .map(crate::producer_compiler::definition_funding)
                .transpose()?;
            if let Some(count) = compilations {
                count.set(count.get() + 1);
            }
            let response_contract = Arc::new(clinkz_wot_planning::responses::prepare(
                document,
                input.owner,
                input.form_index,
            )?);
            let value_schema = Arc::new(if collection {
                clinkz_wot_core::data_schema::PreparedSchema::Type(
                    clinkz_wot_core::data_schema::ValueType::Object,
                )
            } else {
                clinkz_wot_planning::type_schema::prepare_schema(document.property().schema)?
            });
            let property_map = if collection {
                Some(Arc::new(
                    if matches!(
                        input.operation,
                        Operation::WriteAllProperties | Operation::WriteMultipleProperties
                    ) {
                        clinkz_wot_planning::type_schema::prepare_writable_property_schema(
                            document,
                        )?
                    } else {
                        clinkz_wot_planning::type_schema::prepare_readable_property_schema(
                            document,
                        )?
                    },
                ))
            } else {
                None
            };
            let mut instructions = HttpProducerInstructions {
                operation: input.operation,
                responses: crate::responses::HttpResponses::lower(&response_input),
                response_contract,
                secure: self.secure,
                authentication,
                value_schema,
                property_map,
                funding: None,
            };
            if let Some(leases) = funding.as_mut() {
                let bytes = instructions.backing_bytes() as u64;
                for i in [0, 2, 3] {
                    let excess = leases[i]
                        .amount()
                        .checked_sub(bytes)
                        .ok_or_else(producer_unsupported)?;
                    leases[i].release_part(excess);
                }
            }
            instructions.funding = funding;
            Arc::new(instructions)
        };
        let mut program = HttpProducerProgram {
            instructions,
            security_registration: None,
            form: input.form_index,
            address: self.address,
            target: [0; 64],
            target_len: input.target.len() as u8,
            authority_end: authority_end as u8,
            origin: [0; 64],
            origin_len: origin.len() as u8,
        };
        program.target[..input.target.len()].copy_from_slice(input.target.as_bytes());
        program.origin[..origin.len()].copy_from_slice(origin.as_bytes());
        Ok(Some(program))
    }
}

pub(crate) fn definition_bound() -> usize {
    core::mem::size_of::<HttpProducerInstructions>()
        + 2 * clinkz_wot_core::data_schema::PreparedSchema::BACKING_BOUND
        + 33 * (256
            + core::mem::size_of::<clinkz_wot_core::execution::responses::ResponseAlternative>())
        + 1024
}

fn definition_funding(
    bank: &Arc<clinkz_wot_core::host_accounts::HostResourceAccounts>,
) -> CoreResult<[clinkz_wot_core::host_accounts::HostCapacityReservation; 5]> {
    // Explicit reuse admits Property Read only: two bounded constraint
    // trees (value and response schemas), 33 response media and vector entries.
    let bytes = definition_bound() as u64;
    for kind in [
        ResourceKind::LargestContiguousAllocationBytesMax,
        ResourceKind::BindingArtifactBytesPerItemMax,
    ] {
        if bytes > bank.account(kind).limit() {
            return Err(producer_busy());
        }
    }
    let reserve = |kind, amount| bank.reserve(kind, amount).ok_or_else(producer_busy);
    Ok([
        reserve(ResourceKind::EngineLiveBytesGlobalMax, bytes)?,
        reserve(ResourceKind::BindingArtifactsGlobalMax, 1)?,
        reserve(ResourceKind::BindingArtifactBytesGlobalMax, bytes)?,
        reserve(ResourceKind::CleanupBytesMax, bytes)?,
        reserve(ResourceKind::CleanupItemsMax, 1)?,
    ])
}
fn producer_busy() -> CoreError {
    CoreError::Backpressure(ErrorContext::new(ErrorPhase::Admission, RetryClass::Never))
}
pub(crate) fn class_assertion(node: SemanticNode<'_>) -> bool {
    node.name() == SemanticName::Keyword("@type")
        && (matches!(node.value(), SemanticValue::Iri(_))
            || node.value() == SemanticValue::Array
                && node
                    .children()
                    .all(|n| matches!(n.value(), SemanticValue::Iri(_))))
}
