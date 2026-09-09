use crate::game::profile::Language;
use crate::game::{Arsenal, PlayerBuild, UpgradeKind, WeaponCatalog};
use crate::ui::names::{item_description, item_name};
#[cfg(test)]
mod tests;

pub(super) fn title(
    choice: &UpgradeKind,
    build: &PlayerBuild,
    catalog: &WeaponCatalog,
    language: Language,
) -> String {
    match choice {
        UpgradeKind::Passive(id) => {
            let fallback = build
                .catalog()
                .upgrade(id.as_str())
                .map(|u| u.name.as_str())
                .unwrap_or("");
            item_name(language, id.as_str(), fallback)
        }
        UpgradeKind::Weapon(id) => {
            let fallback = catalog
                .find(id.as_str())
                .map(|(_, w)| w.name.as_str())
                .unwrap_or("");
            item_name(language, id.as_str(), fallback)
        }
        UpgradeKind::Augment { id, .. } => {
            item_name(language, id.as_str(), &id.as_str().to_ascii_uppercase())
        }
    }
}
pub(super) fn effect(
    choice: &UpgradeKind,
    build: &PlayerBuild,
    catalog: &WeaponCatalog,
    arsenal: &Arsenal,
    language: Language,
) -> String {
    match choice {
        UpgradeKind::Passive(id) => {
            if let Some(skill) = build.skills.skills.iter().find(|s| s.id == *id) {
                let next = (build.rank(id.as_str()) + 1).min(skill.levels.len() as u32);
                let level = skill.levels[next as usize - 1];
                let stats = match level.effect {
                    survivors_gameplay::skills::SkillEffect::Lightning {
                        damage, targets, ..
                    } => format!(
                        "{} {damage:.0}   {} {targets}",
                        term(language, "DMG", "伤害"),
                        term(language, "TARGETS", "目标")
                    ),
                    survivors_gameplay::skills::SkillEffect::Frost {
                        damage, duration, ..
                    } => format!(
                        "{} {damage:.0}\n40% {} {duration:.1}s",
                        term(language, "DMG", "伤害"),
                        term(language, "SLOW", "减速")
                    ),
                    survivors_gameplay::skills::SkillEffect::Meteor { damage, burn, .. } => {
                        format!(
                            "{} {damage:.0}\n{} {burn:.1}s",
                            term(language, "DMG", "伤害"),
                            term(language, "BURN", "灼烧")
                        )
                    }
                    survivors_gameplay::skills::SkillEffect::Barrier { capacity } => {
                        format!("{} {capacity:.0}", term(language, "SHIELD", "护盾"))
                    }
                    survivors_gameplay::skills::SkillEffect::Composed {
                        targeting,
                        payload,
                        ..
                    } => composed_stats(targeting, payload, language),
                };
                return format!(
                    "{} {next} / {}\n{stats}\n{} {:.1}s",
                    term(language, "LEVEL", "等级"),
                    skill.levels.len(),
                    term(language, "COOLDOWN", "冷却"),
                    (level.cooldown * build.stat("cooldown")).clamp(0.25, 60.0)
                );
            }
            let fallback = build
                .catalog()
                .upgrade(id.as_str())
                .map(|u| u.description.as_str())
                .unwrap_or("");
            item_description(language, id.as_str(), fallback)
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
                term(language, "UNLOCK", "解锁").into()
            } else {
                format!("{} {next}", term(language, "LEVEL", "等级"))
            };
            format!(
                "{action}\n{} {:.0}   {} {}\n{} {:.2}s{}",
                term(language, "DMG", "伤害"),
                stats.damage,
                term(language, "COUNT", "数量"),
                stats.count,
                term(language, "COOLDOWN", "冷却"),
                stats.cooldown,
                weapon.evolution.as_ref().map_or_else(String::new, |e| {
                    format!(
                        "\n{} + {} {}",
                        term(language, "MAX", "满级"),
                        item_name(language, e.passive.as_str(), e.passive.as_str()),
                        e.rank
                    )
                })
            )
        }
        UpgradeKind::Augment { skill, id } => format!(
            "{} → {}",
            item_name(language, id.as_str(), id.as_str()),
            item_name(language, skill.as_str(), skill.as_str())
        ),
    }
}

fn composed_stats(
    targeting: survivors_gameplay::skills::SkillTargeting,
    payload: survivors_gameplay::skills::SkillPayload,
    language: Language,
) -> String {
    use survivors_gameplay::skills::{SkillDamage, SkillStatus};
    let kind = match payload.damage_kind {
        SkillDamage::Physical => term(language, "PHYSICAL", "物理"),
        SkillDamage::Fire => term(language, "FIRE", "火焰"),
        SkillDamage::Pure => term(language, "PURE", "真实"),
    };
    let status = match payload.status {
        Some(SkillStatus::Burning) => {
            format!(
                "{} {:.1}s",
                term(language, "BURN", "灼烧"),
                payload.duration
            )
        }
        Some(SkillStatus::Chilled) => format!(
            "40% {} {:.1}s",
            term(language, "SLOW", "减速"),
            payload.duration
        ),
        Some(SkillStatus::Shocked) => term(language, "SHOCKED", "感电").into(),
        Some(SkillStatus::Marked) => term(language, "MARKED", "标记").into(),
        Some(SkillStatus::Fragile) => term(language, "FRAGILE", "脆弱").into(),
        None => format!(
            "{} {}",
            term(language, "TARGETS", "目标"),
            targeting.maximum_targets()
        ),
    };
    format!("{kind} {:.0}\n{status}", payload.damage)
}

fn term<'a>(language: Language, english: &'a str, chinese: &'a str) -> &'a str {
    match language {
        Language::English => english,
        Language::Chinese => chinese,
    }
}
