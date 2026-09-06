use crate::game::{Arsenal, PlayerBuild, UpgradeKind, WeaponCatalog};
#[cfg(test)]
mod tests;

pub(super) fn title(choice: &UpgradeKind, build: &PlayerBuild, catalog: &WeaponCatalog) -> String {
    match choice {
        UpgradeKind::Passive(id) => build.catalog().upgrade(id.as_str()).map(|u| u.name.clone()),
        UpgradeKind::Weapon(id) => catalog.find(id.as_str()).map(|(_, w)| w.name.clone()),
    }
    .unwrap_or_default()
}
pub(super) fn effect(
    choice: &UpgradeKind,
    build: &PlayerBuild,
    catalog: &WeaponCatalog,
    arsenal: &Arsenal,
) -> String {
    match choice {
        UpgradeKind::Passive(id) => {
            if let Some(skill) = build.skills.skills.iter().find(|s| s.id == *id) {
                let next = (build.rank(id.as_str()) + 1).min(skill.levels.len() as u32);
                let level = skill.levels[next as usize - 1];
                let stats = match level.effect {
                    survivors_gameplay::skills::SkillEffect::Lightning {
                        damage, targets, ..
                    } => format!("DMG {damage:.0}   TARGETS {targets}"),
                    survivors_gameplay::skills::SkillEffect::Frost {
                        damage, duration, ..
                    } => format!("DMG {damage:.0}\n40% SLOW {duration:.1}s"),
                    survivors_gameplay::skills::SkillEffect::Meteor { damage, burn, .. } => {
                        format!("DMG {damage:.0}\nBURN {burn:.1}s")
                    }
                    survivors_gameplay::skills::SkillEffect::Barrier { capacity } => {
                        format!("SHIELD {capacity:.0} HP")
                    }
                    survivors_gameplay::skills::SkillEffect::Composed {
                        targeting,
                        payload,
                        ..
                    } => composed_stats(targeting, payload),
                };
                return format!(
                    "LEVEL {next} / {}\n{stats}\nCOOLDOWN {:.1}s",
                    skill.levels.len(),
                    (level.cooldown * build.stat("cooldown")).clamp(0.25, 60.0)
                );
            }
            build
                .catalog()
                .upgrade(id.as_str())
                .map(|u| u.description.clone())
                .unwrap_or_default()
        }
        UpgradeKind::Weapon(id) => {
            let Some((_, weapon)) = catalog.find(id.as_str()) else {
                return String::new();
            };
            let current = arsenal.level(weapon);
            let next = (current + 1).min(weapon.levels.len() as u32);
            let Some(stats) = weapon.levels.get(next.saturating_sub(1) as usize) else {
                return String::new();
            };
            let action = if current == 0 {
                "UNLOCK".into()
            } else {
                format!("LEVEL {next}")
            };
            format!(
                "{action}\nDMG {:.0}   COUNT {}\nCOOLDOWN {:.2}s{}",
                stats.damage,
                stats.count,
                stats.cooldown,
                weapon
                    .evolution
                    .as_ref()
                    .map_or_else(String::new, |e| format!("\nMAX + {} {}", e.passive, e.rank))
            )
        }
    }
}

fn composed_stats(
    targeting: survivors_gameplay::skills::SkillTargeting,
    payload: survivors_gameplay::skills::SkillPayload,
) -> String {
    use survivors_gameplay::skills::{SkillDamage, SkillStatus};
    let kind = match payload.damage_kind {
        SkillDamage::Physical => "PHYSICAL",
        SkillDamage::Fire => "FIRE",
        SkillDamage::Pure => "PURE",
    };
    let status = match payload.status {
        Some(SkillStatus::Burning) => format!("BURN {:.1}s", payload.duration),
        Some(SkillStatus::Chilled) => format!("40% SLOW {:.1}s", payload.duration),
        None => format!("TARGETS {}", targeting.maximum_targets()),
    };
    format!("{kind} {:.0}\n{status}", payload.damage)
}
