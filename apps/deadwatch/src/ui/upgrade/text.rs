use crate::game::framework::FrameworkConfig;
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
            let is_skill = build.skills.skills.iter().any(|s| s.id == *id);
            let tag = match (language, is_skill) {
                (Language::Chinese, true) => "【技能】",
                (Language::Chinese, false) => "【被动】",
                (Language::English, true) => "[SKILL] ",
                (Language::English, false) => "[PASSIVE] ",
            };
            format!("{tag}{}", item_name(language, id.as_str(), fallback))
        }
        UpgradeKind::Weapon(id) => {
            let fallback = catalog
                .find(id.as_str())
                .map(|(_, w)| w.name.as_str())
                .unwrap_or("");
            let tag = match language {
                Language::Chinese => "【武器】",
                Language::English => "[WEAPON] ",
            };
            format!("{tag}{}", item_name(language, id.as_str(), fallback))
        }
        UpgradeKind::Augment { id, .. } => {
            let tag = match language {
                Language::Chinese => "【铭文】",
                Language::English => "[RUNE] ",
            };
            format!(
                "{tag}{}",
                item_name(language, id.as_str(), &id.as_str().to_ascii_uppercase())
            )
        }
    }
}
pub(super) fn effect(
    choice: &UpgradeKind,
    build: &PlayerBuild,
    catalog: &WeaponCatalog,
    arsenal: &Arsenal,
    framework: &FrameworkConfig,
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
                let recipe = framework.evolutions.for_skill(id.as_str()).map_or_else(
                    String::new,
                    |evolution| {
                        format!(
                            "\n{} + {} {}",
                            term(language, "MAX", "满级"),
                            item_name(
                                language,
                                evolution.passive.as_str(),
                                evolution.passive.as_str(),
                            ),
                            evolution.rank
                        )
                    },
                );
                let rank = build.rank(id.as_str());
                return format!(
                    "{} {} → {next} / {}\n{stats}\n{} {:.1}s{recipe}",
                    term(language, "LEVEL", "等级"),
                    rank,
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
            let delta = passive_delta(id.as_str(), build, language);
            let synergy = evolution_synergy_hint(id.as_str(), catalog, arsenal, language);
            if delta.is_empty() {
                format!("{}{synergy}", item_description(language, id.as_str(), fallback))
            } else {
                format!(
                    "{delta}\n{}{synergy}",
                    item_description(language, id.as_str(), fallback)
                )
            }
        }
        UpgradeKind::Weapon(id) => {
            let Some((_, weapon)) = catalog.find(id.as_str()) else {
                return String::new();
            };
            let current = arsenal.level(weapon);
            let next = (current + 1).min(weapon.levels.len() as u32);
            let Some(next_stats) = weapon.levels.get(next.saturating_sub(1) as usize) else {
                return String::new();
            };
            let action = if current == 0 {
                term(language, "UNLOCK", "解锁").into()
            } else {
                format!("{} {current} → {next}", term(language, "LEVEL", "等级"))
            };
            let stats_line = if current == 0 {
                format!(
                    "{} {:.0}   {} {}\n{} {:.2}s",
                    term(language, "DMG", "伤害"),
                    next_stats.damage,
                    term(language, "COUNT", "数量"),
                    next_stats.count,
                    term(language, "COOLDOWN", "冷却"),
                    next_stats.cooldown
                )
            } else {
                let prev = &weapon.levels[current as usize - 1];
                format!(
                    "{} {:.0} → {:.0} ({:+.0})\n{} {} → {}\n{} {:.2}s → {:.2}s",
                    term(language, "DMG", "伤害"),
                    prev.damage,
                    next_stats.damage,
                    next_stats.damage - prev.damage,
                    term(language, "COUNT", "数量"),
                    prev.count,
                    next_stats.count,
                    term(language, "COOLDOWN", "冷却"),
                    prev.cooldown,
                    next_stats.cooldown
                )
            };
            format!(
                "{action}\n{stats_line}{}",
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
        UpgradeKind::Augment { skill, id } => {
            let skill_name = item_name(language, skill.as_str(), skill.as_str());
            let Some(augment) = framework.augments.get(id.as_str()) else {
                return format!(
                    "{} → {skill_name}",
                    item_name(language, id.as_str(), id.as_str())
                );
            };
            let diffs = augment_diffs(augment, language);
            format!("{diffs}\n→ {skill_name}")
        }
    }
}

fn evolution_synergy_hint(
    passive_id: &str,
    catalog: &WeaponCatalog,
    arsenal: &Arsenal,
    language: Language,
) -> String {
    let mut matches = Vec::new();
    for slot in arsenal.0.entries() {
        let Some((_, weapon)) = catalog.find(slot.id()) else {
            continue;
        };
        if weapon
            .evolution
            .as_ref()
            .is_some_and(|evo| evo.passive.as_str() == passive_id)
        {
            matches.push(item_name(language, weapon.id.as_str(), weapon.name.as_str()));
        }
    }
    if matches.is_empty() {
        return String::new();
    }
    let joined = matches.join(" / ");
    match language {
        Language::Chinese => format!("\n★ 进化羁绊：{joined}"),
        Language::English => format!("\n★ EVOLVES: {joined}"),
    }
}

fn passive_delta(id: &str, build: &PlayerBuild, language: Language) -> String {
    let Some(definition) = build.catalog().upgrade(id) else {
        return String::new();
    };
    let mut lines = Vec::new();
    for effect in &definition.effects {
        let Some(now) = build.value(effect.attribute.as_str()) else {
            continue;
        };
        let next = (now + effect.flat) * (1.0 + effect.percent) * effect.multiplier;
        if (next - now).abs() < 0.0001 {
            continue;
        }
        let attr = match (language, effect.attribute.as_str()) {
            (Language::Chinese, "cooldown") => "冷却倍率".to_owned(),
            (Language::Chinese, "damage") => "伤害".to_owned(),
            (Language::Chinese, "speed") => "移速".to_owned(),
            (Language::Chinese, "max_health") => "最大生命".to_owned(),
            (Language::Chinese, "pickup_radius") => "拾取范围".to_owned(),
            (Language::Chinese, "range") => "射程倍率".to_owned(),
            (Language::Chinese, "projectiles") => "额外弹道".to_owned(),
            (Language::Chinese, "armor") => "护甲".to_owned(),
            (Language::Chinese, "crit_chance") => "暴击率".to_owned(),
            (Language::Chinese, "crit_damage") => "暴击伤害".to_owned(),
            _ => item_name(language, effect.attribute.as_str(), effect.attribute.as_str()),
        };
        lines.push(format!("{attr} {now:.2} → {next:.2} ({:+.2})", next - now));
    }
    lines.join("\n")
}

fn augment_diffs(
    augment: &survivors_gameplay::builds::AugmentDefinition,
    language: Language,
) -> String {
    let mut parts = Vec::new();
    let percent = |value: f32, label: &str| format!("{label} {:+.0}%", value * 100.0);
    if augment.damage != 0.0 {
        parts.push(percent(augment.damage, term(language, "DMG", "伤害")));
    }
    if augment.cooldown != 0.0 {
        parts.push(percent(
            augment.cooldown,
            term(language, "COOLDOWN", "冷却"),
        ));
    }
    if augment.radius != 0.0 {
        parts.push(percent(augment.radius, term(language, "RADIUS", "范围")));
    }
    if augment.extra_targets != 0 {
        parts.push(format!(
            "{} {:+}",
            term(language, "TARGETS", "目标"),
            augment.extra_targets
        ));
    }
    if augment.burn != 0.0 {
        parts.push(format!(
            "{} +{:.1}s",
            term(language, "BURN", "灼烧"),
            augment.burn
        ));
    }
    if augment.chill != 0.0 {
        parts.push(format!(
            "{} +{:.1}s",
            term(language, "SLOW", "减速"),
            augment.chill
        ));
    }
    if augment.pure {
        parts.push(term(language, "PURE", "真实").into());
    }
    if augment.lifesteal != 0.0 {
        parts.push(percent(
            augment.lifesteal,
            term(language, "LIFESTEAL", "吸血"),
        ));
    }
    if augment.echo_chance != 0.0 {
        parts.push(format!(
            "{} {:.0}% × {:.0}%",
            term(language, "ECHO", "余响"),
            augment.echo_chance * 100.0,
            augment.echo_scale * 100.0
        ));
    }
    if parts.is_empty() {
        item_name(language, augment.id.as_str(), &augment.name)
    } else {
        parts.join("\n")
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
