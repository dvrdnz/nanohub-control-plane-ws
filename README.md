# NanoHub Control Plane Workspace (Scaffold)

Minimal workspace scaffold for a governance-ready, single-node-first control plane.

Core idea:
- `no_std` core for capability facts, policy decisions, and deterministic planning.
- `std` edge for runtime execution.
- fail-closed behavior on insufficient evidence.
- canonical `FactSet` semantics (one fact per capability key).

## Layout

- `crates/contracts`: capability/fact/decision/control-spec/plan contracts
- `crates/evidence_core_no_std`: evidence gating (`KnownPresent`, `KnownAbsent`, `Unknown`)
- `crates/policy_core_no_std`: generic fail-closed decisions over capabilities
- `crates/planner_core_no_std`: deterministic plan construction from drift effects
- `crates/reconcile_core`: policy-gated drift calculation and planner orchestration
- `crates/executor_core_std`: runtime executor abstraction and plan runner
- `crates/runtime_*`: runtime adapters (stub)
- `apps/control_plane_app`: minimal fail-closed demo app

Planning pipeline:
- `FactSet` (observed) + `PolicyInput` + `ControlSpec` (`goal`) -> `Decision` + drift effects.
- `drift effects + PlanMetadata` -> deterministic `Plan` (planner core).
- `PlanStep` preconditions use explicit requirement state:
  - `CapabilityRequirement { key, state }`

## Quick Start

```bash
cargo check --workspace
cargo test --workspace
cargo run -p nh-control-plane-app
```
