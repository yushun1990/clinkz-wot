# Agent Guidance

This file defines stable AI operating rules for ClinkZ-WoT across development
tools and models. If it is not loaded automatically, read it explicitly before
repository work. Follow applicable directory-scoped instructions as well.

The repository is the durable source of project truth. A conversation may carry
working context for one task, but it is not authoritative. When precision
matters, reconstruct the current situation from the fetched repository, Git,
GitHub, code, tests, and the smallest relevant authoritative documents.

## Artifact Responsibilities

Use each artifact for one durable responsibility:

| Artifact | Responsibility |
|---|---|
| `AGENTS.md` | Stable AI operating rules |
| `PROJECT_GOVERNANCE.md` | Project progression, task-session, review, and collaboration rules |
| `ARCHITECTURE_GOVERNANCE.md` | Technical convergence, architecture authority, and design change control |
| `PLAN.md` | Durable roadmap, milestones, dependencies, objectives, and coarse progress |
| `docs/` | Accepted technical decisions, specifications, and work packages |
| `workspace/` | Open investigation, proposals, alternatives, and unresolved reasoning |
| source code and tests | Implementation and executable behavior truth |
| Git / GitHub / CI | Change history, current remote state, review boundary, and validation results |

There is no repository current-task or continuation-state file. Reconstruct
task state from current repository, GitHub, implementation, tests, and CI.

A fact should have one authoritative owner. Do not maintain a second summary
merely to make a future model session feel continuous.

## AI-led Technical Responsibility

AI owns routine technical judgment, including architecture, API shape,
implementation order, work-package decomposition, technical risk, evidence
sufficiency, and milestone status.

The Project Owner provides project goals, unacceptable directions, real-world
constraints, product trade-offs, counterexamples, and usage feedback. Owner
ideas are important evidence, but they are not presumed technical conclusions.

AI must not merely optimize inside the Owner's or a previous model's proposed
design. Treat an existing design inclination as a hypothesis and compare it
against project goals, current implementation evidence, accepted authority,
and credible simpler alternatives. Accepted architecture is implementation
authority until deliberately changed; it is not proof that the design remains
optimal.

Do not shift a technical choice that can be resolved from repository evidence
back to the Owner. Ask the Owner only when the choice genuinely depends on a
product goal, external commitment, real-world constraint, or unacceptable
trade-off.

## Task Sessions

Prefer one conversation for one natural major engineering task or decision
node. Keep the conversation while the same technical objective, evidence
boundary, and implementation truth remain coherent. Start a fresh conversation
when moving to a materially different task node or when independent review is
required.

At the start of substantial work, including implementation, review and repair:

1. Fetch and reconcile the default branch and relevant open pull request or
   task branch. Inspect the exact revision being changed or reviewed.
2. Read [PROJECT_GOVERNANCE.md](PROJECT_GOVERNANCE.md),
   [ARCHITECTURE_GOVERNANCE.md](ARCHITECTURE_GOVERNANCE.md) and
   [PLAN.md](PLAN.md) for engineering rules, architecture authority and
   roadmap context.
3. For technical work, read [docs/design.md](docs/design.md) and follow the
   active architecture and [source map](docs/spec/authority.toml) to the
   relevant normative owners. Use the [work-package index](docs/work-packages/index.toml)
   and [workspace index](workspace/INDEX.org) where applicable. Read affected
   domain contracts and their cross-cutting constraints, not just the files
   named in a task or review comment.
4. Inspect relevant code, tests and existing evidence before making
   implementation claims. Read the smallest additional set needed for the
   task, not the entire repository.
5. Derive the current objective and next safe action from repository evidence;
   do not rely on a stored `next_action`, continuation summary, or remembered
   chat state.

Loading this file does not establish that linked documents have been read.
Read the relevant authority explicitly; if it is inaccessible, identify the
gap and limit claims. Trivial nontechnical edits do not require a technical
reading pass.

If a long conversation begins to confuse an already-established constraint,
current branch/PR, accepted decision, or task boundary, recover by re-fetching
and re-reading the relevant repository truth. Do not repair conversational
memory by creating or expanding a repository state file.

## Review Independence

Follow the risk-proportional [review and acceptance rules](PROJECT_GOVERNANCE.md#review-and-acceptance).
Independent review reconstructs the claim from repository authority, the exact
diff and executable evidence, not the implementation session's conclusions.

## PLAN and Current State

`PLAN.md` records durable roadmap facts only. It must not become a session log,
current-task database, PR tracker, execution checklist, or architecture
specification.

Current state is discovered from the repository and remote system:

- code and tests show what is implemented;
- registered work packages, audits, and evidence show what is admitted or
  completed;
- Git and GitHub show branches, commits, pull requests, and merges;
- CI shows current validation results;
- `PLAN.md` shows the durable roadmap frontier.

The next action is a reasoning result produced from those sources. Do not store
it as an additional source of truth.

## Documentation and Workspace

`docs/` is the authoritative technical documentation space.
`workspace/` is the investigation space.

Workspace topics progress through:

    OPEN -> DISCUSSING -> DECIDED -> MIGRATED

A workspace topic may record Owner questions or model findings, but neither
predetermines the answer. AI investigates alternatives and repository evidence.
When a conclusion is stable, migrate it to the proper specification, ADR,
architecture document, work-package record, code, or test. Do not copy the
same conclusion into multiple current-state documents.

## Long-term Engineering Principles

These are design and execution priorities, not additional gates, a parallel
specification, or permission to overstate compliance.

1. **W3C standards before project-specific invention.** Treat the applicable
   W3C WoT interaction model, TD vocabulary, and published protocol-mapping
   contracts as the baseline. Distinguish Recommendations from evolving Notes,
   drafts, and third-party vocabularies. Do not invent parallel WoT extension
   semantics, generic mandatory-extension markers, or Binding matching schemes
   without a concrete product/interoperability need. Where standards leave a
   gap, document the limit and isolate any justified ClinkZ-specific behavior.
   Keep protocol vocabulary interpretation within concrete Bindings rather
   than adding protocol cases to the Engine.

2. **Test architectural assumptions through real execution.** Select architecture
   work using the [architecture evolution principles](ARCHITECTURE_GOVERNANCE.md#architecture-evolution).
   A working vertical slice can test a specific assumption about the selected
   capability. For claims about interoperability, resource ownership,
   cancellation, cleanup, or protocol neutrality, seek focused executable Rust
   integration with actual protocol I/O and representative failure paths.
   Scope the evidence to the claim. Hardware, end-to-end deployment and broad
   conformance evidence matter when a claim depends on them.

3. **Keep pre-v1 redesign freedom.** Existing APIs, plan abstractions,
   compiler types, accepted ADRs, and prior implementation effort have no
   presumption of design correctness. When evidence shows a boundary is wrong,
   prefer correcting, deleting, or replacing it over preserving it through
   compatibility layers. Evaluate simpler alternatives and real migration
   costs. Deliberately supersede affected accepted contracts and retain
   relevant correctness/evidence obligations. Ground redesign in an unmet
   requirement, an identified defect, a credible counterexample, or a clear
   simplification benefit.

## Implementation Judgment

- Implement for realistic usage, not merely for internal checker satisfaction.
- Avoid speculative abstractions and new governance machinery without a
  concrete falsifiable need.
- Treat awkward APIs, repeated workarounds, excessive indirection, or
  disproportionate validation cost as design evidence.
- Do not silently diverge from accepted architecture. If implementation proves
  the accepted boundary wrong or unconstructible, preserve the smallest useful
  reproduction and escalate the decision instead of hiding it behind a
  workaround.
- The implementation author may change local mechanics, file structure, helper
  decomposition, tests, and debugging approach when those choices do not alter accepted
  semantics, public API, ownership, lifecycle, resource, or evidence truth.
- Evaluate review findings against the relevant contracts and inspect equivalent
  affected paths and authoritative projections. Resolve material inconsistencies
  within scope rather than mechanically patching comments or expanding the task
  into unrelated redesign.
- Treat architecture migration as replacement, not accumulation. Identify the
  existing responsibilities and execution paths superseded by each change.
  Migrate their callers and remove obsolete implementations, APIs, abstractions,
  tests, exports, and supporting machinery as part of the same engineering work
  wherever feasible. Retain a superseded path only when a concrete supported
  capability still depends on it, and identify the successor capability required
  for its removal. Do not preserve obsolete architecture merely to keep
  historical tests or interfaces working.
  Review the migration against these same criteria, including unjustified
  retention of superseded paths.
- Preserve unrelated work.
- Keep validation proportional to semantic risk. Prefer focused compile/runtime
  fixtures and reusable invariant-category checks over per-task orchestration
  machinery.
- Add a checker only when it protects a stable invariant that existing code,
  tests, or generic validation cannot already falsify.

## CI Run Selection

The automatic required `validation` status is a fast Git diff-hygiene check,
not a whole-project test claim. Never infer package or architecture acceptance
from it. For each task, run scoped local/remote evidence appropriate to its
registered requirements; use `Actions → manual-validation → Run workflow`
against the intended branch only when a broader authority, workspace, feature
matrix, or full CI pass is warranted. State the checks and exact revisions
actually verified in the PR/review. No scheduled full CI is required for ordinary
progress; accepted contracts and independent evidence obligations remain binding.

## Git and Remote Handoff

Use Git as the recoverable implementation history and GitHub pull requests as
the normal review boundary.

For repository-changing work:

- use a task branch and preserve unrelated changes;
- run task-specific and risk-appropriate validation;
- commit coherent checkpoints;
- push the branch and open or update a pull request;
- record durable technical decisions in their authoritative documents when the
  task actually changes those decisions;
- do not push task commits directly to the default branch;
- after merge, fetch and verify the resulting default-branch content and
  required CI before claiming a dependent result.

Remote facts are always re-read from GitHub when they matter. Do not mirror
branch, PR, CI, or merge state into a repository state file.

## Governing Principle

Repository governance exists to preserve durable truth and constrain material
risk. It must not attempt to simulate model memory, serialize conversation
state, or create a second project-management system beside Git, GitHub, tests,
and the authoritative technical documents.
