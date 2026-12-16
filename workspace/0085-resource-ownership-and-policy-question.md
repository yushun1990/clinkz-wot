# 0085 Resource Ownership and Policy Question

Status: MIGRATED

## Investigation boundary

Reassess whether the protocol-neutral engine must budget concrete binding SDK
memory, rather than treating centralized quotas, their removal or a shared
manager as a premise. Reconstruct historical rationale, actual counter/Runtime
behavior, controlled evidence and the Host/embedded failure boundary. Reconsider
ADR-0022 and PR #178's prerequisite framing without implementing a binding,
qualifying an HTTP SDK, changing production source or merging that PR.

Inputs include original design/resource history, ADR-0006/0009/0011/0015/0022,
Foundation/Binding/Planning/Runtime authorities, topics 0037/0045/0047/0071/0076/
0083, Review 07, both Property Read gate manifests and completed Consumer Runtime
evidence. PR #178's exact diff/discriminators are scoped counterexamples, not
acceptance of their proposed remedy.

## Migration

[ADR-0023](../docs/ADRs/0023-resource-ownership-and-policy-boundaries.org)
separated Engine obligations from SDK policy. Its staged activation and
readmission sequence belonged to the restricted Read implementation.
[ADR-0027](../docs/ADRs/0027-resource-ownership-and-interaction-acceptance.org),
retained by [ADR-0028](../docs/ADRs/0028-capability-oriented-engine-composition.org),
places limits at each owner. A debit cannot provide storage or prove a
callback has stopped. Keep rollback, bounded progress, original rights and
evidence, backed successful values and [physical release](../docs/spec/binding-spi.md#physical-retirement).

[Foundation](../docs/spec/foundation.md) requires a supplier for any promised
aggregate quota or available capacity. Ordinary admission requires neither
an Engine-wide ledger nor an SDK memory projection or idle-fit certificate.
[WP-000](../docs/work-packages/WP-000-foundation.md#remaining-callers-of-legacy-accounting)
and [#335](https://github.com/yushun1990/clinkz-wot/issues/335) retire
accounts, footprints, work vectors and generated limits with their last
callers. Preserve outstanding claims on any continuing shared ceiling.
