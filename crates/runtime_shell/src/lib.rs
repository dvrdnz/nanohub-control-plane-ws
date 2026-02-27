use nh_contracts::{
    DesiredEffect, ExecutionClass, ExecutionTarget, PlanStep, StepReport, StepStatus,
};
use nh_executor_core::RuntimeExecutor;

#[derive(Debug, Default)]
pub struct ShellRuntime;

impl RuntimeExecutor for ShellRuntime {
    fn can_execute(&self, target: &ExecutionTarget) -> bool {
        target.class == ExecutionClass::Runtime && target.identifier == "shell"
    }

    fn execute(&self, step: &PlanStep) -> StepReport {
        let message = match &step.effect {
            DesiredEffect::CapabilityPresent(key) => {
                format!(
                    "shell runtime ensured capability {:?}:{} present (stub)",
                    key.class, key.name
                )
            }
            DesiredEffect::CapabilityAbsent(key) => {
                format!(
                    "shell runtime ensured capability {:?}:{} absent (stub)",
                    key.class, key.name
                )
            }
        };

        StepReport {
            step_id: step.id,
            status: StepStatus::Succeeded,
            message,
        }
    }
}
