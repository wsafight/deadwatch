use crate::game::profile::Language;

pub(super) fn item_name(language: Language, id: &str, fallback: &str) -> String {
    if language == Language::Chinese
        && let Some(name) = chinese_name(id)
    {
        return name.to_string();
    }
    fallback.to_string()
}

pub(super) fn item_description(language: Language, id: &str, fallback: &str) -> String {
    if language != Language::Chinese {
        return fallback.to_string();
    }
    match id {
        "power" => "武器伤害 +6".into(),
        "blink" => "闪避次数 +1".into(),
        "dodge_charges" => "闪避次数".into(),
        "skill_damage" => "技能伤害".into(),
        "global_damage" => "全局伤害".into(),
        "critical_chance" => "暴击率".into(),
        "haste" => "攻击速度加快 12%".into(),
        "multishot" => "每轮弹数 +1".into(),
        "agility" => "移动速度 +12%".into(),
        "reach" => "攻击范围 +12%".into(),
        "vitality" => "生命上限 +20 并回复".into(),
        "magnet" => "拾取范围 +40".into(),
        "regeneration" => "每秒回复 +0.5".into(),
        "armor" => "物理护甲 +12".into(),
        "lifesteal" => "将 2% 武器伤害转化为生命".into(),
        "pulse" => "每 3 秒脉冲伤害 +16".into(),
        "echo"
        | "gale"
        | "first_aid"
        | "combust"
        | "iron_wall"
        | "weakness"
        | "soul_harvest"
        | "overclock" => "专属能力".into(),
        _ if fallback == "Unique ability" => "专属能力".into(),
        _ if fallback == "Character or shared skill" => "角色或共享技能".into(),
        _ => fallback.to_string(),
    }
}

fn chinese_name(id: &str) -> Option<&'static str> {
    Some(match id {
        "pistol" => "手枪",
        "blades" => "环刃",
        "sword" => "短刀",
        "axe" => "战斧",
        "scattergun" => "霰弹枪",
        "nova" => "新星",
        "reaper" => "收割者",
        "frost_ring" => "霜环",
        "breacher" => "破阵",
        "qi_wave" => "刀气",
        "cleave" => "裂环",
        "power" => "力量",
        "haste" => "急速",
        "multishot" => "多重射击",
        "agility" => "敏捷",
        "reach" => "攻击范围",
        "vitality" => "活力",
        "magnet" => "磁吸",
        "regeneration" => "再生",
        "armor" => "护甲",
        "lifesteal" => "吸血",
        "pulse" => "脉冲",
        "lightning" => "闪电",
        "storm" => "风暴",
        "voltaic" => "电弧",
        "fire_arc" => "火链",
        "frost" => "冰霜新星",
        "blizzard" => "暴雪",
        "shockwave" => "冲击波",
        "cinder" => "余烬",
        "pulse_ring" => "脉冲环",
        "thorns" => "荆棘",
        "meteor" => "陨石",
        "breach" => "破袭",
        "beacon" => "信标",
        "inferno" => "炼狱",
        "flare" => "焰弹",
        "chill_shot" => "寒弹",
        "needles" => "飞针",
        "ice_spear" => "冰矛",
        "drain" => "汲取",
        "mark" => "标记",
        "rupture" => "裂伤",
        "ward" => "结界",
        "sanctuary" => "圣域",
        "aegis" => "神盾",
        "echo" => "回响",
        "gale" => "疾风",
        "first_aid" => "急救",
        "combust" => "燃爆",
        "iron_wall" => "铁壁",
        "weakness" => "弱点",
        "soul_harvest" => "收魂",
        "overclock" => "超频",
        "soul_lantern" => "引魂灯",
        "clockwork_gear" => "发条齿轮",
        "lone_wolf" => "孤狼信条",
        "elemental_loop" => "元素回响",
        "overdrive_core" => "过载核心",
        "tempest" => "风暴过载",
        "whiteout" => "白化",
        "bastion" => "堡垒",
        "orbital" => "轨道打击",
        "bulwark" => "壁垒",
        "execute" => "处刑",
        "thunderline" => "雷线",
        "tempest_coil" => "风暴线圈",
        "wildfire" => "野火",
        "permafrost" => "永冻",
        "white_field" => "白域",
        "comet" => "彗星",
        "crater" => "陨坑",
        "ash_cycle" => "灰烬循环",
        "iron_ward" => "铁结界",
        "haven" => "庇护",
        "needle_storm" => "针雨",
        "death_mark" => "死印",
        "wide" => "扩散",
        "sharp" => "锋锐",
        "quick" => "迅捷",
        "greedy" => "贪多",
        "hot" => "炽热",
        "cold" => "寒冷",
        "pure" => "纯净",
        "vampiric" => "汲血",
        "heavy" => "沉重",
        "blink" => "闪避次数",
        "dodge_charges" => "闪避次数",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_item_names_cover_camp_and_upgrades() {
        assert_eq!(item_name(Language::Chinese, "pistol", "PISTOL"), "手枪");
        assert_eq!(item_name(Language::Chinese, "sword", "SWORD"), "短刀");
        assert_eq!(item_name(Language::Chinese, "axe", "AXE"), "战斧");
        assert_eq!(item_name(Language::Chinese, "qi_wave", "QI WAVE"), "刀气");
        assert_eq!(
            item_name(Language::Chinese, "lightning", "LIGHTNING"),
            "闪电"
        );
        assert_eq!(item_name(Language::Chinese, "echo", "ECHO"), "回响");
        assert_eq!(
            item_description(Language::Chinese, "echo", "Unique ability"),
            "专属能力"
        );
        assert_eq!(
            item_description(Language::Chinese, "multishot", "+1 projectile per volley"),
            "每轮弹数 +1"
        );
    }
}
