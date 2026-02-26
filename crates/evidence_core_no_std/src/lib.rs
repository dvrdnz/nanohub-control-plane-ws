#![no_std]

use nh_contracts::{CapabilityKey, FactSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Knowledge {
    KnownPresent,
    KnownAbsent,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvidenceGate {
    pub min_confidence_bp: u16,
}

impl EvidenceGate {
    pub const fn strict() -> Self {
        Self {
            min_confidence_bp: 9000,
        }
    }

    pub const fn with_min_confidence(min_confidence_bp: u16) -> Self {
        Self { min_confidence_bp }
    }

    pub fn classify_presence(&self, facts: &FactSet, key: &CapabilityKey) -> Knowledge {
        match facts.known_presence(key, self.min_confidence_bp) {
            Some(true) => Knowledge::KnownPresent,
            Some(false) => Knowledge::KnownAbsent,
            None => Knowledge::Unknown,
        }
    }

    pub fn requirements_known_present(&self, facts: &FactSet, keys: &[CapabilityKey]) -> bool {
        keys.iter()
            .all(|key| matches!(self.classify_presence(facts, key), Knowledge::KnownPresent))
    }
}
