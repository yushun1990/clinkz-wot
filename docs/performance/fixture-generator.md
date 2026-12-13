# Performance evidence — v6.0

`PERF-CLAIM-001`: A performance claim MUST name exact code/contracts, capability,
profile/backend, workload/input distributions, toolchain/environment, measured
boundary and retained physical owners. Report warm/first-use preparation,
execution, fan-out references versus shared backing, cancellation/cleanup,
saturation and final release where claimed. Logical quota is not measured RAM;
portable compile is not hardware fit; mock traces and protocol counts prove no
generality. Establish budgets/oracles before a gating run, and retain failures.
Measure ordinary source-to-ready independently of any requested inventory,
extra candidate visits and diagnostic rows. Include yield/resume costs only
for a job that actually yields. Schema-valid manifests and deterministic
fixture generation are not measurements.

The v4.9/v5 gateway, constrained and Directory recipes, fixture lock and
generator describe their original workloads. Use the recorded revision to
reproduce them. Current performance claims use the actual owners, facilities
and workload under test. [Archived recipes and schemas](https://github.com/yushun1990/clinkz-wot/tree/74442d3f3b18e8cfaff89ca97712d4e804a99b84/docs/performance) ·
[Archived generator](https://github.com/yushun1990/clinkz-wot/tree/74442d3f3b18e8cfaff89ca97712d4e804a99b84/tools/performance-harness)
