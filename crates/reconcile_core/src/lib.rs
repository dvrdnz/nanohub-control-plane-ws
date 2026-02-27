#![no_std]

extern crate alloc;

use alloc::vec::Vec;
use nh_contracts::{
    ControlSpec, Decision, DesiredEffect, ExecutionReport, ExecutionStatus, FactSet, Plan,
    RequiredState,
};
use nh_planner_core::{PlanMetadata, PlanningError, build_plan};
use nh_policy_core::{PolicyInput, decide};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconcileState {
    Planned,
    Converged,
    DriftDetected,
    Blocked,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconcileOutcome {
    pub decision: Decision,
    pub state: ReconcileState,
    pub plan: Option<Plan>,
    pub planning_error: Option<PlanningError>,
}

pub fn reconcile(facts: &FactSet, policy: &PolicyInput, spec: &ControlSpec) -> ReconcileOutcome {
    let decision = decide(facts, policy);
    if decision != Decision::Allow {
        return ReconcileOutcome {
            decision,
            state: ReconcileState::Blocked,
            plan: None,
            planning_error: None,
        };
    }

    let drift_effects = compute_drift_effects(facts, spec, policy.min_confidence_bp);
    if drift_effects.is_empty() {
        return ReconcileOutcome {
            decision,
            state: ReconcileState::Converged,
            plan: None,
            planning_error: None,
        };
    }

    let metadata = PlanMetadata::from_spec(spec);
    match build_plan(&metadata, &drift_effects) {
        Ok(plan) => ReconcileOutcome {
            decision,
            state: ReconcileState::Planned,
            plan: Some(plan),
            planning_error: None,
        },
        Err(error) => ReconcileOutcome {
            decision,
            state: ReconcileState::Failed,
            plan: None,
            planning_error: Some(error),
        },
    }
}

fn compute_drift_effects(
    facts: &FactSet,
    spec: &ControlSpec,
    min_confidence_bp: u16,
) -> Vec<DesiredEffect> {
    let mut goal = spec.goal.clone();
    goal.sort();
    goal.dedup();

    let mut effects = Vec::new();
    for requirement in goal {
        match facts.check_requirement(&requirement, min_confidence_bp) {
            Some(true) => {}
            Some(false) | None => {
                effects.push(match requirement.state {
                    RequiredState::Present => DesiredEffect::CapabilityPresent(requirement.key),
                    RequiredState::Absent => DesiredEffect::CapabilityAbsent(requirement.key),
                });
            }
        }
    }

    effects
}

pub fn evaluate(report: &ExecutionReport) -> ReconcileState {
    match report.status {
        ExecutionStatus::Succeeded => ReconcileState::Converged,
        ExecutionStatus::Partial => ReconcileState::DriftDetected,
        ExecutionStatus::Blocked(_) => ReconcileState::Blocked,
        ExecutionStatus::Failed => ReconcileState::Failed,
    }
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use nh_contracts::{
        CapabilityClass, CapabilityKey, CapabilityRequirement, EvidenceMeta, EvidenceSource,
        ExecutionClass, ExecutionTarget, Fact, FactValue,
    };

    fn key(class: CapabilityClass, name: &str) -> CapabilityKey {
        CapabilityKey::new(class, name)
    }

    fn bool_fact(key: CapabilityKey, value: bool, confidence_bp: u16) -> Fact {
        Fact {
            key,
            value: FactValue::Bool(value),
            meta: EvidenceMeta {
                confidence_bp,
                source: EvidenceSource::Probe,
            },
        }
    }

    #[test]
    fn reconcile_blocks_when_policy_is_not_allow() {
        let facts = FactSet::new();
        let mut policy = PolicyInput::new(9000);
        policy.required.push(CapabilityRequirement::present(key(
            CapabilityClass::Runtime,
            "python",
        )));

        let mut spec = ControlSpec::new(
            "bootstrap",
            1,
            ExecutionTarget::new(ExecutionClass::Runtime, "python"),
        );
        spec.goal.push(CapabilityRequirement::present(key(
            CapabilityClass::Runtime,
            "python",
        )));

        let outcome = reconcile(&facts, &policy, &spec);

        assert_eq!(outcome.decision, Decision::InsufficientEvidence);
        assert_eq!(outcome.state, ReconcileState::Blocked);
        assert!(outcome.plan.is_none());
    }

    #[test]
    fn reconcile_returns_converged_when_policy_allows_and_no_drift() {
        let facts = FactSet::from_vec(vec![
            bool_fact(key(CapabilityClass::Runtime, "python"), true, 9500),
            bool_fact(key(CapabilityClass::PackageManager, "pip"), true, 9500),
        ]);

        let mut policy = PolicyInput::new(9000);
        policy.required.push(CapabilityRequirement::present(key(
            CapabilityClass::Runtime,
            "python",
        )));
        policy.required.push(CapabilityRequirement::present(key(
            CapabilityClass::PackageManager,
            "pip",
        )));

        let mut spec = ControlSpec::new(
            "bootstrap",
            1,
            ExecutionTarget::new(ExecutionClass::Runtime, "python"),
        );
        spec.requires = policy.required.clone();
        spec.goal = vec![
            CapabilityRequirement::present(key(CapabilityClass::Runtime, "python")),
            CapabilityRequirement::present(key(CapabilityClass::PackageManager, "pip")),
        ];

        let outcome = reconcile(&facts, &policy, &spec);

        assert_eq!(outcome.decision, Decision::Allow);
        assert_eq!(outcome.state, ReconcileState::Converged);
        assert!(outcome.plan.is_none());
    }

    #[test]
    fn reconcile_returns_planned_when_drift_exists() {
        let facts = FactSet::from_vec(vec![bool_fact(
            key(CapabilityClass::Runtime, "python"),
            true,
            9500,
        )]);

        let mut policy = PolicyInput::new(9000);
        policy.required.push(CapabilityRequirement::present(key(
            CapabilityClass::Runtime,
            "python",
        )));

        let mut spec = ControlSpec::new(
            "bootstrap",
            1,
            ExecutionTarget::new(ExecutionClass::Runtime, "python"),
        );
        spec.requires = policy.required.clone();
        spec.goal = vec![
            CapabilityRequirement::present(key(CapabilityClass::Runtime, "python")),
            CapabilityRequirement::present(key(CapabilityClass::PackageManager, "pip")),
        ];

        let outcome = reconcile(&facts, &policy, &spec);

        assert_eq!(outcome.decision, Decision::Allow);
        assert_eq!(outcome.state, ReconcileState::Planned);
        assert_eq!(outcome.plan.as_ref().map(|plan| plan.steps.len()), Some(1));
        assert!(outcome.planning_error.is_none());
    }

    #[test]
    fn reconcile_generates_absent_effect_when_absent_goal_is_violated() {
        let facts = FactSet::from_vec(vec![
            bool_fact(key(CapabilityClass::Runtime, "python"), true, 9500),
            bool_fact(key(CapabilityClass::PackageManager, "pip"), true, 9500),
        ]);

        let mut policy = PolicyInput::new(9000);
        policy.required.push(CapabilityRequirement::present(key(
            CapabilityClass::Runtime,
            "python",
        )));

        let mut spec = ControlSpec::new(
            "bootstrap",
            1,
            ExecutionTarget::new(ExecutionClass::Runtime, "python"),
        );
        spec.requires = policy.required.clone();
        spec.goal = vec![CapabilityRequirement::absent(key(
            CapabilityClass::PackageManager,
            "pip",
        ))];

        let outcome = reconcile(&facts, &policy, &spec);
        let effect = outcome
            .plan
            .as_ref()
            .and_then(|plan| plan.steps.first())
            .map(|step| step.effect.clone());

        assert_eq!(outcome.decision, Decision::Allow);
        assert_eq!(outcome.state, ReconcileState::Planned);
        assert_eq!(
            effect,
            Some(DesiredEffect::CapabilityAbsent(key(
                CapabilityClass::PackageManager,
                "pip",
            )))
        );
    }

    #[test]
    fn reconcile_treats_unknown_goal_state_as_drift_fail_closed() {
        let facts = FactSet::from_vec(vec![bool_fact(
            key(CapabilityClass::Runtime, "python"),
            true,
            9500,
        )]);

        let mut policy = PolicyInput::new(9000);
        policy.required.push(CapabilityRequirement::present(key(
            CapabilityClass::Runtime,
            "python",
        )));

        let mut spec = ControlSpec::new(
            "bootstrap",
            1,
            ExecutionTarget::new(ExecutionClass::Runtime, "python"),
        );
        spec.requires = policy.required.clone();
        spec.goal = vec![CapabilityRequirement::present(key(
            CapabilityClass::PackageManager,
            "pip",
        ))];

        let outcome = reconcile(&facts, &policy, &spec);
        let effect = outcome
            .plan
            .as_ref()
            .and_then(|plan| plan.steps.first())
            .map(|step| step.effect.clone());

        assert_eq!(outcome.decision, Decision::Allow);
        assert_eq!(outcome.state, ReconcileState::Planned);
        assert_eq!(
            effect,
            Some(DesiredEffect::CapabilityPresent(key(
                CapabilityClass::PackageManager,
                "pip",
            )))
        );
    }
}
