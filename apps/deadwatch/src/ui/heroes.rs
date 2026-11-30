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
        (Language::English, "necromancer") => "Necromancer",
        (Language::Chinese, "necromancer") => "死灵术士",
        (Language::English, "artificer") => "Artificer",
        (Language::Chinese, "artificer") => "铸械师",
        _ => "",
    }
}

pub(super) fn hero_role(language: Language, id: &str) -> &'static str {
    match (language, id) {
        (Language::English, "survivor" | "medic" | "breaker") => "Ranged",
        (Language::Chinese, "survivor" | "medic" | "breaker") => "远程",
        (Language::English, "runner" | "warden" | "ghost") => "Melee",
        (Language::Chinese, "runner" | "warden" | "ghost") => "近战",
        (Language::English, "necromancer") => "Summoner",
        (Language::Chinese, "necromancer") => "召唤",
        (Language::English, "artificer") => "Turrets",
        (Language::Chinese, "artificer") => "炮台",
        _ => "",
    }
}

pub(super) fn hero_blurb(language: Language, id: &str) -> &'static str {
    match (language, id) {
        (Language::English, "survivor") => "Space: Thunder Leap + Sky Thunder across arena. Kills refund cooldown.",
        (Language::Chinese, "survivor") => "战技【雷霆跃迁】落点雷链+全场天雷补刀；击杀缩减冷却。",
        (Language::English, "runner") => "Space: Frost Chain (7-target rapid slashes + twin ice blasts). Fast dash.",
        (Language::Chinese, "runner") => "战技【霜影连闪】7目标折线冰斩+双端冰爆；自带高速与额外充能。",
        (Language::English, "medic") => "Space: Holy Nova (heal + knockback). Auto-heals every 5s.",
        (Language::Chinese, "medic") => "战技【圣洁裁决】瞬回血量并震退周围；每5秒自动圣疗。",
        (Language::English, "breaker") => "Space: Soul Requiem (14-20 piercing crimson waves, scales w/ kills). 28% corpse blast.",
        (Language::Chinese, "breaker") => "战技【魂之挽歌】击杀攒魂爆发14~20道猩红冲击波；28%连环殉爆。",
        (Language::English, "warden") => "Space: Gravity Vortex (2.5s black-hole pull) + Earthshaker Spin & thorns.",
        (Language::Chinese, "warden") => "战技【引力黑洞】2.5秒强力聚怪+裂地旋斧反伤；自带常驻护甲。",
        (Language::English, "ghost") => "Space: Phantom Slash (7 invulnerable teleport slashes, executes <42% HP).",
        (Language::Chinese, "ghost") => "战技【幻影无敌斩】无敌7连瞬移斩击并处决残血；对半血以下+30%伤。",
        (Language::English, "necromancer") => "Space: Bone Detonation (explodes all Soul Wraiths + raises 3). Kills raise homing wraiths.",
        (Language::Chinese, "necromancer") => "战技【骸骨引爆】引爆全场魂灵并新唤3只；击杀35%概率唤起自爆魂灵。",
        (Language::English, "artificer") => "Space: Overclock Beacon (deploys turret & overclocks all turrets w/ arc links).",
        (Language::Chinese, "artificer") => "战技【超频信标】部署符文炮台并令全场炮台超频连电；每8秒自动布防。",
        _ => "",
    }
}

pub(super) fn hero_skill_name(language: Language, id: &str) -> &'static str {
    match (language, id) {
        (Language::English, "survivor") => "Thunder Leap",
        (Language::Chinese, "survivor") => "雷霆跃迁",
        (Language::English, "runner") => "Frost Chain",
        (Language::Chinese, "runner") => "霜影连闪",
        (Language::English, "medic") => "Holy Nova",
        (Language::Chinese, "medic") => "圣洁裁决",
        (Language::English, "breaker") => "Soul Requiem",
        (Language::Chinese, "breaker") => "魂之挽歌",
        (Language::English, "warden") => "Gravity Vortex",
        (Language::Chinese, "warden") => "引力黑洞",
        (Language::English, "ghost") => "Phantom Slash",
        (Language::Chinese, "ghost") => "幻影无敌斩",
        (Language::English, "necromancer") => "Bone Detonation",
        (Language::Chinese, "necromancer") => "骸骨引爆",
        (Language::English, "artificer") => "Overclock Beacon",
        (Language::Chinese, "artificer") => "超频信标",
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
