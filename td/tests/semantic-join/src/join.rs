use alloc::{alloc::alloc, boxed::Box};
use clinkz_wot_core::{
    BindingArtifactEnvelope, BindingArtifactIdentity, BindingArtifactRole, BindingCandidate,
    LogicalInteractionPlan, PlanId, PlanSetGeneration, ThingId,
};
use clinkz_wot_foundation::{Generation, SlotIndex, WorkBudget};
use clinkz_wot_planning::{BindingCompilerExtension, BindingCompilerInput, BindingCompilerStep};
use clinkz_wot_property_read_binding_fixture::{MockArtifact, MockCompiler, MockCompilerCursor};
use clinkz_wot_td::{
    ValidatedPropertyReadCursor, ValidatedPropertyReadEvent as Event, ValidatedPropertyReadForm,
    ValidatedPropertyReadStep as ReadStep, ValidatedThingCause,
};
use core::{alloc::Layout, cell::Cell};

use crate::registration::Registration;

// Closed fixture envelope, deliberately unrelated to named product maxima.
pub const SLOTS: usize = 8;
pub const SCOPES: usize = 4;
#[derive(Clone, Copy)]
pub struct Limits {
    pub copy_request_bytes: u64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            copy_request_bytes: 256,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cause {
    Td(ValidatedThingCause),
    MissingId,
    IneligibleSecurity,
    Capacity,
    Allocation,
    Compiler,
    Cancelled,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Materialize,
    Compile,
}
#[derive(Default)]
pub struct Calls {
    pub starts: Cell<usize>,
    pub steps: Cell<usize>,
    pub aborts: Cell<usize>,
}

impl Limits {
    fn copy(&self, text: &str) -> Result<Box<str>, Cause> {
        if text.is_empty() {
            return Ok(Box::from(""));
        }
        let size = text.len() as u64;
        if size > self.copy_request_bytes {
            return Err(Cause::Capacity);
        }
        let layout = Layout::array::<u8>(text.len()).map_err(|_| Cause::Capacity)?;
        // SAFETY: nonzero checked Layout, null handled, every byte initialized
        // from valid UTF-8; Box assumes the exact allocation and alignment.
        let pointer = unsafe { alloc(layout) };
        if pointer.is_null() {
            return Err(Cause::Allocation);
        }
        unsafe { pointer.copy_from_nonoverlapping(text.as_ptr(), text.len()) };
        Ok(unsafe {
            Box::from_raw(core::ptr::slice_from_raw_parts_mut(pointer, text.len()) as *mut str)
        })
    }
}
struct Lookup {
    name: Box<str>,
    start: usize,
    end: usize,
}
pub struct Row {
    pub property_ordinal: u32,
    pub plan: LogicalInteractionPlan,
    pub artifact: Option<BindingArtifactEnvelope<MockArtifact>>,
    pub raw: Box<str>,
    pub coding: Option<Box<str>>,
    pub scopes: [Option<Box<str>>; SCOPES],
}
/// Concrete owned output: no generic payload/callback or source lifetime.
pub struct Draft {
    rows: [Option<Row>; SLOTS],
    lookup: [Option<Lookup>; SLOTS],
    properties: usize,
    plans: usize,
}
impl Draft {
    fn new() -> Self {
        Self {
            rows: core::array::from_fn(|_| None),
            lookup: core::array::from_fn(|_| None),
            properties: 0,
            plans: 0,
        }
    }
    pub fn counts(&self) -> (usize, usize) {
        (self.properties, self.plans)
    }

    pub fn lookup_range(&self, name: &str) -> Option<(usize, usize)> {
        self.lookup[..self.properties]
            .iter()
            .flatten()
            .find(|r| r.name.as_ref() == name)
            .map(|r| (r.start, r.end))
    }
    pub fn select(&self, name: &str, original: Option<u32>) -> Option<&Row> {
        let (start, end) = self.lookup_range(name)?;
        self.rows[start..end]
            .iter()
            .flatten()
            .find(|r| original.is_none_or(|i| i == r.plan.form_index()))
    }
}
pub struct Build<'td, 'registration> {
    read: Option<ValidatedPropertyReadCursor<'td>>,
    compiler: &'registration MockCompiler,
    calls: &'registration Calls,
    candidate: BindingCandidate,
    draft: Option<Draft>,
    phase: Phase,
    limits: Limits,
    id: Box<str>,
    coordinate: usize,
    cursor: Option<MockCompilerCursor>,
}
#[allow(clippy::large_enum_variant)]
pub enum Step<'td, 'registration> {
    Pending(Build<'td, 'registration>),
    Complete(Draft),
    Failed(Cause),
}
impl<'td, 'registration> Build<'td, 'registration> {
    pub fn new(
        read: ValidatedPropertyReadCursor<'td>,
        registration: &'registration Registration,
        calls: &'registration Calls,
        limits: Limits,
    ) -> Result<Self, Cause> {
        let id = limits.copy(read.id().ok_or(Cause::MissingId)?)?;
        let identity = registration.identity();
        Ok(Self {
            read: Some(read),
            compiler: registration.compiler().compiler(),
            calls,
            candidate: BindingCandidate::new(
                identity.binding_id(),
                identity.binding_generation(),
                identity.configuration(),
                identity.artifact_compatibility(),
                0,
                0,
            ),
            draft: Some(Draft::new()),
            phase: Phase::Materialize,
            limits,
            id,
            coordinate: 0,
            cursor: None,
        })
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn counts(&self) -> (usize, usize) {
        self.draft.as_ref().unwrap().counts()
    }

    pub fn compiler_pending(&self) -> bool {
        self.cursor.is_some()
    }

    pub fn step(mut self, td_turn: &mut WorkBudget, cancel: bool) -> Step<'td, 'registration> {
        if cancel {
            return Step::Failed(Cause::Cancelled);
        }
        match self.tick(td_turn) {
            Ok(Some(draft)) => Step::Complete(draft),
            Ok(None) => Step::Pending(self),
            Err(cause) => Step::Failed(cause),
        }
    }
    fn tick(&mut self, td_turn: &mut WorkBudget) -> Result<Option<Draft>, Cause> {
        match self.phase {
            Phase::Materialize => {
                let read = self.read.as_mut().unwrap();
                let draft = self.draft.as_mut().unwrap();
                match read.step(td_turn, false).map_err(Cause::Td)? {
                    ReadStep::Pending => (),
                    ReadStep::Ready(Event::Property { ordinal, name }) => {
                        let i = ordinal as usize;
                        if i != draft.properties || i >= SLOTS {
                            return Err(Cause::Capacity);
                        }
                        if i > 0 {
                            draft.lookup[i - 1].as_mut().unwrap().end = draft.plans;
                        }
                        draft.lookup[i] = Some(Lookup {
                            name: self.limits.copy(name)?,
                            start: draft.plans,
                            end: draft.plans,
                        });
                        draft.properties += 1;
                        read.acknowledge();
                    }
                    ReadStep::Ready(Event::Form(form)) => {
                        if form.security_count() != 1 || form.security_scheme() != Some("nosec") {
                            return Err(Cause::IneligibleSecurity);
                        }
                        if form.scopes().len() > SCOPES || draft.plans == SLOTS {
                            return Err(Cause::Capacity);
                        }
                        draft.rows[draft.plans] = Some(materialize_form(
                            &self.limits,
                            &self.id,
                            draft.plans,
                            &form,
                        )?);
                        draft.plans += 1;
                        read.acknowledge();
                    }
                    ReadStep::Done => {
                        if draft.properties > 0 {
                            draft.lookup[draft.properties - 1].as_mut().unwrap().end = draft.plans;
                        }
                        self.read = None;
                        self.phase = Phase::Compile;
                    }
                }
            }
            Phase::Compile => {
                if self.coordinate == self.draft.as_ref().unwrap().plans {
                    return Ok(self.draft.take());
                }
                let draft = self.draft.as_mut().unwrap();
                let row = draft.rows[self.coordinate].as_mut().unwrap();
                let input = BindingCompilerInput::new(
                    &row.plan,
                    self.candidate,
                    BindingArtifactRole::ConsumerCall,
                );
                if self.cursor.is_none() {
                    self.calls.starts.set(self.calls.starts.get() + 1);
                    self.cursor = Some(self.compiler.start(&input).map_err(|_| Cause::Compiler)?);
                    return Ok(None);
                }
                self.calls.steps.set(self.calls.steps.get() + 1);
                let artifact = match self.compiler.step(&input, self.cursor.take().unwrap()) {
                    BindingCompilerStep::Complete(out) => out,
                    BindingCompilerStep::Pending(cursor) => {
                        self.cursor = Some(cursor);
                        return Err(Cause::Compiler);
                    }
                    BindingCompilerStep::Failed(failure) => {
                        self.cursor = Some(failure.into_parts().1);
                        return Err(Cause::Compiler);
                    }
                };
                let identity = BindingArtifactIdentity::new(
                    PlanSetGeneration::INITIAL,
                    row.plan.plan_id(),
                    self.candidate.binding_id(),
                    self.candidate.binding_generation(),
                    self.candidate.configuration(),
                    self.candidate.compatibility(),
                    BindingArtifactRole::ConsumerCall,
                );
                row.artifact = Some(
                    BindingArtifactEnvelope::try_new(identity, artifact)
                        .map_err(|_| Cause::Compiler)?,
                );
                self.coordinate += 1;
            }
        }
        Ok(None)
    }
}
impl Drop for Build<'_, '_> {
    fn drop(&mut self) {
        if self.cursor.take().is_some() {
            self.calls.aborts.set(self.calls.aborts.get() + 1);
        }
        self.read = None;
        drop(self.draft.take());
    }
}

fn materialize_form(
    limits: &Limits,
    id: &str,
    slot: usize,
    f: &ValidatedPropertyReadForm<'_>,
) -> Result<Row, Cause> {
    let plan = LogicalInteractionPlan::try_property_read(
        PlanId::new(SlotIndex::new(slot as u32), Generation::INITIAL),
        ThingId::new(limits.copy(id)?.into_string()),
        limits.copy(f.property_name())?,
        f.original_index(),
        limits.copy(f.resolved_href())?,
        Some(limits.copy(f.content_type())?),
        f.subprotocol().map(|s| limits.copy(s)).transpose()?,
    )
    .map_err(|_| Cause::Compiler)?;
    let raw = limits.copy(f.href())?;
    let coding = f.content_coding().map(|s| limits.copy(s)).transpose()?;
    let mut scopes = core::array::from_fn(|_| None);
    for (slot, value) in scopes.iter_mut().zip(f.scopes()) {
        *slot = Some(limits.copy(value)?);
    }
    Ok(Row {
        property_ordinal: f.property_ordinal(),
        plan,
        artifact: None,
        raw,
        coding,
        scopes,
    })
}
