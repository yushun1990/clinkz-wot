//! Continuing Consumer Actions. Native mappings and opaque continuation backing
//! belong to the selected Binding; neither is logical invocation authority.
use crate::{
    consumer::ConsumerDataService,
    data_schema::{PreparedSchema, ValueSchemas},
    execution::action::ActionReply,
    host_accounts::HostCapacityReservation,
    security::{OutboundSecurity, SecurityRequirement},
    *,
};
use alloc::{boxed::Box, vec::Vec};
use core::{
    any::Any,
    task::{Context, Poll},
};

/// Backing limits enforced by the native owner. Together with configuration
/// these delimit what the Host admits for one specific operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConsumerActionBounds {
    /// Native exchange backing through acknowledged close.
    pub exchange_bytes: u64,
    pub temporary_bytes: u64,
    /// Opaque Invoke continuation. Zero means the operation cannot return one.
    pub continuation_bytes: u64,
    /// Complete owned application result. Zero means the operation cannot return one.
    pub response_bytes: u64,
}

pub type ConsumerActionReply = ActionReply<Box<dyn Any>, ConsumerActionOutput>;

/// Stable result backing lent directly by the Host settlement. A Binding can
/// move an existing output or a byte buffer acquired before the native effect.
pub struct ConsumerActionOutput(ActionOutputBacking);

enum ActionOutputBacking {
    Interaction(InteractionOutput),
    Buffered(Vec<u8>, &'static str),
}

impl From<InteractionOutput> for ConsumerActionOutput {
    fn from(output: InteractionOutput) -> Self {
        Self(ActionOutputBacking::Interaction(output))
    }
}

impl ConsumerActionOutput {
    pub fn buffered(body: Vec<u8>, media: &'static str) -> Self {
        Self(ActionOutputBacking::Buffered(body, media))
    }

    pub fn view(&self) -> InteractionOutputView<'_> {
        static EMPTY: InteractionOutput = InteractionOutput::empty();
        match &self.0 {
            ActionOutputBacking::Interaction(output) => output.view(),
            ActionOutputBacking::Buffered(body, media) => InteractionOutputView::new(
                Some(PayloadView {
                    body,
                    content_type: media,
                    content_coding: None,
                }),
                InteractionStatus::Ok,
                EMPTY.view().metadata(),
            ),
        }
    }

    pub fn backing_bytes(&self) -> Option<usize> {
        match &self.0 {
            ActionOutputBacking::Interaction(output) => interaction_output_backing(output)?
                .checked_sub(core::mem::size_of::<InteractionOutput>())?
                .checked_add(core::mem::size_of::<Self>()),
            ActionOutputBacking::Buffered(body, _) => {
                core::mem::size_of::<Self>().checked_add(body.capacity())
            }
        }
    }
}

/// Owns a finite native exchange, not the continuing invocation. Ready/error
/// never disposes this owner. Close may return an original late observation;
/// pending/error retains every owner and requires further cleanup progress.
/// A poll error does not waive late response validation or retention: the
/// invocation keeps that error independently of an observation from close.
pub trait ConsumerActionExchange {
    fn poll(&mut self, cx: &mut Context<'_>) -> Poll<CoreResult<ConsumerActionReply>>;
    fn poll_close(&mut self, cx: &mut Context<'_>)
    -> Poll<CoreResult<Option<ConsumerActionReply>>>;
    fn abort_local(self: Box<Self>);
}

/// Binding-owned immutable native instructions. Both methods are bounded,
/// passive and stable for the lifetime of the program. Programs retain their
/// target requirements and operands without retaining an executor or service.
pub trait ConsumerActionProgram {
    fn operation(&self) -> Operation;
    fn native_definition(&self) -> &dyn Any;
    /// Check whether this control can use the original Invoke's continuation
    /// under the prepared configurations. Unsupported declines this pair.
    fn supports_continuation(&self, _invoke: &dyn ConsumerActionProgram) -> CoreResult<()> {
        Err(unsupported())
    }
}

/// Application value and security requirements visible to static preparation
/// capabilities and to actual installation. Native status and acknowledgement
/// envelopes belong to the Binding.
#[derive(Clone, Copy)]
pub struct ConsumerActionRequirements<'a> {
    pub operation: Operation,
    pub input: Option<(&'a PreparedSchema, &'a str)>,
    pub output: Option<(&'a PreparedSchema, &'a str)>,
    pub security: &'a SecurityRequirement,
}
impl<'a> ConsumerActionRequirements<'a> {
    pub fn new(
        operation: Operation,
        schemas: &'a ValueSchemas,
        request_media: &'a str,
        response_media: &'a str,
        security: &'a SecurityRequirement,
    ) -> Self {
        Self {
            operation,
            input: schemas
                .input
                .as_ref()
                .filter(|_| operation == Operation::InvokeAction)
                .map(|schema| (schema, request_media)),
            output: schemas
                .output
                .as_ref()
                .filter(|_| operation != Operation::CancelAction)
                .map(|schema| (schema, response_media)),
            security,
        }
    }
}

/// Actual service facets supplied to native qualification. Only roles used by
/// this operation are supplied. Qualification must not authorize or issue grants.
pub struct ConsumerActionServiceView<'a> {
    pub input: Option<&'a dyn ConsumerDataService>,
    pub output: Option<&'a dyn ConsumerDataService>,
    pub access: &'a dyn crate::consumer::ConsumerAccessService,
}

pub struct ConsumerActionRequest<'a> {
    pub destination: &'a str,
    pub input: Option<&'a Payload>,
    pub continuation: Option<&'a dyn Any>,
    pub security: Option<OutboundSecurity>,
}

/// Live native participant for a continuing Action. All inspection,
/// qualification and destination calculation are bounded and effect-free.
/// Only start/poll/close enter native execution.
pub trait ConsumerActionExecutor {
    fn identity(&self) -> BindingRegistrationIdentity;
    /// Covers all executable support, native bounds and actual continuation
    /// contracts. Advance before changing these and never reuse a revision
    /// while an installation can retain it. Zero can declare fixed support.
    fn qualification_revision(&self) -> u64;
    /// Check the actual configuration, concrete native program, operands and
    /// compatibility with the selected meaning and actual executable services.
    fn qualify_action(
        &self,
        operation: &ConsumerActionOperation,
        requirements: ConsumerActionRequirements<'_>,
        services: ConsumerActionServiceView<'_>,
    ) -> CoreResult<ConsumerActionBounds>;
    /// Lend the transfer contract of this actual Invoke executor/program pair.
    /// This is static evidence about the continuation it emits, not a token
    /// for a live invocation. Its representation is jointly understood by the
    /// concrete participants and may be used across different Bindings.
    fn continuation_contract<'a>(
        &'a self,
        _invoke: &'a ConsumerActionOperation,
    ) -> CoreResult<&'a dyn Any> {
        Err(unsupported())
    }
    /// Check this actual control executor/program against the original
    /// installed Invoke's contract, including any native transfer operands.
    fn qualify_continuation(
        &self,
        _control: &ConsumerActionOperation,
        _origin: &dyn Any,
    ) -> CoreResult<()> {
        Err(unsupported())
    }
    fn destination(
        &self,
        program: &dyn ConsumerActionProgram,
        continuation: Option<&dyn Any>,
    ) -> CoreResult<Box<str>>;
    /// Start must use the same authorized destination and secure all promised
    /// native backing first. A refused start leaves no native effects.
    fn start(
        &self,
        program: &dyn ConsumerActionProgram,
        request: ConsumerActionRequest<'_>,
    ) -> CoreResult<Box<dyn ConsumerActionExchange>>;
}

pub struct ConsumerActionOperation {
    pub program: Box<dyn ConsumerActionProgram>,
    /// Preparation target label used for selection, independent of executor identity.
    pub binding: BindingId,
    /// Original selected Form target. The Binding resolves native templates.
    pub endpoint: Box<str>,
    pub form: u32,
    pub operation: Operation,
    pub request_media: Box<str>,
    /// An explicit response media overrides the Form media.
    pub response_media: Option<Box<str>>,
    /// Native coding is qualified by the Binding. Application values are uncoded.
    pub content_coding: Option<Box<str>>,
    pub security: SecurityRequirement,
}
impl ConsumerActionOperation {
    pub fn requirements<'a>(&'a self, schemas: &'a ValueSchemas) -> ConsumerActionRequirements<'a> {
        ConsumerActionRequirements::new(
            self.operation,
            schemas,
            &self.request_media,
            self.response_media
                .as_deref()
                .unwrap_or(&self.request_media),
            &self.security,
        )
    }

    fn check(&self, operation: Operation) -> CoreResult<()> {
        if self.operation != operation
            || self.program.operation() != operation
            || self.endpoint.is_empty()
            || self.endpoint.len() > 256
            || self.request_media.is_empty()
            || self
                .response_media
                .as_ref()
                .is_some_and(|media| media.is_empty())
            || !self.security.is_conjunction()
        {
            return Err(invalid());
        }
        Ok(())
    }
}

pub struct ConsumerActionDefinitionInput {
    pub target: AffordanceTarget,
    pub schemas: ValueSchemas,
    pub invoke: ConsumerActionOperation,
    pub query: Option<ConsumerActionOperation>,
    pub cancel: Option<ConsumerActionOperation>,
    // Last: original preparation backing through final destruction.
    pub funding: Vec<HostCapacityReservation>,
}
/// Reusable source-free meaning and native programs for one selected Action.
pub struct ConsumerActionDefinition(ConsumerActionDefinitionInput);

impl ConsumerActionDefinition {
    /// Checks source-free shape and prepared continuation compatibility.
    /// Planning establishes operation applicability and complete TD support.
    pub fn try_new(
        input: ConsumerActionDefinitionInput,
    ) -> Result<Self, BindingInputRejection<ConsumerActionDefinitionInput>> {
        let check = || {
            if !matches!(input.target, AffordanceTarget::Action(_))
                || input.target.name().is_none_or(|name| name.len() > 256)
            {
                return Err(invalid());
            }
            input.invoke.check(Operation::InvokeAction)?;
            for (operation, control) in [
                (Operation::QueryAction, input.query.as_ref()),
                (Operation::CancelAction, input.cancel.as_ref()),
            ] {
                if let Some(control) = control {
                    control.check(operation)?;
                    control
                        .program
                        .supports_continuation(input.invoke.program.as_ref())?;
                }
            }
            Ok(())
        };
        match check() {
            Ok(()) => Ok(Self(input)),
            Err(error) => Err(BindingInputRejection::new(
                input,
                BindingOperationalError::new(error),
            )),
        }
    }

    pub fn input(&self) -> &ConsumerActionDefinitionInput {
        &self.0
    }

    pub fn into_input(self) -> ConsumerActionDefinitionInput {
        self.0
    }
}

fn invalid() -> CoreError {
    CoreError::Validation(ErrorContext::new(ErrorPhase::Validate, RetryClass::Never))
}
fn unsupported() -> CoreError {
    CoreError::UnsupportedOperation(ErrorContext::new(ErrorPhase::Admission, RetryClass::Never))
}
