use crate::{
    app_state::GameState,
    game::{
        Boss, EnemySkillEvent,
        hero_arts::ArtVfxEvent,
        hero_powers::{HeroArchetype, HeroSkillTriggered},
    },
};
use bevy::{audio::Volume, ecs::system::SystemParam, prelude::*};
use survivors_gameplay::{
    ActorDefeated, WeaponFired,
    abilities::AbilityPulse,
    builds::UpgradeResponse,
    pickups::{ExperienceCollected, GoldCollected, HealingCollected},
    skills::SkillFeedback,
};
use survivors_presentation::{
    PresentationSet,
    sound::{SoundBank, SoundSettings},
    sound_mixer::{AudioVoice as GameAudioVoice, spawn_voice_capped},
};

const MAX_GAME_VOICES: usize = 8;

pub(super) struct GameAudioPlugin;

impl Plugin for GameAudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_audio_assets).add_systems(
            Update,
            (
                play_gameplay_audio,
                play_camp_audio,
                play_state_stings,
                sync_ambient_bgm,
            )
                .in_set(PresentationSet::Audio),
        );
    }
}

#[derive(Component)]
struct BgmVoice;

#[derive(Resource)]
struct GameSoundBank {
    shot: Handle<AudioSource>,
    defeat: Handle<AudioSource>,
    elite_defeat: Handle<AudioSource>,
    skill: Handle<AudioSource>,
    xp: Handle<AudioSource>,
    gold: Handle<AudioSource>,
    heal: Handle<AudioSource>,
    upgrade: Handle<AudioSource>,
    chest: Handle<AudioSource>,
    boss_telegraph: Handle<AudioSource>,
    victory: Handle<AudioSource>,
    game_over: Handle<AudioSource>,
    bgm_dungeon: Handle<AudioSource>,
}

#[derive(Default)]
struct CueCooldowns {
    shot: f32,
    defeat: f32,
    elite_defeat: f32,
    skill: f32,
    xp: f32,
    gold: f32,
    heal: f32,
    upgrade: f32,
}

impl CueCooldowns {
    fn tick(&mut self, dt: f32) {
        self.shot = (self.shot - dt).max(0.0);
        self.defeat = (self.defeat - dt).max(0.0);
        self.elite_defeat = (self.elite_defeat - dt).max(0.0);
        self.skill = (self.skill - dt).max(0.0);
        self.xp = (self.xp - dt).max(0.0);
        self.gold = (self.gold - dt).max(0.0);
        self.heal = (self.heal - dt).max(0.0);
        self.upgrade = (self.upgrade - dt).max(0.0);
    }
}

fn setup_audio_assets(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut impact_bank: ResMut<SoundBank>,
) {
    impact_bank.0 = [
        Some(server.load("audio/sfx_combat_hit.wav")),
        Some(server.load("audio/sfx_combat_hurt.wav")),
        Some(server.load("audio/sfx_combat_crit.wav")),
    ];
    commands.insert_resource(GameSoundBank {
        shot: server.load("audio/sfx_combat_shot.wav"),
        defeat: server.load("audio/sfx_combat_defeat.wav"),
        elite_defeat: server.load("audio/sfx_combat_elite_defeat.wav"),
        skill: server.load("audio/sfx_combat_skill.wav"),
        xp: server.load("audio/sfx_pickup_xp.wav"),
        gold: server.load("audio/sfx_pickup_gold.wav"),
        heal: server.load("audio/sfx_pickup_heal.wav"),
        upgrade: server.load("audio/sfx_ui_upgrade.wav"),
        chest: server.load("audio/sfx_ui_chest.wav"),
        boss_telegraph: server.load("audio/sfx_combat_boss_telegraph.wav"),
        victory: server.load("audio/sfx_state_victory.wav"),
        game_over: server.load("audio/sfx_state_defeat.wav"),
        bgm_dungeon: server.load("audio/bgm_dungeon_loop.wav"),
    });
}

fn spawn_cue(
    commands: &mut Commands,
    voices: &mut usize,
    handle: &Handle<AudioSource>,
    base_volume: f32,
    scale: f32,
) -> bool {
    spawn_voice_capped(commands, voices, MAX_GAME_VOICES, handle, base_volume, scale)
}

#[derive(SystemParam)]
struct GameplayAudioEvents<'w, 's> {
    shots: MessageReader<'w, 's, WeaponFired>,
    defeats: MessageReader<'w, 's, ActorDefeated>,
    skills: MessageReader<'w, 's, SkillFeedback>,
    hero_skills: MessageReader<'w, 's, HeroSkillTriggered>,
    art_vfx: MessageReader<'w, 's, ArtVfxEvent>,
    enemy_skills: MessageReader<'w, 's, EnemySkillEvent>,
    abilities: MessageReader<'w, 's, AbilityPulse>,
    xp: MessageReader<'w, 's, ExperienceCollected>,
    gold: MessageReader<'w, 's, GoldCollected>,
    heals: MessageReader<'w, 's, HealingCollected>,
    upgrades: MessageReader<'w, 's, UpgradeResponse>,
}

#[allow(clippy::too_many_arguments)]
fn play_gameplay_audio(
    mut commands: Commands,
    time: Res<Time<Real>>,
    state: Res<State<GameState>>,
    settings: Res<SoundSettings>,
    bank: Option<Res<GameSoundBank>>,
    mut cooldowns: Local<CueCooldowns>,
    active_voices: Query<Entity, With<GameAudioVoice>>,
    mut events: GameplayAudioEvents,
    bosses: Query<&Boss>,
    mut boss_telegraph_active: Local<bool>,
) {
    cooldowns.tick(time.delta_secs());
    let has_shot = events.shots.read().next().is_some();
    let mut normal_defeat = false;
    let mut elite_defeat = false;
    for defeat in events.defeats.read() {
        if defeat.importance > 0 {
            elite_defeat = true;
        } else {
            normal_defeat = true;
        }
    }
    let mut hero_skill_kind = None;
    for trigger in events.hero_skills.read() {
        hero_skill_kind = Some(trigger.hero);
    }
    let mut art_execute = false;
    let mut art_slash = false;
    for ev in events.art_vfx.read() {
        match ev {
            ArtVfxEvent::PhantomSlashStep { execute: true, .. }
            | ArtVfxEvent::SkyThunder { .. } => {
                art_execute = true;
            }
            ArtVfxEvent::PhantomSlashStep { execute: false, .. }
            | ArtVfxEvent::FrostChain { .. } => {
                art_slash = true;
            }
            _ => {}
        }
    }
    let mut enemy_heavy = false;
    let mut enemy_boss_skill = false;
    for ev in events.enemy_skills.read() {
        match ev {
            EnemySkillEvent::BossBarrage { .. } | EnemySkillEvent::BossChargeStart { .. } => {
                enemy_boss_skill = true;
            }
            EnemySkillEvent::ExploderDetonate { .. }
            | EnemySkillEvent::VolatileNova { .. }
            | EnemySkillEvent::BruteSlam { .. }
            | EnemySkillEvent::BossSummon { .. } => {
                enemy_heavy = true;
            }
            _ => {}
        }
    }
    let has_skill =
        events.skills.read().next().is_some() || events.abilities.read().next().is_some();
    let has_xp = events.xp.read().next().is_some();
    let has_gold = events.gold.read().next().is_some();
    let has_heal = events.heals.read().next().is_some();
    let has_upgrade = events.upgrades.read().any(|response| response.result.is_ok());
    let telegraphing = *state.get() == GameState::Playing
        && bosses
            .iter()
            .any(|boss| (3.0..4.0).contains(&boss.timer));
    let boss_telegraph_started = telegraphing && !*boss_telegraph_active;
    *boss_telegraph_active = telegraphing;

    if !settings.enabled || settings.validate().is_err() {
        for entity in &active_voices {
            commands.entity(entity).despawn();
        }
        return;
    }
    if *state.get() == GameState::Menu {
        return;
    }
    let Some(bank) = bank else {
        return;
    };

    let mut voices = active_voices.iter().len();
    let vol = settings.volume;

    if boss_telegraph_started {
        spawn_cue(&mut commands, &mut voices, &bank.boss_telegraph, vol, 1.15);
    }
    if enemy_boss_skill && cooldowns.elite_defeat <= 0.0 {
        spawn_cue(&mut commands, &mut voices, &bank.boss_telegraph, vol, 0.95);
        spawn_cue(&mut commands, &mut voices, &bank.elite_defeat, vol, 0.85);
        cooldowns.elite_defeat = 0.22;
    } else if enemy_heavy && cooldowns.elite_defeat <= 0.0 {
        spawn_cue(&mut commands, &mut voices, &bank.elite_defeat, vol, 0.78);
        cooldowns.elite_defeat = 0.16;
    }
    if let Some(hero) = hero_skill_kind {
        let primary = match hero {
            HeroArchetype::Medic => &bank.heal,
            HeroArchetype::Breaker | HeroArchetype::Warden => &bank.elite_defeat,
            _ => &bank.skill,
        };
        spawn_cue(&mut commands, &mut voices, primary, vol, 1.12);
        if matches!(hero, HeroArchetype::Breaker | HeroArchetype::Warden | HeroArchetype::Medic) {
            spawn_cue(&mut commands, &mut voices, &bank.skill, vol, 0.85);
        }
    }
    if art_execute && cooldowns.elite_defeat <= 0.0 {
        spawn_cue(&mut commands, &mut voices, &bank.elite_defeat, vol, 0.95);
        cooldowns.elite_defeat = 0.09;
    } else if art_slash && cooldowns.skill <= 0.0 {
        spawn_cue(&mut commands, &mut voices, &bank.skill, vol, 0.78);
        cooldowns.skill = 0.07;
    }
    if has_upgrade && cooldowns.upgrade <= 0.0 && spawn_cue(&mut commands, &mut voices, &bank.upgrade, vol, 1.0) {
        cooldowns.upgrade = 0.25;
    }
    if elite_defeat && cooldowns.elite_defeat <= 0.0 && spawn_cue(&mut commands, &mut voices, &bank.elite_defeat, vol, 1.15) {
        cooldowns.elite_defeat = 0.20;
    }
    if has_heal && cooldowns.heal <= 0.0 && spawn_cue(&mut commands, &mut voices, &bank.heal, vol, 0.90) {
        cooldowns.heal = 0.20;
    }
    if has_skill && cooldowns.skill <= 0.0 && spawn_cue(&mut commands, &mut voices, &bank.skill, vol, 0.90) {
        cooldowns.skill = 0.18;
    }
    if has_gold && cooldowns.gold <= 0.0 && spawn_cue(&mut commands, &mut voices, &bank.gold, vol, 0.75) {
        cooldowns.gold = 0.065;
    }
    if has_xp && cooldowns.xp <= 0.0 && spawn_cue(&mut commands, &mut voices, &bank.xp, vol, 0.65) {
        cooldowns.xp = 0.055;
    }
    if normal_defeat && cooldowns.defeat <= 0.0 && spawn_cue(&mut commands, &mut voices, &bank.defeat, vol, 0.70) {
        cooldowns.defeat = 0.06;
    }
    if has_shot && cooldowns.shot <= 0.0 && spawn_cue(&mut commands, &mut voices, &bank.shot, vol, 0.55) {
        cooldowns.shot = 0.075;
    }
}

fn play_camp_audio(
    mut commands: Commands,
    state: Res<State<GameState>>,
    settings: Res<SoundSettings>,
    bank: Option<Res<GameSoundBank>>,
    view: Res<survivors_gameplay::metagame::MetaView>,
    active_voices: Query<Entity, With<GameAudioVoice>>,
    mut last_credits: Local<Option<u64>>,
) {
    let current = view.credits;
    let prev = *last_credits;
    *last_credits = Some(current);
    if *state.get() != GameState::Menu || !settings.enabled || settings.validate().is_err() {
        return;
    }
    let (Some(prev), Some(bank)) = (prev, bank) else {
        return;
    };
    if current == prev {
        return;
    }
    let mut voices = active_voices.iter().len();
    if current < prev {
        // Spent credits on Camp Forge permanent upgrade
        spawn_cue(&mut commands, &mut voices, &bank.upgrade, settings.volume, 0.95);
    } else {
        // Claimed quest bounty credits
        spawn_cue(&mut commands, &mut voices, &bank.gold, settings.volume, 1.0);
    }
}

fn play_state_stings(
    mut commands: Commands,
    state: Res<State<GameState>>,
    mut previous: Local<Option<GameState>>,
    settings: Res<SoundSettings>,
    bank: Option<Res<GameSoundBank>>,
    active_voices: Query<Entity, With<GameAudioVoice>>,
) {
    let current = *state.get();
    if *previous == Some(current) {
        return;
    }
    *previous = Some(current);
    if !settings.enabled || settings.validate().is_err() {
        return;
    }
    let Some(bank) = bank else {
        return;
    };
    let mut voices = active_voices.iter().len();
    let vol = settings.volume;
    match current {
        GameState::Victory => {
            spawn_cue(&mut commands, &mut voices, &bank.victory, vol, 1.10);
        }
        GameState::GameOver => {
            spawn_cue(&mut commands, &mut voices, &bank.game_over, vol, 1.05);
        }
        GameState::LevelUp => {
            spawn_cue(&mut commands, &mut voices, &bank.upgrade, vol, 0.95);
        }
        GameState::ChestOpen => {
            spawn_cue(&mut commands, &mut voices, &bank.chest, vol, 1.00);
        }
        _ => {}
    }
}

fn sync_ambient_bgm(
    mut commands: Commands,
    state: Res<State<GameState>>,
    settings: Res<SoundSettings>,
    bank: Option<Res<GameSoundBank>>,
    mut bgm_voices: Query<(Entity, Option<&mut AudioSink>), With<BgmVoice>>,
) {
    let active_run = matches!(
        *state.get(),
        GameState::Playing
            | GameState::LevelUp
            | GameState::ChestOpen
            | GameState::MapView
            | GameState::Paused
    );
    if !active_run || !settings.enabled || settings.validate().is_err() {
        for (entity, _) in &bgm_voices {
            commands.entity(entity).despawn();
        }
        return;
    }
    let target_volume = if *state.get() == GameState::Playing {
        (settings.volume * 0.26).clamp(0.0, 1.0)
    } else {
        (settings.volume * 0.12).clamp(0.0, 1.0)
    };
    if let Some((_, sink)) = bgm_voices.iter_mut().next() {
        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(target_volume));
        }
        return;
    }
    let Some(bank) = bank else {
        return;
    };
    commands.spawn((
        BgmVoice,
        AudioPlayer(bank.bgm_dungeon.clone()),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(target_volume)),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cooldowns_decay_to_zero() {
        let mut cd = CueCooldowns {
            shot: 0.075,
            xp: 0.055,
            ..default()
        };
        cd.tick(0.05);
        assert!(cd.shot > 0.0);
        assert!(cd.xp > 0.0);
        cd.tick(0.05);
        assert_eq!(cd.shot, 0.0);
        assert_eq!(cd.xp, 0.0);
    }

    #[test]
    fn spawn_cue_respects_voice_cap() {
        let mut world = World::new();
        let mut commands = world.commands();
        let mut voices = MAX_GAME_VOICES;
        let handle = Handle::<AudioSource>::default();
        assert!(!spawn_cue(&mut commands, &mut voices, &handle, 0.5, 1.0));
        voices = MAX_GAME_VOICES - 1;
        assert!(spawn_cue(&mut commands, &mut voices, &handle, 0.5, 1.0));
        assert_eq!(voices, MAX_GAME_VOICES);
    }
}
