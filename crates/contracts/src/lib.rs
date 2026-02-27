#![no_std]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvidenceSource {
    Probe,
    UserInput,
    Cache,
    RemoteAgent,
    StaticPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvidenceMeta {
    pub confidence_bp: u16,
    pub source: EvidenceSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CapabilityClass {
    Runtime,
    PackageManager,
    Shell,
    Privilege,
    Network,
    Storage,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CapabilityKey {
    pub class: CapabilityClass,
    pub name: String,
}

impl CapabilityKey {
    pub fn new(class: CapabilityClass, name: impl Into<String>) -> Self {
        Self {
            class,
            name: name.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RequiredState {
    Present,
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CapabilityRequirement {
    pub key: CapabilityKey,
    pub state: RequiredState,
}

impl CapabilityRequirement {
    pub fn present(key: CapabilityKey) -> Self {
        Self {
            key,
            state: RequiredState::Present,
        }
    }

    pub fn absent(key: CapabilityKey) -> Self {
        Self {
            key,
            state: RequiredState::Absent,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum FactValue {
    Present,
    Absent,
    Bool(bool),
    Integer(i64),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub key: CapabilityKey,
    pub value: FactValue,
    pub meta: EvidenceMeta,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FactSet {
    pub facts: Vec<Fact>,
}

impl FactSet {
    pub fn new() -> Self {
        Self { facts: Vec::new() }
    }

    pub fn from_vec(facts: Vec<Fact>) -> Self {
        let mut set = Self::new();
        for fact in facts {
            set.push(fact);
        }
        set
    }

    pub fn push(&mut self, fact: Fact) {
        if let Some(index) = self
            .facts
            .iter()
            .position(|existing| existing.key == fact.key)
        {
            if should_replace(&self.facts[index], &fact) {
                self.facts[index] = fact;
            }
            return;
        }
        self.facts.push(fact);
    }

    pub fn find(&self, key: &CapabilityKey) -> Option<&Fact> {
        self.facts.iter().find(|fact| &fact.key == key)
    }

    pub fn known_presence(&self, key: &CapabilityKey, min_confidence_bp: u16) -> Option<bool> {
        let fact = self.find(key)?;
        if fact.meta.confidence_bp < min_confidence_bp {
            return None;
        }

        match fact.value {
            FactValue::Present => Some(true),
            FactValue::Absent => Some(false),
            FactValue::Bool(value) => Some(value),
            FactValue::Integer(_) | FactValue::Text(_) => None,
        }
    }

    pub fn check_requirement(
        &self,
        requirement: &CapabilityRequirement,
        min_confidence_bp: u16,
    ) -> Option<bool> {
        let known = self.known_presence(&requirement.key, min_confidence_bp)?;
        Some(match requirement.state {
            RequiredState::Present => known,
            RequiredState::Absent => !known,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny,
    RequireApproval,
    InsufficientEvidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExecutionClass {
    Runtime,
}

impl ExecutionClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Runtime => "runtime",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ExecutionTarget {
    pub class: ExecutionClass,
    pub identifier: String,
}

impl ExecutionTarget {
    pub fn new(class: ExecutionClass, identifier: impl Into<String>) -> Self {
        Self {
            class,
            identifier: identifier.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlSpec {
    pub name: String,
    pub version: u32,
    pub target: ExecutionTarget,
    pub requires: Vec<CapabilityRequirement>,
    pub goal: Vec<CapabilityRequirement>,
}

impl ControlSpec {
    pub fn new(name: impl Into<String>, version: u32, target: ExecutionTarget) -> Self {
        Self {
            name: name.into(),
            version,
            target,
            requires: Vec::new(),
            goal: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum DesiredEffect {
    CapabilityPresent(CapabilityKey),
    CapabilityAbsent(CapabilityKey),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanStep {
    pub id: u32,
    pub target: ExecutionTarget,
    pub requires: Vec<CapabilityRequirement>,
    pub effect: DesiredEffect,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub name: String,
    pub version: u32,
    pub steps: Vec<PlanStep>,
}

impl Plan {
    pub fn new(name: impl Into<String>, version: u32) -> Self {
        Self {
            name: name.into(),
            version,
            steps: Vec::new(),
        }
    }

    pub fn push_step(&mut self, step: PlanStep) {
        self.steps.push(step);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepStatus {
    Succeeded,
    Failed,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepReport {
    pub step_id: u32,
    pub status: StepStatus,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionStatus {
    Succeeded,
    Failed,
    Partial,
    Blocked(Decision),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionReport {
    pub status: ExecutionStatus,
    pub steps: Vec<StepReport>,
}

fn should_replace(existing: &Fact, candidate: &Fact) -> bool {
    match candidate
        .meta
        .confidence_bp
        .cmp(&existing.meta.confidence_bp)
    {
        Ordering::Greater => return true,
        Ordering::Less => return false,
        Ordering::Equal => {}
    }

    match evidence_source_rank(candidate.meta.source)
        .cmp(&evidence_source_rank(existing.meta.source))
    {
        Ordering::Greater => return true,
        Ordering::Less => return false,
        Ordering::Equal => {}
    }

    candidate.value > existing.value
}

const fn evidence_source_rank(source: EvidenceSource) -> u8 {
    match source {
        EvidenceSource::Probe => 5,
        EvidenceSource::RemoteAgent => 4,
        EvidenceSource::StaticPolicy => 3,
        EvidenceSource::Cache => 2,
        EvidenceSource::UserInput => 1,
    }
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn key(name: &str) -> CapabilityKey {
        CapabilityKey::new(CapabilityClass::Runtime, name)
    }

    fn fact_with(
        key: CapabilityKey,
        value: FactValue,
        confidence_bp: u16,
        source: EvidenceSource,
    ) -> Fact {
        Fact {
            key,
            value,
            meta: EvidenceMeta {
                confidence_bp,
                source,
            },
        }
    }

    #[test]
    fn keeps_single_canonical_fact_per_key() {
        let key = key("python");
        let weaker = fact_with(key.clone(), FactValue::Present, 8000, EvidenceSource::Probe);
        let stronger = fact_with(key.clone(), FactValue::Absent, 9000, EvidenceSource::Probe);

        let set = FactSet::from_vec(vec![weaker, stronger]);
        assert_eq!(set.facts.len(), 1);
        assert_eq!(
            set.find(&key).map(|fact| &fact.value),
            Some(&FactValue::Absent)
        );
    }

    #[test]
    fn tie_breaker_is_deterministic_via_source_rank_and_value() {
        let key = key("python");
        let cache = fact_with(key.clone(), FactValue::Present, 9000, EvidenceSource::Cache);
        let probe = fact_with(key.clone(), FactValue::Absent, 9000, EvidenceSource::Probe);

        let set = FactSet::from_vec(vec![cache, probe]);
        assert_eq!(set.facts.len(), 1);
        assert_eq!(
            set.find(&key).map(|fact| &fact.value),
            Some(&FactValue::Absent)
        );
    }
}
