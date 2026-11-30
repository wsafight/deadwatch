mod camp_hall;
mod chest;
mod combat_hud;
mod combat_text;
mod editor;
mod heroes;
mod hud;
mod i18n;
mod menu;
mod names;
mod performance;
use survivors_ui::scroll;
pub(crate) mod settings;
mod skills;
pub(crate) mod theme;
mod upgrade;
mod weapons;

use bevy::diagnostic::{EntityCountDiagnosticsPlugin, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;
use performance::{
    PerformanceOverlayState, setup_performance_overlay, toggle_performance_overlay,
    update_performance_overlay,
};
use settings::SettingsOpen;
use upgrade::{handle_skip_reroll, handle_upgrade_choice, setup_upgrade_ui, update_upgrade_ui};
use weapons::{setup_weapon_hud, update_weapon_hud};

pub struct GameUiPlugin;

impl Plugin for GameUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            camp_hall::CampHallPlugin,
            combat_hud::CombatHudPlugin,
            combat_text::CombatTextPlugin,
            editor::EditorPlugin,
            hud::HudPlugin,
            menu::MenuPlugin,
            skills::SkillHudPlugin,
            FrameTimeDiagnosticsPlugin::default(),
            EntityCountDiagnosticsPlugin::default(),
        ))
        .insert_resource(theme::UiFontPath("fonts/NotoSansSC-UI.ttf".into()))
        .init_resource::<PerformanceOverlayState>()
        .init_resource::<SettingsOpen>()
        .init_resource::<settings::CampTab>()
        .add_systems(
            Startup,
            (
                setup_upgrade_ui,
                chest::setup,
                setup_performance_overlay,
                settings::setup,
            ),
        )
        .add_systems(
            Update,
            (
                (setup_weapon_hud, update_weapon_hud).chain(),
                update_upgrade_ui,
                theme::apply_font,
                theme::sync_responsive_ui_scale,
                handle_upgrade_choice,
                handle_skip_reroll,
                chest::update_open,
                chest::update_copy,
                chest::update_replace,
                chest::handle,
                toggle_performance_overlay,
                update_performance_overlay,
                scroll::scroll_panels,
                (
                    settings::setup,
                    settings::handle,
                    settings::tabs,
                    settings::update,
                    settings::style,
                )
                    .chain()
                    .before(crate::game::profile::handle_requests)
                    .before(crate::game::profile::handle_quests),
            ),
        );
    }
}
