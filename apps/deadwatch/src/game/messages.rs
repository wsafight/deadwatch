#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum DamageSource {
    EnemyContact,
    Weapon {
        index: usize,
        orbital: bool,
    },
    Burning,
    Ability,
    Skill {
        skill: usize,
        duration_ms: u32,
        damage_kind: survivors_gameplay::skills::SkillDamage,
        status: Option<survivors_gameplay::skills::SkillStatus>,
    },
}

pub type DamageMessage = survivors_core::DamageRequest<DamageSource>;
pub type DamageApplied = survivors_core::DamageApplied<DamageSource>;
