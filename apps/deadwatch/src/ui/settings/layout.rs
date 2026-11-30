use super::*;
use crate::game::profile::slots::SLOT_COUNT;
#[derive(Component)]
pub(in crate::ui) struct CampSection(CampTab);
#[derive(Component)]
pub(in crate::ui) struct CampHeading(UiText);

pub(in crate::ui) fn setup(
    mut commands: Commands,
    server: Res<AssetServer>,
    config: Res<FrameworkConfig>,
    panels: Query<Entity, With<SettingsPanel>>,
) {
    if !panels.is_empty() && !config.is_changed() {
        return;
    }
    for entity in &panels {
        commands.entity(entity).despawn();
    }
    commands
        .spawn((
            SettingsPanel,
            GlobalZIndex(300),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                display: Display::None,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(theme::scrim(0.94)),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: px(860),
                    max_width: percent(94),
                    height: px(680),
                    max_height: percent(94),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(px(26)),
                    row_gap: px(12),
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius_lg(),
                    ..default()
                },
                BackgroundColor(theme::surface_raised()),
                BorderColor::all(theme::border()),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("CAMP"),
                    SettingsTitle,
                    TextFont {
                        font_size: FontSize::Px(26.0),
                        ..default()
                    },
                    TextColor(theme::ink()),
                ));
                panel.spawn((
                    ProfileSummary,
                    Text::new(""),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(theme::muted()),
                ));
                panel
                    .spawn(Node {
                        column_gap: px(8),
                        flex_shrink: 0.0,
                        ..default()
                    })
                    .with_children(|tabs| {
                        for tab in [
                            CampTab::Roster,
                            CampTab::Training,
                            CampTab::Missions,
                            CampTab::Settings,
                        ] {
                            button(tabs, Setting::Tab(tab), "", false);
                        }
                    });
                for tab in [
                    CampTab::Roster,
                    CampTab::Training,
                    CampTab::Missions,
                    CampTab::Settings,
                ] {
                    panel
                        .spawn((
                            CampSection(tab),
                            ScrollPosition::default(),
                            Node {
                                flex_direction: FlexDirection::Column,
                                flex_grow: 1.0,
                                flex_basis: px(0),
                                min_height: px(0),
                                overflow: Overflow::scroll_y(),
                                row_gap: px(10),
                                padding: UiRect::vertical(px(4)),
                                ..default()
                            },
                        ))
                        .with_children(|section| match tab {
                            CampTab::Roster => {
                                heading(section, UiText::Characters);
                                section
                                    .spawn(Node {
                                        flex_direction: FlexDirection::Row,
                                        flex_wrap: FlexWrap::Wrap,
                                        column_gap: px(10),
                                        row_gap: px(10),
                                        ..default()
                                    })
                                    .with_children(|row| {
                                        for loadout in &config.metagame.loadouts {
                                            hero_card(row, &server, loadout.id.clone());
                                        }
                                    });
                            }
                            CampTab::Training => {
                                heading(section, UiText::PermanentUpgrades);
                                for upgrade in &config.metagame.upgrades {
                                    button(section, Setting::Upgrade(upgrade.id.clone()), "", true);
                                }
                            }
                            CampTab::Missions => {
                                for quest in &config.quests.quests {
                                    button(section, Setting::Claim(quest.id.clone()), "", true);
                                }
                            }
                            CampTab::Settings => {
                                heading(section, UiText::Language);
                                section
                                    .spawn(Node {
                                        column_gap: px(8),
                                        flex_shrink: 0.0,
                                        ..default()
                                    })
                                    .with_children(|row| {
                                        chip(row, Setting::English, "English");
                                        chip(row, Setting::Chinese, "中文");
                                    });
                                button(section, Setting::Sound, "", true);
                                heading(section, UiText::SaveSlots);
                                for index in 0..SLOT_COUNT {
                                    button(section, Setting::Slot(index), "", true);
                                }
                                heading(section, UiText::Controls);
                                button(section, Setting::Bind(Action::Up), "", true);
                                button(section, Setting::Bind(Action::Down), "", true);
                                button(section, Setting::Bind(Action::Left), "", true);
                                button(section, Setting::Bind(Action::Right), "", true);
                                button(section, Setting::Bind(Action::Pause), "", true);
                                button(section, Setting::Bind(Action::Restart), "", true);
                                button(section, Setting::Reset, "Reset bindings", true);
                                crate::ui::editor::launcher(section);
                            }
                        });
                }
                panel
                    .spawn(Node {
                        column_gap: px(8),
                        flex_shrink: 0.0,
                        ..default()
                    })
                    .with_children(|footer| {
                        button(footer, Setting::Save, "Save profile", true);
                        button(footer, Setting::Close, "Back", true);
                    });
            });
        });
}

fn heading(parent: &mut ChildSpawnerCommands, text: UiText) {
    parent.spawn((
        CampHeading(text),
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(13.0),
            ..default()
        },
        TextColor(theme::accent()),
    ));
}

fn button(parent: &mut ChildSpawnerCommands, action: Setting, text: &str, fill: bool) {
    spawn(parent, action, text, fill, 44.0, 0.0);
}

fn hero_card(
    parent: &mut ChildSpawnerCommands,
    server: &AssetServer,
    id: survivors_gameplay::content::ContentId,
) {
    let portrait = match id.as_str() {
        "runner" => "textures/portraits/runner.png",
        "medic" | "necromancer" => "textures/portraits/medic.png",
        "breaker" => "textures/portraits/breaker.png",
        "warden" => "textures/portraits/warden.png",
        "ghost" => "textures/portraits/ghost.png",
        _ => "textures/portraits/survivor.png",
    };
    let action = Setting::Loadout(id);
    parent
        .spawn((
            Button,
            action.clone(),
            Node {
                min_height: px(132.0),
                width: Val::Auto,
                min_width: px(256.0),
                flex_grow: 1.0,
                padding: UiRect::axes(px(12), px(10)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(12),
                border: UiRect::all(px(1)),
                border_radius: theme::radius(),
                ..default()
            },
            BackgroundColor(theme::surface()),
            BorderColor::all(theme::border()),
        ))
        .with_children(|card| {
            card.spawn((
                Node {
                    width: px(76),
                    height: px(76),
                    flex_shrink: 0.0,
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius(),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BorderColor::all(Color::srgba(0.84, 0.66, 0.36, 0.45)),
                BackgroundColor(Color::srgb(0.06, 0.06, 0.07)),
            ))
            .with_child((
                ImageNode::new(server.load(portrait)),
                Node {
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
            ));
            card.spawn((
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                TextColor(theme::ink()),
                SettingLabel(action),
            ));
        });
}

fn chip(parent: &mut ChildSpawnerCommands, action: Setting, text: &str) {
    spawn(parent, action, text, false, 42.0, 132.0);
}

fn spawn(
    parent: &mut ChildSpawnerCommands,
    action: Setting,
    text: &str,
    fill: bool,
    height: f32,
    min_width: f32,
) {
    parent
        .spawn((
            Button,
            action.clone(),
            Node {
                min_height: px(if matches!(action, Setting::Claim(_)) {
                    64.0
                } else {
                    height
                }),
                width: if fill { percent(100) } else { Val::Auto },
                min_width: if min_width > 0.0 {
                    px(min_width)
                } else {
                    Val::Auto
                },
                flex_grow: if fill { 0.0 } else { 1.0 },
                padding: UiRect::axes(px(16), px(10)),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: theme::radius(),
                ..default()
            },
            BackgroundColor(theme::surface()),
            BorderColor::all(theme::border()),
        ))
        .with_child((
            Text::new(text),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
            TextColor(theme::ink()),
            SettingLabel(action),
        ));
}

pub(in crate::ui) fn tabs(
    selected: Res<CampTab>,
    profile: Res<Profile>,
    mut sections: Query<(&CampSection, &mut Node, &mut ScrollPosition)>,
    mut titles: Query<&mut Text, With<SettingsTitle>>,
    mut headings: Query<(&CampHeading, &mut Text), Without<SettingsTitle>>,
) {
    let language = profile.data().language;
    for mut title in &mut titles {
        theme::sync_text(&mut title, t(language, UiText::Camp));
    }
    for (heading, mut text) in &mut headings {
        theme::sync_text(&mut text, t(language, heading.0));
    }
    for (tab, mut node, mut scroll) in &mut sections {
        let display = if tab.0 == *selected {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
            scroll.0 = Vec2::ZERO;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selecting_a_tab_hides_other_sections_and_resets_scroll() {
        let mut app = App::new();
        app.init_resource::<CampTab>()
            .insert_resource(Profile::memory(crate::game::profile::ProfileData::default()))
            .add_systems(Update, tabs);
        let roster = app
            .world_mut()
            .spawn((
                CampSection(CampTab::Roster),
                Node::default(),
                ScrollPosition::default(),
            ))
            .id();
        let training = app
            .world_mut()
            .spawn((
                CampSection(CampTab::Training),
                Node::default(),
                ScrollPosition(Vec2::Y * 50.0),
            ))
            .id();
        app.update();
        assert_eq!(
            app.world().get::<Node>(roster).unwrap().display,
            Display::Flex
        );
        assert_eq!(
            app.world().get::<Node>(training).unwrap().display,
            Display::None
        );
        *app.world_mut().resource_mut::<CampTab>() = CampTab::Training;
        app.update();
        assert_eq!(
            app.world().get::<Node>(roster).unwrap().display,
            Display::None
        );
        assert_eq!(
            app.world().get::<Node>(training).unwrap().display,
            Display::Flex
        );
        assert_eq!(
            app.world().get::<ScrollPosition>(training).unwrap().0,
            Vec2::ZERO
        );
    }
}
