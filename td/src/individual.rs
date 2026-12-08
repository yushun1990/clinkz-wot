//! Bounded, direct validation and effective scopes for an individual TD.
//! Model and partial-description tooling can still use the typed basic reader.
use crate::{
    affordance::PropertyAffordance,
    data_type::{AbsoluteUri, Operation, uri::resolve_for_individual},
    form::Form,
    semantic::{FormOwner, ResolvedFormFacts, ResolvedSemanticDocument, SemanticError},
    td_defaults::FormContext,
    thing::Thing,
    validate::Validate,
};
use alloc::{borrow::Cow, boxed::Box};
use core::fmt;

/// Direct Host input ceiling, including unused metadata and alternatives.
pub const MAX_INDIVIDUAL_BYTES: usize = 65_536;
const MAX_LOCATION_BYTES: usize = 512;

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
            at_root(InvalidIndividual::Json {
                line: error.line(),
                column: error.column(),
            })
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
}

impl Location {
    pub fn at(owner: FormOwner<'_>) -> Self {
        let bounded = |name: &str| -> Box<str> {
            if name.len() <= MAX_LOCATION_BYTES {
                name.into()
            } else {
                "<name exceeds location limit>".into()
            }
        };
        match owner {
            FormOwner::Thing => Self::Thing,
            FormOwner::Property(name) => Self::Property(bounded(name)),
            FormOwner::Action(name) => Self::Action(bounded(name)),
            FormOwner::Event(name) => Self::Event(bounded(name)),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidIndividual {
    InputLimit,
    Json { line: usize, column: usize },
    MissingForms,
    MissingOperations { form: usize },
    InvalidReference { form: usize },
    Basic,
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

    fn validate(&self) -> Result<(), IndividualError> {
        let thing = &self.thing;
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
        thing.validate().map_err(|_| IndividualError {
            location: Location::Thing,
            reason: InvalidIndividual::Basic,
        })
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
