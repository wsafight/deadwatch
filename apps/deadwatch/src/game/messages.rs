use bevy::prelude::*;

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

#[derive(Message, Debug, Clone, Copy)]
pub enum EnemySkillEvent {
    RangedCast { origin: Vec2, dir: Vec2 },
    HunterLunge { origin: Vec2, dir: Vec2 },
    BruteSlam { origin: Vec2, radius: f32 },
    ExploderDetonate { origin: Vec2, radius: f32 },
    VolatileNova { origin: Vec2, radius: f32 },
    BossChargeStart { origin: Vec2, dir: Vec2 },
    BossBarrage { origin: Vec2, spiral: bool },
    BossSummon { pos: Vec2 },
}
