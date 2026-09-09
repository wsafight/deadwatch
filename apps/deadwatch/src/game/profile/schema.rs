use crate::game::{
    framework::FrameworkConfig,
    input::{Action, default_bindings},
};
use serde::{Deserialize, Serialize};
use survivors_core::{ActionMap, SaveSchema};
use survivors_gameplay::metagame::{MetaCatalog, MetaProgress};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    English,
    Chinese,
}

impl Language {
    #[cfg(test)]
    pub fn toggled(self) -> Self {
        match self {
            Self::English => Self::Chinese,
            Self::Chinese => Self::English,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileData {
    pub progress: MetaProgress,
    #[serde(default)]
    pub quests: survivors_gameplay::quests::QuestProgress,
    pub bindings: ActionMap<Action>,
    pub sound: bool,
    #[serde(default)]
    pub language: Language,
    #[serde(default = "default_overdrive_auto")]
    pub overdrive_auto: bool,
}
fn default_overdrive_auto() -> bool {
    true
}
impl Default for ProfileData {
    fn default() -> Self {
        Self::for_catalog(&FrameworkConfig::default().metagame)
    }
}
impl ProfileData {
    pub fn for_catalog(catalog: &MetaCatalog) -> Self {
        Self {
            progress: MetaProgress::new(catalog.default_loadout.clone()),
            quests: default_quests(),
            bindings: default_bindings(),
            sound: true,
            language: Language::default(),
            overdrive_auto: true,
        }
    }
}
impl SaveSchema for ProfileData {
    const ID: &'static str = "bevy-rouge-profile";
    const VERSION: u32 = 4;
    fn validate(&self) -> Result<(), String> {
        self.progress.validate()?;
        self.quests.validate()?;
        self.bindings.validate()?;
        if !self.bindings.deadzone.is_finite() || !(0.0..=0.9).contains(&self.bindings.deadzone) {
            return Err("invalid input deadzone".into());
        }
        for action in [
            Action::Up,
            Action::Down,
            Action::Left,
            Action::Right,
            Action::Pause,
            Action::Restart,
        ] {
            let mut bindings = self.bindings.bindings.iter().filter(|b| b.action == action);
            if bindings.next().is_none_or(|b| b.keys.is_empty()) || bindings.next().is_some() {
                return Err("missing or duplicate input action".into());
            }
        }
        Ok(())
    }
    fn migrate(version: u32, value: serde_json::Value) -> Result<serde_json::Value, String> {
        if matches!(version, 3 | 4) {
            return Ok(value);
        }
        if !matches!(version, 1 | 2) {
            return Err("unsupported profile version".into());
        }
        let old: LegacyProfile = serde_json::from_value(value).map_err(|e| e.to_string())?;
        if old.health_rank > 20 || old.wins > old.runs {
            return Err("invalid legacy profile counters".into());
        }
        let selected = match old.selected.as_str() {
            "Survivor" => "survivor",
            "Runner" if old.runs > 0 => "runner",
            "Medic" if old.wins > 0 => "medic",
            _ => return Err("invalid or locked legacy character".into()),
        };
        Ok(serde_json::json!({
            "progress": { "credits": old.credits, "ranks": { "health": old.health_rank },
                "counters": { "runs": old.runs, "wins": old.wins }, "selected": selected,
                "issued_run": 0, "settled_run": 0 },
            "bindings": old.bindings, "sound": old.sound,
        }))
    }
}
fn default_quests() -> survivors_gameplay::quests::QuestProgress {
    survivors_gameplay::quests::QuestProgress::default()
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct LegacyProfile {
    runs: u32,
    wins: u32,
    credits: u64,
    health_rank: u32,
    selected: String,
    bindings: ActionMap<Action>,
    sound: bool,
}
impl Default for LegacyProfile {
    fn default() -> Self {
        Self {
            runs: 0,
            wins: 0,
            credits: 0,
            health_rank: 0,
            selected: "Survivor".into(),
            bindings: default_bindings(),
            sound: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_toggle_round_trips() {
        assert_eq!(Language::English.toggled(), Language::Chinese);
        assert_eq!(Language::Chinese.toggled(), Language::English);
    }

    #[test]
    fn version_four_profiles_without_language_default_to_english() {
        let mut value = serde_json::to_value(ProfileData::default()).unwrap();
        value.as_object_mut().unwrap().remove("language");

        let profile: ProfileData = serde_json::from_value(value).unwrap();

        assert_eq!(profile.language, Language::English);
    }

    #[test]
    fn old_profiles_keep_currency_ranks_selection_and_settings() {
        let migrated = ProfileData::migrate(
            2,
            serde_json::json!({
                "runs": 5, "wins": 2, "credits": 130, "health_rank": 3,
                "selected": "Medic", "bindings": default_bindings(), "sound": false,
            }),
        )
        .unwrap();
        let profile: ProfileData = serde_json::from_value(migrated).unwrap();
        profile.validate().unwrap();
        profile
            .progress
            .validate_catalog(&FrameworkConfig::default().metagame)
            .unwrap();
        assert_eq!(profile.progress.credits(), 130);
        assert_eq!(profile.progress.rank("health"), 3);
        assert_eq!(profile.progress.selected().as_str(), "medic");
        assert!(!profile.sound);
        assert_eq!(profile.language, Language::English);
    }
}
