//! Bounded, direct validation and effective scopes for an individual TD.
//! Model and partial-description tooling can still use the typed basic reader.
use crate::{
    affordance::PropertyAffordance,
    data_type::{AbsoluteUri, Operation, uri::resolve_for_individual},
    form::Form,
    semantic::{FormOwner, ResolvedFormFacts, ResolvedSemanticDocument, SemanticError},
    td_defaults::FormContext,
    thing::Thing,
    validate::{
        basic_kernel::{self as basic, BasicAccess},
        basic_typed::TypedBasicAccess,
        schema_kernel::{self as schema, SchemaAccess},
    },
};
use alloc::{borrow::Cow, boxed::Box, string::String};
use core::fmt;

/// Direct Host input ceiling, including unused metadata and alternatives.
pub const MAX_INDIVIDUAL_BYTES: usize = 65_536;
pub(crate) const MAX_LOCATION_BYTES: usize = 512;
pub(crate) const LONG_LOCATION_NAME: &str = "<name exceeds location limit>";

/// The document URI is supplied by the caller or a retrieval owner. It only
/// supplies a base where the TD has not declared one.
#[derive(Clone, Copy)]
pub struct IndividualSource<'a> {
    pub json: &'a [u8],
    pub document_uri: Option<&'a AbsoluteUri>,
}

impl<'a> IndividualSource<'a> {
    pub fn json(json: &'a [u8]) -> Self {
        Self {
            json,
            document_uri: None,
        }
    }

    pub fn read(self) -> Result<Individual<'a>, IndividualError> {
        let at_root = |reason| IndividualError {
            location: Location::Thing,
            reason,
        };
        if self.json.len() > MAX_INDIVIDUAL_BYTES {
            return Err(at_root(InvalidIndividual::InputLimit));
        }
        let thing: Thing = serde_json::from_slice(self.json).map_err(|error| {
            match crate::flat::field_path(&error) {
                Some(path) => decode_error(path),
                None => at_root(InvalidIndividual::Json {
                    line: error.line(),
                    column: error.column(),
                }),
            }
        })?;
        let individual = Individual {
            thing,
            document_uri: self.document_uri,
        };
        individual.validate()?;
        Ok(individual)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Location {
    Thing,
    Property(Box<str>),
    Action(Box<str>),
    Event(Box<str>),
    SecurityDefinition(Box<str>),
}

fn bounded_name(name: &str) -> Box<str> {
    if name.len() <= MAX_LOCATION_BYTES {
        name.into()
    } else {
        LONG_LOCATION_NAME.into()
    }
}

impl Location {
    pub fn at(owner: FormOwner<'_>) -> Self {
        match owner {
            FormOwner::Thing => Self::Thing,
            FormOwner::Property(name) => Self::Property(bounded_name(name)),
            FormOwner::Action(name) => Self::Action(bounded_name(name)),
            FormOwner::Event(name) => Self::Event(bounded_name(name)),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidIndividual {
    InputLimit,
    Json {
        line: usize,
        column: usize,
    },
    Decode {
        /// Bounded JSON Pointer to the value or required field.
        path: Box<str>,
        form: Option<usize>,
    },
    MissingForms,
    MissingOperations {
        form: usize,
    },
    InvalidReference {
        form: usize,
    },
    RootContext,
    RootType(SemanticError),
    ThingModel,
    Basic {
        field: &'static str,
        form: Option<usize>,
        rule: BasicViolation,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BasicViolation {
    Missing,
    UnsupportedScheme,
    ComboMissingOperator,
    ComboCardinality,
    ComboEmptyReference,
    UnsupportedFlow,
    UndefinedReference,
    InvalidOperation(Operation),
    Schema {
        node: u64,
        rule: &'static str,
        constraint: Option<&'static str>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndividualError {
    pub location: Location,
    pub reason: InvalidIndividual,
}

impl fmt::Display for IndividualError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} on {:?}", self.reason, self.location)
    }
}

impl std::error::Error for IndividualError {}

fn decode_error(path: String) -> IndividualError {
    let mut segments = path.split('/').skip(1);
    let field = segments.next();
    let named_owner = match field {
        Some("properties") => Some(Location::Property as fn(Box<str>) -> Location),
        Some("actions") => Some(Location::Action as fn(Box<str>) -> Location),
        Some("events") => Some(Location::Event as fn(Box<str>) -> Location),
        Some("securityDefinitions") => {
            Some(Location::SecurityDefinition as fn(Box<str>) -> Location)
        }
        _ => None,
    };
    let location = named_owner
        .and_then(|location| {
            let name = segments.next()?.replace("~1", "/").replace("~0", "~");
            Some(location(bounded_name(&name)))
        })
        .unwrap_or(Location::Thing);
    let field = if matches!(
        location,
        Location::Property(_) | Location::Action(_) | Location::Event(_)
    ) {
        segments.next()
    } else {
        field
    };
    let form = if field == Some("forms") {
        segments.next().and_then(|index| index.parse().ok())
    } else {
        None
    };
    IndividualError {
        location,
        reason: InvalidIndividual::Decode {
            path: path.into_boxed_str(),
            form,
        },
    }
}

pub struct Individual<'a> {
    thing: Thing,
    document_uri: Option<&'a AbsoluteUri>,
}

impl Individual<'_> {
    pub fn thing(&self) -> &Thing {
        &self.thing
    }

    pub fn property<'a>(&'a self, name: &'a str) -> Option<PropertyForms<'a>> {
        Some(PropertyForms {
            thing: &self.thing,
            document_uri: self.document_uri,
            name,
            property: self.thing.properties.as_ref()?.get(name)?,
        })
    }

    /// Resolve one selected Action Form on this very individual, with
    /// the applicable document URI, scoped schemas and security facts.
    pub fn action_form(
        &self,
        name: &str,
        index: u32,
    ) -> Result<(Cow<'_, str>, ResolvedSemanticDocument<'_>), SemanticError> {
        let form = self
            .thing
            .actions
            .as_ref()
            .and_then(|actions| actions.get(name))
            .and_then(|a| a._interaction.forms.get(index as usize))
            .ok_or(SemanticError::UnsupportedDependency)?;
        let target =
            resolve_for_individual(self.thing.base.as_ref(), self.document_uri, &form.href)?;
        let document = ResolvedSemanticDocument::resolve_form_metered(
            &self.thing,
            FormOwner::Action(name),
            index,
        )
        .0?;
        Ok((target, document))
    }

    fn validate(&self) -> Result<(), IndividualError> {
        let thing = &self.thing;
        if !thing.context.is_wot_context_first() {
            return Err(IndividualError {
                location: Location::Thing,
                reason: InvalidIndividual::RootContext,
            });
        }
        let is_model = crate::semantic::is_thing_model(thing).map_err(|error| IndividualError {
            location: Location::Thing,
            reason: InvalidIndividual::RootType(error),
        })?;
        if is_model {
            return Err(IndividualError {
                location: Location::Thing,
                reason: InvalidIndividual::ThingModel,
            });
        }
        let forms = |owner, forms: &[Form]| {
            let error = |reason| IndividualError {
                location: Location::at(owner),
                reason,
            };
            if owner != FormOwner::Thing && forms.is_empty() {
                return Err(error(InvalidIndividual::MissingForms));
            }
            for (index, form) in forms.iter().enumerate() {
                if match &form.op {
                    Some(ops) => ops.is_empty(),
                    None => owner == FormOwner::Thing,
                } {
                    return Err(error(InvalidIndividual::MissingOperations { form: index }));
                }
                if form.additional_responses.iter().flatten().any(|response| {
                    response.schema.as_ref().is_some_and(|name| {
                        thing
                            .schema_definitions
                            .as_ref()
                            .is_none_or(|defs| !defs.contains_key(name))
                    })
                }) {
                    return Err(error(InvalidIndividual::InvalidReference { form: index }));
                }
            }
            Ok(())
        };
        for (name, p) in thing.properties.iter().flatten() {
            forms(FormOwner::Property(name), &p._interaction.forms)?;
        }
        for (name, a) in thing.actions.iter().flatten() {
            forms(FormOwner::Action(name), &a._interaction.forms)?;
        }
        for (name, e) in thing.events.iter().flatten() {
            forms(FormOwner::Event(name), &e._interaction.forms)?;
        }
        forms(FormOwner::Thing, thing.forms.as_deref().unwrap_or_default())?;
        basic::validate(&TypedBasicAccess(Some(thing)), &IndividualDiagnostics)
    }
}

/// Render the same Basic predicates as the typed validator without losing
/// their coordinates or retaining arbitrary field contents.
struct IndividualDiagnostics;

impl IndividualDiagnostics {
    fn error<'a, A: BasicAccess<'a>>(
        &self,
        access: &A,
        site: basic::Site,
        rule: BasicViolation,
    ) -> IndividualError {
        use basic::OwnerKind::*;
        let location = match site.owner.kind {
            Thing => Location::Thing,
            SecurityDefinition => Location::SecurityDefinition(bounded_name(
                access.definition_name(site.owner.ordinal),
            )),
            Property => Location::Property(bounded_name(access.affordance_name(site.owner))),
            Action => Location::Action(bounded_name(access.affordance_name(site.owner))),
            Event => Location::Event(bounded_name(access.affordance_name(site.owner))),
        };
        let form = matches!(
            site.field,
            basic::Field::FormSecurity | basic::Field::FormOperation
        )
        .then_some(site.index);
        IndividualError {
            location,
            reason: InvalidIndividual::Basic {
                field: site.field.name(),
                form,
                rule,
            },
        }
    }
}

impl<'a, A: SchemaAccess<'a>> schema::DiagnosticSink<'a, A> for IndividualDiagnostics {
    type Error = IndividualError;

    fn reject(&self, _: &A, _: A::Node, node: u64, rule: schema::Rule) -> Self::Error {
        let (rule, constraint) = match rule {
            schema::Rule::TypeMismatch => ("schema type mismatch", None),
            schema::Rule::ReadWrite => ("conflicting access flags", None),
            schema::Rule::Ordered(min, _) => ("reversed schema bounds", Some(min.name())),
            schema::Rule::Positive(field) => ("nonpositive schema constraint", Some(field.name())),
            schema::Rule::FailedProjection(field) => {
                ("unrepresentable schema number", Some(field.name()))
            }
        };
        IndividualError {
            location: Location::Thing,
            reason: InvalidIndividual::Basic {
                field: "",
                form: None,
                rule: BasicViolation::Schema {
                    node,
                    rule,
                    constraint,
                },
            },
        }
    }

    fn child(&self, _: schema::ChildSite<'a>, error: Self::Error) -> Self::Error {
        error
    }
}
impl<'a, A: BasicAccess<'a>> basic::DiagnosticSink<'a, A> for IndividualDiagnostics {
    fn reject_basic(&self, access: &A, site: basic::Site, rule: basic::Rule<'a>) -> Self::Error {
        let rule = match rule {
            basic::Rule::Missing => BasicViolation::Missing,
            basic::Rule::UnsupportedScheme(_) => BasicViolation::UnsupportedScheme,
            basic::Rule::ComboMissing => BasicViolation::ComboMissingOperator,
            basic::Rule::ComboCardinality => BasicViolation::ComboCardinality,
            basic::Rule::ComboEmpty => BasicViolation::ComboEmptyReference,
            basic::Rule::UnsupportedFlow(_) => BasicViolation::UnsupportedFlow,
            basic::Rule::Undefined(_) => BasicViolation::UndefinedReference,
            basic::Rule::Operation(op) => BasicViolation::InvalidOperation(op),
        };
        self.error(access, site, rule)
    }

    fn schema_site(
        &self,
        access: &A,
        site: basic::Site,
        _: Option<&'a str>,
        error: Self::Error,
    ) -> Self::Error {
        let InvalidIndividual::Basic { rule, .. } = error.reason else {
            unreachable!()
        };
        self.error(access, site, rule)
    }
}

#[derive(Clone, Copy)]
pub struct PropertyForms<'a> {
    thing: &'a Thing,
    document_uri: Option<&'a AbsoluteUri>,
    name: &'a str,
    property: &'a PropertyAffordance,
}

impl<'a> PropertyForms<'a> {
    pub fn name(self) -> &'a str {
        self.name
    }

    pub fn document_uri(self) -> Option<&'a AbsoluteUri> {
        self.document_uri
    }

    pub fn forms(self) -> impl ExactSizeIterator<Item = ResolvedFormFacts<'a>> {
        self.property._interaction.forms.iter().map(move |form| {
            ResolvedFormFacts::new(self.thing, FormContext::Property(self.property), form)
        })
    }

    pub fn operations(self) -> impl Iterator<Item = (usize, Operation)> + 'a {
        self.forms().enumerate().flat_map(|(i, form)| {
            form.effective_operations
                .iter()
                .copied()
                .map(move |op| (i, op))
        })
    }

    /// Determine an already fixed scheme before allocating a resolved target.
    pub fn target_scheme(self, index: usize) -> Option<&'a str> {
        self.property
            ._interaction
            .forms
            .get(index)?
            .href
            .target_scheme(self.thing.base.as_ref(), self.document_uri)
    }

    pub fn resolve_target(self, index: usize) -> Result<Cow<'a, str>, SemanticError> {
        let form = self
            .property
            ._interaction
            .forms
            .get(index)
            .ok_or(SemanticError::UnsupportedDependency)?;
        resolve_for_individual(self.thing.base.as_ref(), self.document_uri, &form.href)
    }

    pub fn resolve(self, index: u32) -> Result<ResolvedSemanticDocument<'a>, SemanticError> {
        ResolvedSemanticDocument::for_property_form(self.thing, self.name, index)
    }
}
