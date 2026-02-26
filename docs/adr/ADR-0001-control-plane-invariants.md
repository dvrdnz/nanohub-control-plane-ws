# ADR-0001: Control Plane Invariants and Bootstrap Phases

## Status
Accepted

## Date
2026-02-26

## Context
NanoHub needs a workspace-first architecture that can evolve from single-node execution into a governance-capable control plane.

Hard constraint:
- Facts that cannot be safely classified must not be assumed in upper layers.
- Unknown system state must block execution paths when safety-relevant.

## Decision
Adopt a four-layer architecture with strict boundaries:

1. Evidence
- Collect and normalize facts.
- Produce explicit known/unknown semantics.

2. Policy
- Convert facts + tenant/workspace context into decisions:
  - `Allow`
  - `Deny`
  - `RequireApproval`
  - `InsufficientEvidence`

3. Planner
- Deterministic plan graph generation.
- Same input facts/spec => same plan.

4. Executor
- Runtime-specific side effects (Python, shell, POSIX, later others).
- Must execute only approved plan steps.

## Invariants

1. Unknown is first-class.
- Missing or weak evidence is represented explicitly.

2. Fail-closed policy.
- `InsufficientEvidence` blocks execution.

3. No inference drift upward.
- Upper layers may only use explicit facts/decisions.

4. Deterministic planning.
- No randomness or hidden runtime coupling in planner logic.
- `PlanStep.id` must be derived deterministically from control spec + effect.

5. Canonical facts.
- `FactSet` must contain a single canonical `Fact` per `CapabilityKey`.
- Merge/conflict resolution must be deterministic.

6. Auditability.
- Every executed step emits structured report data.

## Bootstrap Phases

1. Phase 1: Ontology freeze
- Implement and stabilize contracts:
  - `Fact`, `FactSet`, `Decision`, `ControlSpec`, `PlanStep`, `ExecutionReport`

2. Phase 2: Minimal policy + planner
- Implement fail-closed decision logic.
- Implement deterministic plan builder:
  - input: `PlanMetadata` + drift effects (`Vec<DesiredEffect>`)
  - output: stable `Plan` with deterministic step identifiers
  - each plan step precondition is explicit (`CapabilityRequirement { key, state }`)
  - no real OS side effects

- Implement reconcile entrypoint:
  - input: observed `FactSet` + `PolicyInput` + `ControlSpec`
  - output: `Decision` + optional `Plan` + `ReconcileState`
  - responsibilities:
    - policy decision
    - drift calculation (`Observed + Desired -> Diff`)
    - `Converged` when drift is empty
    - planner invocation only when drift exists and decision is `Allow`

3. Phase 3: Minimal local executor
- Add local runtime execution boundary.
- Keep single-node only.

4. Phase 4: Runtime plugins
- Add Python runtime plugin first.
- Add other runtimes without changing core contracts.

## Consequences

Positive:
- Governance capability is built in early.
- Runtime plugins remain replaceable and isolated.
- Future multi-node and trust upgrades stay feasible.

Tradeoff:
- Initial modeling effort is higher.
- Strict boundaries reduce short-term convenience but avoid architectural debt.
