#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum DamageSource {
    EnemyContact,
    Weapon { index: usize, orbital: bool },
    Burning,
    Ability,
}

pub type DamageMessage = survivors_core::DamageRequest<DamageSource>;
pub type DamageApplied = survivors_core::DamageApplied<DamageSource>;
