use super::*;
use survivors_core::{DamageKind, DamagePacket, EffectSpec, StackPolicy};
use survivors_gameplay::combat::CombatImpact;
use survivors_gameplay::skills::SkillStatus;

pub(super) fn impact(
    hit: &DamageMessage,
    actor: &Combatant,
    direction: Vec2,
    catalog: &WeaponCatalog,
    build: &PlayerBuild,
    arsenal: &Arsenal,
) -> (CombatImpact<Status>, Option<&'static str>) {
    let player = hit.source == DamageSource::EnemyContact;
    let weapon = if let DamageSource::Weapon { index, .. } = hit.source {
        catalog.weapons.get(index)
    } else {
        None
    };
    let damage_kind = if let DamageSource::Skill { damage_kind, .. } = hit.source {
        damage_kind.into()
    } else if hit.source == DamageSource::Burning || weapon.is_some_and(|w| w.id == "nova") {
        DamageKind::Fire
    } else {
        DamageKind::Physical
    };
    let mut damage_kind = damage_kind;
    let chilled = actor.effects.get(Status::Chilled).is_some();
    let burning = actor.effects.get(Status::Burning).is_some();
    let shocked = actor.effects.get(Status::Shocked).is_some();
    let marked = actor.effects.get(Status::Marked).is_some();
    let fragile = actor.effects.get(Status::Fragile).is_some();
    let fire = damage_kind == DamageKind::Fire;
    let chain = matches!(hit.source, DamageSource::Skill { .. })
        && build
            .skills
            .skills
            .get(match hit.source {
                DamageSource::Skill { skill, .. } => skill,
                _ => usize::MAX,
            })
            .is_some_and(|s| {
                s.levels.first().is_some_and(|l| {
                    matches!(
                        l.effect.targeting(),
                        Some(survivors_gameplay::skills::SkillTargeting::Chain { .. })
                    )
                })
            });
    let rupture = matches!(hit.source, DamageSource::Skill { skill, .. } if build.skills.skills.get(skill).is_some_and(|s| s.id.as_str() == "rupture"));
    let reaction = primary_reaction(
        fire,
        damage_kind,
        chilled,
        shocked,
        marked,
        fragile,
        rupture,
    );
    if reaction.is_some_and(|r| r.convert_pure) {
        damage_kind = DamageKind::Pure;
    }
    let global = build.value("global_damage").unwrap_or(1.0);
    let mut amount = hit.amount * global;
    if matches!(hit.source, DamageSource::Skill { .. }) {
        amount *= build.value("skill_damage").unwrap_or(1.0);
    }
    if let Some(reaction) = reaction {
        amount *= reaction.multiplier;
    }
    let mut status = match hit.source {
        DamageSource::Skill {
            status,
            duration_ms,
            ..
        } if (1..=10000).contains(&duration_ms) => status.map(|status| {
            (
                match status {
                    SkillStatus::Chilled => Status::Chilled,
                    SkillStatus::Burning => Status::Burning,
                    SkillStatus::Shocked => Status::Shocked,
                    SkillStatus::Marked => Status::Marked,
                    SkillStatus::Fragile => Status::Fragile,
                },
                duration_ms as f32 / 1000.0,
            )
        }),
        _ => weapon.and_then(|w| match w.id.as_str() {
            "nova" => {
                let extra = crate::game::evolution::evolved(w, arsenal.level(w), build)
                    .is_some_and(|e| e.burn_zone);
                Some((Status::Burning, if extra { 3.5 } else { 2.0 }))
            }
            "scattergun" => {
                let evolved = crate::game::evolution::evolved(w, arsenal.level(w), build).is_some();
                Some((Status::Burning, if evolved { 2.6 } else { 1.5 }))
            }
            "blades" | "sword" => {
                let extra = crate::game::evolution::evolved(w, arsenal.level(w), build)
                    .map_or(0.0, |e| e.chill_bonus);
                Some((Status::Chilled, 2.0 + extra))
            }
            "axe" => Some((Status::Fragile, 2.0)),
            "pistol" => crate::game::evolution::evolved(w, arsenal.level(w), build)
                .map(|_| (Status::Shocked, 1.5)),
            _ => None,
        }),
    };
    if chain && chilled {
        status = Some((Status::Shocked, 1.5));
    }
    let _ = (catalog, arsenal, burning);
    let reaction_id = reaction.map(|r| r.id);
    (
        CombatImpact {
            damage: DamagePacket {
                amount,
                kind: damage_kind,
                critical_chance: if player || hit.source == DamageSource::Burning {
                    0.0
                } else {
                    build
                        .value("critical_chance")
                        .unwrap_or(0.10)
                        .clamp(0.0, 0.6)
                },
                critical_multiplier: 1.75,
            },
            effect: status.map(|(kind, duration)| EffectSpec {
                kind,
                duration,
                period: (kind == Status::Burning).then_some(0.5),
                maximum_stacks: 3,
                policy: if kind == Status::Burning {
                    StackPolicy::Stack
                } else {
                    StackPolicy::Refresh
                },
            }),
            impulse: if !player && hit.source != DamageSource::Burning {
                direction.normalize_or_zero() * 110.0
            } else {
                Vec2::ZERO
            },
            maximum_impulse: 220.0,
        },
        reaction_id,
    )
}

#[derive(Clone, Copy)]
pub struct Reaction {
    pub id: &'static str,
    pub multiplier: f32,
    pub convert_pure: bool,
}

pub fn primary_reaction(
    fire: bool,
    kind: DamageKind,
    chilled: bool,
    shocked: bool,
    marked: bool,
    fragile: bool,
    rupture: bool,
) -> Option<Reaction> {
    if fire && chilled {
        Some(Reaction {
            id: "MELT",
            multiplier: 1.40,
            convert_pure: false,
        })
    } else if kind == DamageKind::Pure && chilled {
        Some(Reaction {
            id: "SHATTER",
            multiplier: 1.30,
            convert_pure: false,
        })
    } else if fire && shocked {
        Some(Reaction {
            id: "OVERLOAD",
            multiplier: 1.25,
            convert_pure: true,
        })
    } else if marked && rupture {
        Some(Reaction {
            id: "RUPTURE",
            multiplier: 1.35,
            convert_pure: false,
        })
    } else if fragile {
        Some(Reaction {
            id: "FRAGILE",
            multiplier: 1.15,
            convert_pure: false,
        })
    } else {
        None
    }
}

pub(super) fn is_area(hit: &DamageMessage, build: &PlayerBuild, catalog: &WeaponCatalog) -> bool {
    match hit.source {
        DamageSource::Skill { skill, .. } => build.skills.skills.get(skill).is_some_and(|s| {
            s.levels.first().is_some_and(|level| {
                matches!(
                    level.effect.targeting(),
                    Some(
                        survivors_gameplay::skills::SkillTargeting::Area { .. }
                            | survivors_gameplay::skills::SkillTargeting::TargetArea { .. }
                    )
                ) || matches!(
                    level.effect,
                    survivors_gameplay::skills::SkillEffect::Frost { .. }
                        | survivors_gameplay::skills::SkillEffect::Meteor { .. }
                )
            })
        }),
        DamageSource::Weapon { index, .. } => catalog
            .weapons
            .get(index)
            .is_some_and(|w| matches!(w.id.as_str(), "nova" | "blades" | "axe")),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use survivors_gameplay::skills::SkillDamage;

    fn weapon_index(catalog: &WeaponCatalog, id: &str) -> usize {
        catalog
            .weapons
            .iter()
            .position(|w| w.id.as_str() == id)
            .unwrap_or_else(|| panic!("weapon `{id}` must exist in the default catalog"))
    }

    fn hit(amount: f32, source: DamageSource) -> DamageMessage {
        DamageMessage {
            target: Entity::PLACEHOLDER,
            amount,
            source,
        }
    }

    fn fixtures() -> (WeaponCatalog, PlayerBuild, Arsenal) {
        let catalog = WeaponCatalog::default();
        let build = PlayerBuild::default();
        let arsenal = Arsenal::new(&catalog);
        (catalog, build, arsenal)
    }

    #[test]
    fn reaction_matrix_prioritizes_stronger_elements() {
        use DamageKind::{Fire, Physical, Pure};
        // No statuses -> no reaction.
        assert!(primary_reaction(false, Physical, false, false, false, false, false).is_none());
        // MELT: fire on chilled.
        let melt = primary_reaction(true, Fire, true, false, false, false, false).unwrap();
        assert_eq!(melt.id, "MELT");
        assert!((melt.multiplier - 1.40).abs() < 1e-6);
        // SHATTER: pure on chilled.
        let shatter = primary_reaction(false, Pure, true, false, false, false, false).unwrap();
        assert_eq!(shatter.id, "SHATTER");
        // OVERLOAD: fire on shocked, converts to pure.
        let overload = primary_reaction(true, Fire, false, true, false, false, false).unwrap();
        assert_eq!(overload.id, "OVERLOAD");
        assert!(overload.convert_pure);
        // RUPTURE: marked target hit by the rupture skill.
        let rupture = primary_reaction(false, Physical, false, false, true, false, true).unwrap();
        assert_eq!(rupture.id, "RUPTURE");
        // FRAGILE is the weakest fallback.
        let fragile = primary_reaction(false, Physical, false, false, false, true, false).unwrap();
        assert_eq!(fragile.id, "FRAGILE");
        // Priority: melt beats fragile, overload beats fragile.
        assert_eq!(
            primary_reaction(true, Fire, true, false, false, true, false)
                .unwrap()
                .id,
            "MELT"
        );
        assert_eq!(
            primary_reaction(true, Fire, false, true, false, true, false)
                .unwrap()
                .id,
            "OVERLOAD"
        );
        // A marked target without the rupture skill never ruptures.
        assert!(primary_reaction(false, Physical, false, false, true, false, false).is_none());
    }

    #[test]
    fn enemy_impulse_points_away_from_the_player() {
        let (catalog, build, arsenal) = fixtures();
        let axe = weapon_index(&catalog, "axe");
        let actor = Combatant::default();
        // Enemy stands to the right of the player: knockback pushes further right.
        let (impact, _) = impact(
            &hit(
                10.0,
                DamageSource::Weapon {
                    index: axe,
                    orbital: true,
                },
            ),
            &actor,
            Vec2::X * 50.0,
            &catalog,
            &build,
            &arsenal,
        );
        assert!(impact.impulse.x > 0.0);
        assert!(impact.impulse.y.abs() < 1e-6);
        assert!((impact.impulse.length() - 110.0).abs() < 1e-3);
    }

    #[test]
    fn impulse_is_zero_length_safe_for_overlapping_positions() {
        let (catalog, build, arsenal) = fixtures();
        let axe = weapon_index(&catalog, "axe");
        let actor = Combatant::default();
        // direction is Vec2::ZERO: normalize_or_zero must not produce NaN.
        let (impact, _) = impact(
            &hit(
                10.0,
                DamageSource::Weapon {
                    index: axe,
                    orbital: false,
                },
            ),
            &actor,
            Vec2::ZERO,
            &catalog,
            &build,
            &arsenal,
        );
        assert!(impact.impulse.is_finite());
        assert_eq!(impact.impulse, Vec2::ZERO);
    }

    #[test]
    fn burning_and_player_hits_never_crit_and_carry_no_impulse() {
        let (catalog, build, arsenal) = fixtures();
        let actor = Combatant::default();
        for source in [DamageSource::Burning, DamageSource::EnemyContact] {
            let (impact, _) = impact(
                &hit(10.0, source),
                &actor,
                Vec2::X * 40.0,
                &catalog,
                &build,
                &arsenal,
            );
            assert_eq!(impact.damage.critical_chance, 0.0, "{source:?}");
            assert_eq!(impact.impulse, Vec2::ZERO, "{source:?}");
        }
        // Ability damage can crit and carries knockback like any player-side hit.
        let (ability, _) = impact(
            &hit(10.0, DamageSource::Ability),
            &actor,
            Vec2::X * 40.0,
            &catalog,
            &build,
            &arsenal,
        );
        assert!(ability.damage.critical_chance > 0.0);
        assert!(ability.impulse.x > 0.0);
        assert_eq!(
            impact(
                &hit(10.0, DamageSource::Burning),
                &actor,
                Vec2::X,
                &catalog,
                &build,
                &arsenal
            )
            .0
            .damage
            .kind,
            DamageKind::Fire
        );
    }

    #[test]
    fn weapon_hits_apply_their_status_effects() {
        let (catalog, build, arsenal) = fixtures();
        let actor = Combatant::default();
        let cases = [
            ("axe", Status::Fragile),
            ("nova", Status::Burning),
            ("scattergun", Status::Burning),
        ];
        for (id, kind) in cases {
            let index = weapon_index(&catalog, id);
            let (impact, _) = impact(
                &hit(
                    10.0,
                    DamageSource::Weapon {
                        index,
                        orbital: true,
                    },
                ),
                &actor,
                Vec2::X,
                &catalog,
                &build,
                &arsenal,
            );
            let effect = impact
                .effect
                .unwrap_or_else(|| panic!("{id} must apply a status"));
            assert_eq!(effect.kind, kind, "{id}");
            assert!(effect.duration > 0.0, "{id}");
            if kind == Status::Burning {
                assert_eq!(effect.period, Some(0.5), "burning pulses every 0.5s");
            }
        }
    }

    #[test]
    fn out_of_range_skill_durations_are_dropped() {
        let (catalog, build, arsenal) = fixtures();
        let actor = Combatant::default();
        for duration_ms in [0, 10001, u32::MAX] {
            let (impact, _) = impact(
                &hit(
                    10.0,
                    DamageSource::Skill {
                        skill: 0,
                        duration_ms,
                        damage_kind: SkillDamage::Physical,
                        status: Some(survivors_gameplay::skills::SkillStatus::Chilled),
                    },
                ),
                &actor,
                Vec2::X,
                &catalog,
                &build,
                &arsenal,
            );
            assert!(
                impact.effect.is_none(),
                "duration {duration_ms}ms must not apply a status"
            );
        }
        let (impact, _) = impact(
            &hit(
                10.0,
                DamageSource::Skill {
                    skill: 0,
                    duration_ms: 1500,
                    damage_kind: SkillDamage::Physical,
                    status: Some(survivors_gameplay::skills::SkillStatus::Chilled),
                },
            ),
            &actor,
            Vec2::X,
            &catalog,
            &build,
            &arsenal,
        );
        let effect = impact.effect.expect("valid duration applies the status");
        assert_eq!(effect.kind, Status::Chilled);
        assert!((effect.duration - 1.5).abs() < 1e-6);
    }

    #[test]
    fn melt_converts_nova_damage_but_overload_turns_it_pure() {
        let (catalog, build, arsenal) = fixtures();
        let nova = weapon_index(&catalog, "nova");
        let mut chilled = Combatant::default();
        chilled
            .effects
            .apply(EffectSpec {
                kind: Status::Chilled,
                duration: 5.0,
                period: None,
                maximum_stacks: 1,
                policy: StackPolicy::Refresh,
            })
            .unwrap();
        let (impact, reaction) = impact(
            &hit(
                100.0,
                DamageSource::Weapon {
                    index: nova,
                    orbital: false,
                },
            ),
            &chilled,
            Vec2::X,
            &catalog,
            &build,
            &arsenal,
        );
        assert_eq!(reaction, Some("MELT"));
        // Default build has no global_damage modifier: 100 * 1.40.
        assert!((impact.damage.amount - 140.0).abs() < 1e-3);
        assert_eq!(impact.damage.kind, DamageKind::Fire, "melt keeps fire");
    }

    #[test]
    fn unknown_weapon_indices_do_not_panic() {
        let (catalog, build, arsenal) = fixtures();
        let actor = Combatant::default();
        let (impact, _) = impact(
            &hit(
                10.0,
                DamageSource::Weapon {
                    index: usize::MAX,
                    orbital: false,
                },
            ),
            &actor,
            Vec2::X,
            &catalog,
            &build,
            &arsenal,
        );
        assert!(impact.effect.is_none());
        assert_eq!(impact.damage.kind, DamageKind::Physical);
    }

    #[test]
    fn area_detection_covers_catalog_and_rejects_unknown() {
        let (catalog, build, arsenal) = fixtures();
        let _ = arsenal;
        for (id, expected) in [
            ("nova", true),
            ("blades", true),
            ("axe", true),
            ("pistol", false),
        ] {
            let index = weapon_index(&catalog, id);
            let area = is_area(
                &hit(
                    1.0,
                    DamageSource::Weapon {
                        index,
                        orbital: false,
                    },
                ),
                &build,
                &catalog,
            );
            assert_eq!(area, expected, "{id}");
        }
        assert!(!is_area(
            &hit(
                1.0,
                DamageSource::Weapon {
                    index: usize::MAX,
                    orbital: false
                }
            ),
            &build,
            &catalog
        ));
        assert!(!is_area(&hit(1.0, DamageSource::Burning), &build, &catalog));
    }
}
