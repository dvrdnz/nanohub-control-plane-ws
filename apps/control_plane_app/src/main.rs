use nh_contracts::{
    CapabilityClass, CapabilityKey, CapabilityRequirement, ControlSpec, ExecutionClass,
    ExecutionTarget, FactSet,
};
use nh_evidence_core::EvidenceGate;
use nh_executor_core::{RuntimeExecutor, execute_plan};
use nh_policy_core::PolicyInput;
use nh_reconcile_core::{ReconcileState, evaluate, reconcile};
use nh_runtime_posix::PosixRuntime;
use nh_runtime_python::PythonRuntime;
use nh_runtime_shell::ShellRuntime;

fn main() {
    let facts = FactSet::new();
    let gate = EvidenceGate::strict();

    let mut policy_input = PolicyInput::new(gate.min_confidence_bp);
    policy_input
        .required
        .push(CapabilityRequirement::present(CapabilityKey::new(
            CapabilityClass::Runtime,
            "python",
        )));
    policy_input
        .required
        .push(CapabilityRequirement::present(CapabilityKey::new(
            CapabilityClass::PackageManager,
            "pip",
        )));
    policy_input
        .required
        .push(CapabilityRequirement::present(CapabilityKey::new(
            CapabilityClass::Shell,
            "posix",
        )));

    let mut spec = ControlSpec::new(
        "runtime-bootstrap",
        1,
        ExecutionTarget::new(ExecutionClass::Runtime, "python"),
    );
    spec.requires = policy_input.required.clone();
    spec.goal = vec![
        CapabilityRequirement::present(CapabilityKey::new(CapabilityClass::Runtime, "python")),
        CapabilityRequirement::present(CapabilityKey::new(CapabilityClass::PackageManager, "pip")),
    ];

    let outcome = reconcile(&facts, &policy_input, &spec);
    println!("decision={:?}", outcome.decision);

    if outcome.state != ReconcileState::Planned {
        if let Some(error) = outcome.planning_error {
            println!("planning error: {error:?}");
        }
        println!("reconcile blocked orchestration: {:?}", outcome.state);
        return;
    }

    let plan = match outcome.plan {
        Some(plan) => plan,
        None => {
            println!("reconcile did not return a plan");
            return;
        }
    };

    println!(
        "plan={} version={} steps={}",
        plan.name,
        plan.version,
        plan.steps.len()
    );

    let python_runtime = PythonRuntime;
    let shell_runtime = ShellRuntime;
    let posix_runtime = PosixRuntime;

    let executors: [&dyn RuntimeExecutor; 3] = [&python_runtime, &shell_runtime, &posix_runtime];
    let report = execute_plan(&plan, &executors);
    let reconcile_state = evaluate(&report);

    println!("execution_status={:?}", report.status);
    println!("reconcile_state={reconcile_state:?}");
}
