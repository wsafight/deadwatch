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
        (Language::English, "survivor") => "Space: Thunder Leap (chain lightning). Kills refund cooldown.",
        (Language::Chinese, "survivor") => "战技【雷霆跃迁】落点天雷链击；击杀缩减冷却。",
        (Language::English, "runner") => "Space: Frost Blink (+45% range, twin ice blasts). Fast dash & +1 charge.",
        (Language::Chinese, "runner") => "战技【霜影瞬步】超远双端冰爆；自带高速与额外充能。",
        (Language::English, "medic") => "Space: Holy Nova (heal 18 HP + knockback). Auto-heals every 5s.",
        (Language::Chinese, "medic") => "战技【圣洁裁决】瞬回18血并震退周围；每5秒自动圣疗。",
        (Language::English, "breaker") => "Space: Scorched Nova (high-dmg fire blast). 28% chain corpse blast.",
        (Language::Chinese, "breaker") => "战技【焦土新星】原地烈焰轰炸；自带28%连环殉爆。",
        (Language::English, "warden") => "Space: Earthshaker Spin (AOE slam + 3.5s thorns). Built-in armor.",
        (Language::Chinese, "warden") => "战技【裂地旋风】重击震荡+3.5秒荆棘反伤；自带常驻减伤。",
        (Language::English, "ghost") => "Space: Shadow Reap (1.2s invuln + executes <45% HP). +30% vs wounded.",
        (Language::Chinese, "ghost") => "战技【暗影收割】1.2秒潜行并处决45%血以下敌人；残血增伤。",
        _ => "",
    }
}

pub(super) fn hero_skill_name(language: Language, id: &str) -> &'static str {
    match (language, id) {
        (Language::English, "survivor") => "Thunder Leap",
        (Language::Chinese, "survivor") => "雷霆跃迁",
        (Language::English, "runner") => "Frost Blink",
        (Language::Chinese, "runner") => "霜影瞬步",
        (Language::English, "medic") => "Holy Nova",
        (Language::Chinese, "medic") => "圣洁裁决",
        (Language::English, "breaker") => "Scorched Nova",
        (Language::Chinese, "breaker") => "焦土新星",
        (Language::English, "warden") => "Earthshaker",
        (Language::Chinese, "warden") => "裂地旋风",
        (Language::English, "ghost") => "Shadow Reap",
        (Language::Chinese, "ghost") => "暗影收割",
        _ => "Skill",
    }
}

pub(super) fn quest_text<'a>(
    language: Language,
    id: &str,
    fallback_name: &'a str,
    fallback_desc: &'a str,
) -> (&'a str, &'a str) {
    if language == Language::English {
        return (fallback_name, fallback_desc);
    }
    match id {
        "first_run" => ("初探地牢", "完成 1 局守夜"),
        "hunter_100" => ("猎杀初试", "累计击败 100 名敌人"),
        "veteran" => ("百战老兵", "累计完成 5 局守夜"),
        "hunter_500" => ("肃清城区", "累计击败 500 名敌人"),
        "first_win" => ("黎明突围", "赢得 1 局最终胜利"),
        "campaign" => ("暗夜战役", "先完成 1 局守夜，再赢得 1 局胜利"),
        _ => (fallback_name, fallback_desc),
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
