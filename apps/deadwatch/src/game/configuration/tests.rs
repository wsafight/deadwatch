use super::*;
use crate::game::WeaponBehavior;

#[test]
fn gameplay_live_merge_keeps_run_identity_and_collider_sizes() {
    let original = GameplayConfig::default();
    let mut candidate = original.clone();
    candidate.player.speed += 20.0;
    candidate.player.health += 50.0;
    candidate.player.radius += 3.0;
    candidate.enemies.base_radius += 2.0;
    candidate.enemies.walker.scale += 0.1;
    candidate.enemies.walker.speed += 10.0;
    candidate.waves.duration += 5.0;
    candidate.progression.first_cost += 10;
    candidate.run_seed += 1;
    candidate.spatial_cell_size += 32.0;
    let mut active = original.clone();
    active.apply_live_values(&candidate);

    assert_eq!(active.player.speed, candidate.player.speed);
    assert_eq!(active.enemies.walker.speed, candidate.enemies.walker.speed);
    assert_eq!(active.spatial_cell_size, candidate.spatial_cell_size);
    assert_eq!(active.player.health, original.player.health);
    assert_eq!(active.player.radius, original.player.radius);
    assert_eq!(active.enemies.base_radius, original.enemies.base_radius);
    assert_eq!(active.enemies.walker.scale, original.enemies.walker.scale);
    assert_eq!(active.waves, original.waves);
    assert_eq!(active.progression, original.progression);
    assert_eq!(active.run_seed, original.run_seed);
}

#[test]
fn weapon_live_merge_uses_stable_ids_and_preserves_indices() {
    let mut active = WeaponCatalog::default();
    let original = active.clone();
    let mut candidate = original.clone();
    candidate.slots = 3;
    candidate.initial.reverse();
    candidate.weapons.reverse();
    let updated = candidate.weapons.last_mut().unwrap();
    updated.name = "UPDATED".into();
    updated.levels[0].damage += 10.0;
    let WeaponBehavior::Projectile(projectile) = &mut updated.behavior else {
        panic!("bundled first weapon must be a projectile");
    };
    projectile.speed += 100.0;
    projectile.radius += 2.0;
    active.apply_live_values(&candidate);

    assert_eq!(active.slots, original.slots);
    assert_eq!(active.initial, original.initial);
    assert_eq!(active.weapons[0].id, original.weapons[0].id);
    assert_eq!(active.weapons[0].name, "UPDATED");
    assert_eq!(
        active.weapons[0].levels[0].damage,
        original.weapons[0].levels[0].damage + 10.0
    );
    let WeaponBehavior::Projectile(before) = &original.weapons[0].behavior else {
        unreachable!();
    };
    let WeaponBehavior::Projectile(after) = &active.weapons[0].behavior else {
        unreachable!();
    };
    assert_eq!(after.speed, before.speed + 100.0);
    assert_eq!(after.radius, before.radius);
}

#[test]
fn changed_level_count_is_deferred_as_a_whole_table() {
    let mut active = WeaponCatalog::default();
    let original = active.weapons[0].levels.clone();
    let mut candidate = active.clone();
    candidate.weapons[0].levels.pop();
    candidate.weapons[0].levels[0].damage += 10.0;
    active.apply_live_values(&candidate);
    assert_eq!(active.weapons[0].levels, original);
}

#[test]
fn pending_snapshots_apply_only_without_an_existing_player() {
    let mut app = App::new();
    let original = GameplayConfig::default();
    let mut candidate = original.clone();
    candidate.player.health += 30.0;
    let weapons = WeaponCatalog(survivors_gameplay::loadouts::WeaponCatalog {
        slots: 3,
        ..WeaponCatalog::default().0
    });
    app.insert_resource(original.clone())
        .init_resource::<WeaponCatalog>()
        .init_resource::<FrameworkConfig>()
        .insert_resource(super::super::profile::Profile::memory(
            super::super::profile::ProfileData::default(),
        ))
        .insert_resource(PendingConfig {
            gameplay: Some(candidate.clone()),
            weapons: Some(weapons.clone()),
            framework: None,
        })
        .add_systems(Update, apply_pending_config);
    let player = app.world_mut().spawn(Player).id();
    app.update();
    assert_eq!(*app.world().resource::<GameplayConfig>(), original);
    assert!(app.world().resource::<PendingConfig>().gameplay.is_some());
    assert!(app.world().resource::<PendingConfig>().weapons.is_some());

    app.world_mut().despawn(player);
    app.update();
    assert_eq!(*app.world().resource::<GameplayConfig>(), candidate);
    assert_eq!(*app.world().resource::<WeaponCatalog>(), weapons);
    assert!(app.world().resource::<PendingConfig>().gameplay.is_none());
    assert!(app.world().resource::<PendingConfig>().weapons.is_none());
}

#[test]
fn incompatible_live_merge_keeps_active_snapshot_and_queues_candidate() {
    let mut active = WeaponCatalog::default();
    active.weapons[0].levels[0].count = 16;
    let mut candidate = active.clone();
    candidate.weapons.truncate(2);
    candidate.weapons[0].levels[0].count = 1;
    candidate.weapons[0].levels.pop();
    candidate.max_projectiles = 8;
    assert!(active.validate().is_ok());
    assert!(candidate.validate().is_ok());

    let mut assets = Assets::<RonConfig<WeaponCatalog>>::default();
    let handle = assets.add(RonConfig(candidate.clone()));
    let mut app = App::new();
    app.insert_resource(active.clone())
        .init_resource::<PendingConfig>()
        .insert_resource(assets)
        .insert_resource(ConfigHandles {
            gameplay: Handle::default(),
            weapons: handle.clone(),
            framework: Handle::default(),
        })
        .add_message::<AssetEvent<RonConfig<WeaponCatalog>>>()
        .add_systems(Update, update_weapon_config);
    app.world_mut()
        .resource_mut::<Messages<AssetEvent<RonConfig<WeaponCatalog>>>>()
        .write(AssetEvent::Modified { id: handle.id() });
    app.update();

    assert_eq!(*app.world().resource::<WeaponCatalog>(), active);
    assert_eq!(
        app.world().resource::<PendingConfig>().weapons.as_ref(),
        Some(&candidate)
    );
}

#[test]
fn incompatible_framework_rejects_the_entire_pending_bundle() {
    let original = GameplayConfig::default();
    let mut changed = original.clone();
    changed.player.health += 30.0;
    let mut framework = FrameworkConfig::default();
    framework.metagame.loadouts[0].id = "replacement".parse().unwrap();
    framework.metagame.default_loadout = "replacement".parse().unwrap();
    framework.validate().unwrap();
    let mut app = App::new();
    app.insert_resource(original.clone())
        .init_resource::<WeaponCatalog>()
        .init_resource::<FrameworkConfig>()
        .insert_resource(super::super::profile::Profile::memory(
            super::super::profile::ProfileData::default(),
        ))
        .insert_resource(PendingConfig {
            gameplay: Some(changed),
            framework: Some(framework),
            ..default()
        })
        .add_systems(Update, apply_pending_config);
    app.update();
    assert_eq!(*app.world().resource::<GameplayConfig>(), original);
    assert_eq!(
        app.world()
            .resource::<FrameworkConfig>()
            .metagame
            .default_loadout
            .as_str(),
        "survivor"
    );
}

#[test]
fn framework_id_migration_rewrites_owned_progress_before_catalog_checks() {
    let mut framework = FrameworkConfig::default();
    framework
        .migration
        .aliases
        .insert("health".parse().unwrap(), "vitality".parse().unwrap());
    framework.metagame.upgrades[0].id = "vitality".parse().unwrap();
    framework.validate().unwrap();
    let mut profile =
        super::super::profile::Profile::memory(super::super::profile::ProfileData::default());
    profile
        .transact(|data| {
            data.progress.grant_credits(25)?;
            data.progress.apply(
                &FrameworkConfig::default().metagame,
                &survivors_gameplay::metagame::MetaRequest::Purchase("health".parse().unwrap()),
            )
        })
        .unwrap();
    let mut app = App::new();
    app.insert_resource(GameplayConfig::default())
        .init_resource::<WeaponCatalog>()
        .init_resource::<FrameworkConfig>()
        .insert_resource(profile)
        .insert_resource(PendingConfig {
            framework: Some(framework),
            ..default()
        })
        .add_systems(Update, apply_pending_config);
    app.update();
    let progress = &app
        .world()
        .resource::<super::super::profile::Profile>()
        .data()
        .progress;
    assert_eq!(progress.rank("vitality"), 1);
    assert_eq!(progress.rank("health"), 0);
    assert_eq!(
        app.world()
            .resource::<FrameworkConfig>()
            .metagame
            .upgrade("vitality")
            .unwrap()
            .id
            .as_str(),
        "vitality"
    );
}
