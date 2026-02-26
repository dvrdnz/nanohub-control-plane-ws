#![no_std]

extern crate alloc;

use alloc::vec::Vec;
use nh_contracts::{CapabilityRequirement, Decision, FactSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyInput {
    pub min_confidence_bp: u16,
    pub required: Vec<CapabilityRequirement>,
    pub approval_gate: Option<CapabilityRequirement>,
}

impl PolicyInput {
    pub fn new(min_confidence_bp: u16) -> Self {
        Self {
            min_confidence_bp,
            required: Vec::new(),
            approval_gate: None,
        }
    }
}

pub fn decide(facts: &FactSet, input: &PolicyInput) -> Decision {
    for requirement in &input.required {
        match facts.check_requirement(requirement, input.min_confidence_bp) {
            Some(true) => {}
            Some(false) => return Decision::Deny,
            None => return Decision::InsufficientEvidence,
        }
    }

    match &input.approval_gate {
        None => Decision::Allow,
        Some(requirement) => match facts.check_requirement(requirement, input.min_confidence_bp) {
            Some(true) => Decision::Allow,
            Some(false) => Decision::RequireApproval,
            None => Decision::InsufficientEvidence,
        },
    }
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;
    use nh_contracts::{
        CapabilityClass, CapabilityKey, EvidenceMeta, EvidenceSource, Fact, FactValue,
        RequiredState,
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
    fn returns_insufficient_evidence_when_required_fact_missing() {
        let mut facts = FactSet::new();
        facts.push(bool_fact(
            key(CapabilityClass::Runtime, "python"),
            true,
            9500,
        ));

        let mut input = PolicyInput::new(9000);
        input.required.push(CapabilityRequirement::present(key(
            CapabilityClass::Runtime,
            "python",
        )));
        input.required.push(CapabilityRequirement::present(key(
            CapabilityClass::PackageManager,
            "pip",
        )));

        assert_eq!(decide(&facts, &input), Decision::InsufficientEvidence);
    }

    #[test]
    fn returns_deny_when_required_fact_is_known_absent() {
        let mut facts = FactSet::new();
        facts.push(bool_fact(
            key(CapabilityClass::Runtime, "python"),
            true,
            9500,
        ));
        facts.push(bool_fact(
            key(CapabilityClass::PackageManager, "pip"),
            false,
            9500,
        ));

        let mut input = PolicyInput::new(9000);
        input.required.push(CapabilityRequirement::present(key(
            CapabilityClass::Runtime,
            "python",
        )));
        input.required.push(CapabilityRequirement::present(key(
            CapabilityClass::PackageManager,
            "pip",
        )));

        assert_eq!(decide(&facts, &input), Decision::Deny);
    }

    #[test]
    fn returns_require_approval_when_gate_is_false() {
        let mut facts = FactSet::new();
        facts.push(bool_fact(
            key(CapabilityClass::Runtime, "python"),
            true,
            9500,
        ));
        facts.push(bool_fact(
            key(CapabilityClass::PackageManager, "pip"),
            true,
            9500,
        ));
        facts.push(bool_fact(
            key(CapabilityClass::Privilege, "root"),
            false,
            9500,
        ));

        let mut input = PolicyInput::new(9000);
        input.required.push(CapabilityRequirement::present(key(
            CapabilityClass::Runtime,
            "python",
        )));
        input.required.push(CapabilityRequirement::present(key(
            CapabilityClass::PackageManager,
            "pip",
        )));
        input.approval_gate = Some(CapabilityRequirement {
            key: key(CapabilityClass::Privilege, "root"),
            state: RequiredState::Present,
        });

        assert_eq!(decide(&facts, &input), Decision::RequireApproval);
    }

    #[test]
    fn returns_allow_when_all_requirements_are_known_true() {
        let mut facts = FactSet::new();
        facts.push(bool_fact(
            key(CapabilityClass::Runtime, "python"),
            true,
            9500,
        ));
        facts.push(bool_fact(
            key(CapabilityClass::PackageManager, "pip"),
            true,
            9500,
        ));

        let mut input = PolicyInput::new(9000);
        input.required.push(CapabilityRequirement::present(key(
            CapabilityClass::Runtime,
            "python",
        )));
        input.required.push(CapabilityRequirement::present(key(
            CapabilityClass::PackageManager,
            "pip",
        )));

        assert_eq!(decide(&facts, &input), Decision::Allow);
    }
}
