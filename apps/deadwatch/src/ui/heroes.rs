use super::i18n::{UiText, t};
use super::names;
use crate::game::profile::Language;
use survivors_gameplay::metagame::{LoadoutDefinition, Requirement};

pub(super) fn hero_name(language: Language, id: &str) -> &'static str {
    match (language, id) {
        (Language::English, "survivor") => "Survivor",
        (Language::Chinese, "survivor") => "幸存者",
        (Language::English, "runner") => "Runner",
        (Language::Chinese, "runner") => "疾行者",
        (Language::English, "medic") => "Medic",
        (Language::Chinese, "medic") => "医师",
        (Language::English, "breaker") => "Breaker",
        (Language::Chinese, "breaker") => "爆破手",
        (Language::English, "warden") => "Warden",
        (Language::Chinese, "warden") => "守卫",
        (Language::English, "ghost") => "Ghost",
        (Language::Chinese, "ghost") => "幽影",
        _ => "",
    }
}

pub(super) fn hero_role(language: Language, id: &str) -> &'static str {
    match (language, id) {
        (Language::English, "survivor" | "medic" | "ghost") => "Ranged",
        (Language::Chinese, "survivor" | "medic" | "ghost") => "远程",
        (Language::English, "runner" | "warden") => "Melee",
        (Language::Chinese, "runner" | "warden") => "近战",
        (Language::English, "breaker") => "Ranged",
        (Language::Chinese, "breaker") => "远程",
        _ => "",
    }
}

pub(super) fn hero_blurb(language: Language, id: &str) -> &'static str {
    match (language, id) {
        (Language::English, "survivor") => "Pistol and lightning. All-rounder.",
        (Language::Chinese, "survivor") => "手枪与闪电，开局全能清杂。",
        (Language::English, "runner") => "Fast sword and frost. Kite and survive.",
        (Language::Chinese, "runner") => "短刀快攻与冰霜，近身风筝生存。",
        (Language::English, "medic") => "Shields and sustain. Low burst.",
        (Language::Chinese, "medic") => "护盾续航，爆发偏低。",
        (Language::English, "breaker") => "Fire and explosions. Fragile.",
        (Language::Chinese, "breaker") => "火焰爆炸，清得快防得薄。",
        (Language::English, "warden") => "Space spins the axe. Armor and thorns.",
        (Language::Chinese, "warden") => "空格挥斧转圈，护甲荆棘贴身作战。",
        (Language::English, "ghost") => "Execute low-health elites.",
        (Language::Chinese, "ghost") => "标记斩杀，专克精英。",
        _ => "",
    }
}

pub(super) fn lock_reason(language: Language, requirement: &Requirement) -> String {
    match requirement {
        Requirement::Always => String::new(),
        Requirement::Counter { id, at_least } => counter_reason(language, id.as_str(), *at_least),
        Requirement::Rank { id, at_least } => format!("{id} ≥ {at_least}"),
        Requirement::Mastery { id, at_least } => {
            if language == Language::Chinese {
                format!("{} 专精 {} 级", hero_name(language, id.as_str()), at_least)
            } else {
                format!("{} mastery {at_least}", hero_name(language, id.as_str()))
            }
        }
        Requirement::All(items) => items
            .iter()
            .map(|item| lock_reason(language, item))
            .collect::<Vec<_>>()
            .join(if language == Language::Chinese {
                "，且"
            } else {
                " and "
            }),
        Requirement::Any(items) => items
            .iter()
            .map(|item| lock_reason(language, item))
            .collect::<Vec<_>>()
            .join(if language == Language::Chinese {
                " 或 "
            } else {
                " or "
            }),
    }
}

fn counter_reason(language: Language, id: &str, at_least: u64) -> String {
    match (language, id) {
        (Language::Chinese, "runs") => format!("完成 {at_least} 局"),
        (Language::English, "runs") => format!("Finish {at_least} run(s)"),
        (Language::Chinese, "wins") => format!("胜利 {at_least} 局"),
        (Language::English, "wins") => format!("Win {at_least} run(s)"),
        (Language::Chinese, "kills") => format!("击杀 {at_least}"),
        (Language::English, "kills") => format!("{at_least} kills"),
        _ => format!("{id} {at_least}"),
    }
}

pub(super) fn mastery_line(language: Language, rank: u32) -> String {
    let next = match rank {
        0..=2 => {
            if language == Language::Chinese {
                "3 级：开局技能 2 级"
            } else {
                "Lv 3: starting skill rank 2"
            }
        }
        3..=4 => {
            if language == Language::Chinese {
                "5 级：解锁专属物品"
            } else {
                "Lv 5: unique item"
            }
        }
        5..=6 => {
            if language == Language::Chinese {
                "7 级：套装未满可抽被动"
            } else {
                "Lv 7: mix in a passive"
            }
        }
        7..=9 => {
            if language == Language::Chinese {
                "10 级：过载开局 25% 能量"
            } else {
                "Lv 10: overdrive starts at 25%"
            }
        }
        _ => {
            if language == Language::Chinese {
                "专精已满"
            } else {
                "Mastery maxed"
            }
        }
    };
    if language == Language::Chinese {
        format!("专精 {rank} / 10 · {next}")
    } else {
        format!("Mastery {rank} / 10 · {next}")
    }
}

pub(super) fn kit_line(language: Language, loadout: &LoadoutDefinition) -> String {
    let weapons = loadout
        .starting_weapons
        .iter()
        .map(|id| names::item_name(language, id.as_str(), id.as_str()))
        .collect::<Vec<_>>()
        .join(" · ");
    let skills = loadout
        .kit_skills()
        .iter()
        .map(|skill| names::item_name(language, skill.as_str(), skill.as_str()))
        .collect::<Vec<_>>()
        .join(" · ");
    format!("{weapons}   {skills}").trim().to_string()
}

pub(super) fn camp_upgrade_name(language: Language, id: &str, fallback: &str) -> String {
    let name = match (language, id) {
        (Language::Chinese, "health") => "生命",
        (Language::Chinese, "power") => "力量",
        (Language::Chinese, "armor") => "护甲",
        (Language::Chinese, "recovery") => "恢复",
        (Language::Chinese, "fortune") => "拾取",
        (Language::Chinese, "range") => "攻击范围",
        (Language::Chinese, "mobility") => "机动",
        (Language::Chinese, "blink") => "闪避次数",
        (Language::Chinese, "haste") => "急速",
        (Language::Chinese, "overcharge") => "过载充能",
        (Language::Chinese, "cascade") => "连充",
        (Language::Chinese, "pockets") => "物品格",
        (Language::Chinese, "greed") => "贪婪",
        (Language::Chinese, "wisdom") => "智慧",
        (Language::Chinese, "reroll") => "重随",
        (Language::English, "range") => "Attack range",
        _ => fallback,
    };
    name.to_string()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn hero_card(
    language: Language,
    id: &str,
    display_name: &str,
    loadout: Option<&LoadoutDefinition>,
    unlocked: bool,
    active: bool,
    mastery: u32,
    requirement: &Requirement,
) -> String {
    let localized = hero_name(language, id);
    let name = if localized.is_empty() {
        display_name
    } else {
        localized
    };
    let role = hero_role(language, id);
    let blurb = hero_blurb(language, id);
    let kit = loadout
        .map(|loadout| kit_line(language, loadout))
        .unwrap_or_default();
    let status = status_prefix(language, active, unlocked);
    if !unlocked {
        return format!(
            "{name}  {role}\n{status} [{}]\n{blurb}",
            lock_reason(language, requirement)
        );
    }
    format!(
        "{name}  {role}\n{status}\n{}\n{kit}\n{blurb}",
        mastery_line(language, mastery)
    )
}

pub(super) fn status_prefix(language: Language, active: bool, unlocked: bool) -> String {
    if !unlocked {
        t(language, UiText::Locked).into()
    } else if active {
        t(language, UiText::Active).into()
    } else {
        String::new()
    }
}
