use nh_contracts::{
    ExecutionReport, ExecutionStatus, ExecutionTarget, Plan, PlanStep, StepReport, StepStatus,
};

pub trait RuntimeExecutor {
    fn can_execute(&self, target: &ExecutionTarget) -> bool;
    fn execute(&self, step: &PlanStep) -> StepReport;
}

pub fn execute_plan(plan: &Plan, executors: &[&dyn RuntimeExecutor]) -> ExecutionReport {
    let mut reports = Vec::with_capacity(plan.steps.len());
    let mut any_failed = false;
    let mut any_succeeded = false;

    for step in &plan.steps {
        let maybe_executor = executors
            .iter()
            .copied()
            .find(|executor| executor.can_execute(&step.target));

        let report = if let Some(executor) = maybe_executor {
            executor.execute(step)
        } else {
            StepReport {
                step_id: step.id,
                status: StepStatus::Failed,
                message: format!(
                    "no runtime executor for target class='{}' identifier='{}'",
                    step.target.class.as_str(),
                    step.target.identifier
                ),
            }
        };

        match report.status {
            StepStatus::Succeeded => any_succeeded = true,
            StepStatus::Failed => any_failed = true,
            StepStatus::Skipped => {}
        }

        reports.push(report);
    }

    let status = if any_failed && any_succeeded {
        ExecutionStatus::Partial
    } else if any_failed {
        ExecutionStatus::Failed
    } else {
        ExecutionStatus::Succeeded
    };

    ExecutionReport {
        status,
        steps: reports,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nh_contracts::{CapabilityClass, CapabilityKey, DesiredEffect, ExecutionClass, PlanStep};

    struct DummyRuntime;

    impl RuntimeExecutor for DummyRuntime {
        fn can_execute(&self, target: &ExecutionTarget) -> bool {
            target.class == ExecutionClass::Runtime && target.identifier == "python"
        }

        fn execute(&self, step: &PlanStep) -> StepReport {
            StepReport {
                step_id: step.id,
                status: StepStatus::Succeeded,
                message: String::from("ok"),
            }
        }
    }

    #[test]
    fn marks_execution_failed_when_runtime_is_missing() {
        let mut plan = Plan::new("t", 1);
        plan.push_step(PlanStep {
            id: 1,
            target: ExecutionTarget::new(ExecutionClass::Runtime, "shell"),
            requires: vec![],
            effect: DesiredEffect::CapabilityPresent(CapabilityKey::new(
                CapabilityClass::Shell,
                "posix",
            )),
            rationale: String::from("test"),
        });

        let runtime = DummyRuntime;
        let report = execute_plan(&plan, &[&runtime]);

        assert_eq!(report.status, ExecutionStatus::Failed);
        assert_eq!(report.steps.len(), 1);
        assert_eq!(report.steps[0].status, StepStatus::Failed);
    }
}
