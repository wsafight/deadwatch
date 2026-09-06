use bevy::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageKind {
    Physical,
    Fire,
    Pure,
}

#[derive(Component, Debug, Clone, Copy)]
pub struct Allegiance {
    pub team: u32,
    pub hostile_to: u32,
}
impl Allegiance {
    pub fn can_damage(self, target: Self) -> bool {
        self.team & target.team == 0 && self.hostile_to & target.team != 0
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Defense {
    pub armor: f32,
    pub fire_resistance: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct DamagePacket {
    pub amount: f32,
    pub kind: DamageKind,
    pub critical_chance: f32,
    pub critical_multiplier: f32,
}
#[derive(Debug, Default, Clone, Copy)]
pub struct DamageOutcome {
    pub amount: f32,
    pub critical: bool,
}

impl DamagePacket {
    /// Host supplies a reproducible random sample in [0, 1). Pure damage bypasses mitigation.
    pub fn resolve(self, defense: Defense, roll: f32) -> DamageOutcome {
        if ![
            self.amount,
            self.critical_chance,
            self.critical_multiplier,
            defense.armor,
            defense.fire_resistance,
            roll,
        ]
        .into_iter()
        .all(f32::is_finite)
            || self.amount <= 0.0
            || !(0.0..1.0).contains(&roll)
        {
            return DamageOutcome::default();
        }
        let critical = roll < self.critical_chance.clamp(0.0, 1.0);
        let mitigation = match self.kind {
            DamageKind::Physical => 100.0 / (100.0 + defense.armor.max(0.0)),
            DamageKind::Fire => 1.0 - defense.fire_resistance.clamp(0.0, 1.0),
            DamageKind::Pure => 1.0,
        };
        let amount = f64::from(self.amount)
            * f64::from(mitigation)
            * if critical {
                f64::from(self.critical_multiplier.max(1.0))
            } else {
                1.0
            };
        DamageOutcome {
            amount: amount.min(f64::from(f32::MAX)) as f32,
            critical,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn armor_crit_and_friendly_fire_have_explicit_rules() {
        let packet = DamagePacket {
            amount: 20.0,
            kind: DamageKind::Physical,
            critical_chance: 1.0,
            critical_multiplier: 2.0,
        };
        let hit = packet.resolve(
            Defense {
                armor: 100.0,
                fire_resistance: 0.0,
            },
            0.2,
        );
        assert_eq!(hit.amount, 20.0);
        assert!(hit.critical);
        let team = Allegiance {
            team: 1,
            hostile_to: 2,
        };
        assert!(!team.can_damage(team));
        assert!(team.can_damage(Allegiance {
            team: 2,
            hostile_to: 1
        }));
    }
}
