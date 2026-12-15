# 0087 Consumer Owned Compilation Cell Projection

Status: MIGRATED

Core can compile with `std` while its Servient caller uses a portable
configuration. The [original test](https://github.com/yushun1990/clinkz-wot/blob/64d38eb9f9a00044254aa0dd5b23ccc655fbc161/servient/tests/consumer_property_read/ownership_mixed_cells.rs)
enforced matching cells for that particular policy. The [later mixed-feature test](https://github.com/yushun1990/clinkz-wot/blob/3d09b65169834838ce2cb3726452c779527917ed/servient/tests/consumer_property_read/ownership_mixed_cells.rs)
deliberately **accepted** compatible static execution across those crate
features. [#313](https://github.com/yushun1990/clinkz-wot/pull/313) then
removed the restricted runtime and its cell projections.

[Actual assignment](../docs/spec/planning.md#independent-preparation-and-execution)
determines eligibility. Check the representation, services, storage and
progress the deployment uses. Cargo labels and [0086's configuration keys](0086-consumer-owned-artifact-configuration.md)
cannot prove compatibility. The passive getters, equality check and tranche
prechecks impose no prerequisite on Host or caller-owned execution.

## Original finding and repair

The accepted [eligibility rule](https://github.com/yushun1990/clinkz-wot/blob/b8ead9a092207ad41db44ea9c8d87d57cbff1f27/docs/spec/consumer-resource-ownership.md#schema-applicability-and-identity)
requires the registration's captured singleton cell to match the checked
Servient policy before provisioning effects. Cargo can unify Core/std while
Servient remains no-default or async-no-std. The original production test
`owned_mixed_core_and_servient_cells_must_reject_before_clock_and_parent_mutation`
constructs that graph, captures the canonical Core/std configuration and complete
owner, then observes successful portable runtime provisioning and one clock read.
Both portable commands failed before the repair. The
[successor evidence](../docs/evidence/WP-400-consumer-resource-ownership.toml)
owns the exact keys, commands and observations.

The scoped correction was recorded in the
[specification amendment](https://github.com/yushun1990/clinkz-wot/blob/b8ead9a092207ad41db44ea9c8d87d57cbff1f27/docs/spec/consumer-resource-ownership.md#compilation-cell-projection-amendment),
[two API targets](https://github.com/yushun1990/clinkz-wot/blob/b8ead9a092207ad41db44ea9c8d87d57cbff1f27/docs/api-ownership.csv) and
[admission scope](https://github.com/yushun1990/clinkz-wot/blob/b8ead9a092207ad41db44ea9c8d87d57cbff1f27/docs/work-packages/WP-400-consumer-resource-ownership-admission.md).
Those records defined the passive getters, captured singleton-cell semantics,
comparison before effects, source boundary and completion obligations.

## Rejected alternatives

| Alternative | Reason |
| --- | --- |
| Reconstruct a configuration inside Servient | The constructor still runs Core's feature-selected code, so this reproduces the captured Core cell rather than observing Servient's cell. |
| Probe or decode the digest | A hash is not an inspectable coordinate; probing also couples eligibility to private policy/result operands and cannot establish policy correspondence. |
| Let Core's cell silently redefine Servient's identity | Changes the accepted composition and complete-policy identity contract, including canonical portable keys. |
| Reject all owned portable registrations | Violates admitted matching portable composition; true portable downstream production paths already exist. |
| Expose the installed client or permit custom support | Adds operational authority and weakens the closed complete-owner proof unnecessarily. |
| Introduce a public cell enum or support mask | Adds a type or multi-cell contract where the existing three fixed coordinate spellings suffice. |

## Original review boundary

The original PR #184 configuration amendment did not admit either new public
projection. The accepted correction changes neither the canonical encodings nor
which crate determines each captured cell. It selects passive observation of the
existing complete owner, preserving the original rule rather than weakening it.
The [scope review](https://github.com/yushun1990/clinkz-wot/pull/187#pullrequestreview-5544009375)
covered the API delta. The [readmission record](../docs/work-packages/WP-400-consumer-resource-ownership-admission.md#compilation-cell-readmission)
and subsequent implementation evidence above close the historical question.
