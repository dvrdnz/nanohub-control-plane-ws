#![no_std]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use nh_contracts::{
    CapabilityClass, CapabilityKey, CapabilityRequirement, ControlSpec, DesiredEffect,
    ExecutionClass, ExecutionTarget, Plan, PlanStep,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanningError {
    EmptyEffects,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanMetadata {
    pub name: String,
    pub version: u32,
    pub target: ExecutionTarget,
    pub requires: Vec<CapabilityRequirement>,
}

impl PlanMetadata {
    pub fn from_spec(spec: &ControlSpec) -> Self {
        Self {
            name: spec.name.clone(),
            version: spec.version,
            target: spec.target.clone(),
            requires: spec.requires.clone(),
        }
    }

    fn canonicalized(mut self) -> Self {
        self.requires.sort();
        self.requires.dedup();
        self
    }
}

pub fn build_plan(
    metadata: &PlanMetadata,
    effects: &[DesiredEffect],
) -> Result<Plan, PlanningError> {
    let metadata = metadata.clone().canonicalized();
    let mut canonical_effects = effects.to_vec();
    canonical_effects.sort();
    canonical_effects.dedup();

    if canonical_effects.is_empty() {
        return Err(PlanningError::EmptyEffects);
    }

    let mut plan = Plan::new(metadata.name.clone(), metadata.version);
    let mut used_ids = Vec::<u32>::new();

    for effect in canonical_effects {
        let id = next_step_id(&metadata, &effect, &used_ids);
        used_ids.push(id);
        plan.push_step(PlanStep {
            id,
            target: metadata.target.clone(),
            requires: metadata.requires.clone(),
            effect,
            rationale: alloc::string::String::from("Deterministic capability convergence step."),
        });
    }

    Ok(plan)
}

const FNV_OFFSET: u32 = 0x811c9dc5;
const FNV_PRIME: u32 = 0x01000193;

fn next_step_id(metadata: &PlanMetadata, effect: &DesiredEffect, used_ids: &[u32]) -> u32 {
    let mut id = deterministic_step_id(metadata, effect);
    if id == 0 {
        id = 1;
    }

    while used_ids.contains(&id) {
        id = id.wrapping_add(1);
        if id == 0 {
            id = 1;
        }
    }

    id
}

fn deterministic_step_id(metadata: &PlanMetadata, effect: &DesiredEffect) -> u32 {
    let mut hash = FNV_OFFSET;
    hash = mix_bytes(hash, metadata.name.as_bytes());
    hash = mix_u32(hash, metadata.version);
    hash = mix_byte(hash, execution_class_code(metadata.target.class));
    hash = mix_bytes(hash, metadata.target.identifier.as_bytes());
    for requirement in &metadata.requires {
        hash = mix_capability_requirement(hash, requirement);
    }
    hash = mix_effect(hash, effect);
    hash
}

fn mix_effect(mut hash: u32, effect: &DesiredEffect) -> u32 {
    match effect {
        DesiredEffect::CapabilityPresent(key) => {
            hash = mix_byte(hash, 1);
            mix_capability_key(hash, key)
        }
        DesiredEffect::CapabilityAbsent(key) => {
            hash = mix_byte(hash, 2);
            mix_capability_key(hash, key)
        }
    }
}

fn mix_capability_requirement(mut hash: u32, requirement: &CapabilityRequirement) -> u32 {
    hash = mix_byte(
        hash,
        match requirement.state {
            nh_contracts::RequiredState::Present => 1,
            nh_contracts::RequiredState::Absent => 2,
        },
    );
    mix_capability_key(hash, &requirement.key)
}

fn mix_capability_key(mut hash: u32, key: &CapabilityKey) -> u32 {
    hash = mix_byte(hash, capability_class_code(key.class));
    mix_bytes(hash, key.name.as_bytes())
}

const fn capability_class_code(class: CapabilityClass) -> u8 {
    match class {
        CapabilityClass::Runtime => 1,
        CapabilityClass::PackageManager => 2,
        CapabilityClass::Shell => 3,
        CapabilityClass::Privilege => 4,
        CapabilityClass::Network => 5,
        CapabilityClass::Storage => 6,
        CapabilityClass::Custom => 7,
    }
}

const fn execution_class_code(class: ExecutionClass) -> u8 {
    match class {
        ExecutionClass::Runtime => 1,
    }
}

fn mix_u32(mut hash: u32, value: u32) -> u32 {
    for byte in value.to_le_bytes() {
        hash = mix_byte(hash, byte);
    }
    hash
}

fn mix_bytes(mut hash: u32, bytes: &[u8]) -> u32 {
    for byte in bytes {
        hash = mix_byte(hash, *byte);
    }
    hash
}

const fn mix_byte(hash: u32, byte: u8) -> u32 {
    hash.wrapping_mul(FNV_PRIME).wrapping_add(byte as u32)
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use nh_contracts::{
        CapabilityClass, CapabilityRequirement, DesiredEffect, ExecutionClass, ExecutionTarget,
    };

    fn key(class: CapabilityClass, name: &str) -> CapabilityKey {
        CapabilityKey::new(class, name)
    }

    fn metadata() -> PlanMetadata {
        PlanMetadata {
            name: String::from("runtime-bootstrap"),
            version: 1,
            target: ExecutionTarget::new(ExecutionClass::Runtime, "python"),
            requires: vec![
                CapabilityRequirement::present(key(CapabilityClass::Shell, "posix")),
                CapabilityRequirement::present(key(CapabilityClass::Shell, "posix")),
            ],
        }
    }

    #[test]
    fn returns_empty_effects_when_diff_is_empty() {
        let metadata = metadata();
        let error = build_plan(&metadata, &[]).expect_err("empty diff must fail");
        assert_eq!(error, PlanningError::EmptyEffects);
    }

    #[test]
    fn planner_is_deterministic_via_sort_and_dedup() {
        let metadata = metadata();
        let effects = vec![
            DesiredEffect::CapabilityPresent(key(CapabilityClass::Runtime, "python")),
            DesiredEffect::CapabilityPresent(key(CapabilityClass::PackageManager, "pip")),
            DesiredEffect::CapabilityPresent(key(CapabilityClass::Runtime, "python")),
        ];

        let plan = build_plan(&metadata, &effects).expect("plan should succeed");
        let plan_again = build_plan(&metadata, &effects).expect("plan should succeed");

        assert_eq!(plan.steps.len(), 2);
        assert_eq!(plan.version, 1);
        assert_eq!(
            plan.steps
                .iter()
                .map(|step| step.id)
                .collect::<alloc::vec::Vec<_>>(),
            plan_again
                .steps
                .iter()
                .map(|step| step.id)
                .collect::<alloc::vec::Vec<_>>()
        );

        let effects = plan
            .steps
            .iter()
            .map(|step| &step.effect)
            .collect::<alloc::vec::Vec<_>>();

        assert_eq!(
            effects,
            vec![
                &DesiredEffect::CapabilityPresent(key(CapabilityClass::Runtime, "python")),
                &DesiredEffect::CapabilityPresent(key(CapabilityClass::PackageManager, "pip")),
            ]
        );
        assert_eq!(plan.steps[0].requires.len(), 1);
    }
}
