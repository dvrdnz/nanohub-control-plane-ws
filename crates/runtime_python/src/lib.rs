use nh_contracts::{
    DesiredEffect, ExecutionClass, ExecutionTarget, PlanStep, StepReport, StepStatus,
};
use nh_executor_core::RuntimeExecutor;

#[derive(Debug, Default)]
pub struct PythonRuntime;

impl RuntimeExecutor for PythonRuntime {
    fn can_execute(&self, target: &ExecutionTarget) -> bool {
        target.class == ExecutionClass::Runtime && target.identifier == "python"
    }

    fn execute(&self, step: &PlanStep) -> StepReport {
        let message = match &step.effect {
            DesiredEffect::CapabilityPresent(key) => {
                format!(
                    "python runtime ensured capability {:?}:{} present (stub)",
                    key.class, key.name
                )
            }
            DesiredEffect::CapabilityAbsent(key) => {
                format!(
                    "python runtime ensured capability {:?}:{} absent (stub)",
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
