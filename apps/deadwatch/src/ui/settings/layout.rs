use super::*;
#[derive(Component)]
pub(in crate::ui) struct CampSection(CampTab);

pub(in crate::ui) fn setup(
    mut commands: Commands,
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
                    width: px(720),
                    max_width: percent(94),
                    height: px(660),
                    max_height: percent(94),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(px(22)),
                    row_gap: px(12),
                    border: UiRect::all(px(1)),
                    border_radius: theme::radius(),
                    ..default()
                },
                BackgroundColor(theme::surface_raised()),
                BorderColor::all(theme::border()),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("CAMP / PROFILE"),
                    SettingsTitle,
                    TextFont {
                        font_size: FontSize::Px(24.0),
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
                        for (tab, label) in [
                            (CampTab::Training, "Training"),
                            (CampTab::Missions, "Missions"),
                            (CampTab::Settings, "Settings"),
                        ] {
                            button(tabs, Setting::Tab(tab), label);
                        }
                    });
                for tab in [CampTab::Training, CampTab::Missions, CampTab::Settings] {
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
                                row_gap: px(8),
                                padding: UiRect::vertical(px(4)),
                                ..default()
                            },
                        ))
                        .with_children(|section| match tab {
                            CampTab::Training => {
                                for loadout in &config.metagame.loadouts {
                                    button(section, Setting::Loadout(loadout.id.clone()), "");
                                }
                                for upgrade in &config.metagame.upgrades {
                                    button(section, Setting::Upgrade(upgrade.id.clone()), "");
                                }
                            }
                            CampTab::Missions => {
                                for quest in &config.quests.quests {
                                    button(section, Setting::Claim(quest.id.clone()), "");
                                }
                            }
                            CampTab::Settings => {
                                button(section, Setting::Sound, "");
                                button(section, Setting::Language, "");
                                for action in [
                                    Action::Up,
                                    Action::Down,
                                    Action::Left,
                                    Action::Right,
                                    Action::Pause,
                                    Action::Restart,
                                ] {
                                    button(section, Setting::Bind(action), "");
                                }
                                button(section, Setting::Reset, "Reset bindings");
                                crate::ui::editor::launcher(section);
                            }
                        });
                }
                panel
                    .spawn((
                        Node {
                            column_gap: px(8),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(theme::surface_raised()),
                    ))
                    .with_children(|footer| {
                        button(footer, Setting::Save, "Save profile");
                        button(footer, Setting::Close, "Back");
                    });
            });
        });
}

pub(in crate::ui) fn tabs(
    selected: Res<CampTab>,
    profile: Res<Profile>,
    mut sections: Query<(&CampSection, &mut Node, &mut ScrollPosition)>,
    mut titles: Query<&mut Text, With<SettingsTitle>>,
) {
    let language = profile.data().language;
    for mut title in &mut titles {
        title.0 = match *selected {
            CampTab::Training => t(language, UiText::Training),
            CampTab::Missions => t(language, UiText::Missions),
            CampTab::Settings => t(language, UiText::Settings),
        }
        .into();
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
        let training = app
            .world_mut()
            .spawn((
                CampSection(CampTab::Training),
                Node::default(),
                ScrollPosition::default(),
            ))
            .id();
        let missions = app
            .world_mut()
            .spawn((
                CampSection(CampTab::Missions),
                Node::default(),
                ScrollPosition(Vec2::Y * 50.0),
            ))
            .id();
        app.update();
        assert_eq!(
            app.world().get::<Node>(training).unwrap().display,
            Display::Flex
        );
        assert_eq!(
            app.world().get::<Node>(missions).unwrap().display,
            Display::None
        );
        *app.world_mut().resource_mut::<CampTab>() = CampTab::Missions;
        app.update();
        assert_eq!(
            app.world().get::<Node>(training).unwrap().display,
            Display::None
        );
        assert_eq!(
            app.world().get::<Node>(missions).unwrap().display,
            Display::Flex
        );
        assert_eq!(
            app.world().get::<ScrollPosition>(missions).unwrap().0,
            Vec2::ZERO
        );
    }
}
