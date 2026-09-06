use bevy::{
    audio::{AddAudioSource, ChannelCount, SampleRate, Source, Volume},
    prelude::*,
};
use std::time::Duration;
use survivors_core::{ValidationError, validate_range};
use survivors_gameplay::HitFeedback;

#[derive(Resource)]
pub struct SoundSettings {
    pub enabled: bool,
    pub volume: f32,
    pub max_voices: usize,
    pub cooldown: f32,
    pub frequencies: [f32; 3],
}
impl Default for SoundSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            volume: 0.12,
            max_voices: 4,
            cooldown: 0.08,
            frequencies: [420.0, 110.0, 740.0],
        }
    }
}
impl SoundSettings {
    pub fn validate(&self) -> Result<(), ValidationError> {
        validate_range("sound.volume", self.volume, 0.0..=1.0)?;
        validate_range("sound.cooldown", self.cooldown, 0.0..=f32::MAX)?;
        for frequency in self.frequencies {
            validate_range("sound.frequency", frequency, 20.0..=20_000.0)?;
        }
        Ok(())
    }
}
pub struct SoundPlugin;
/// Optional host assets: normal hit, player hurt, critical. Missing entries use synthesis.
#[derive(Resource, Default)]
pub struct SoundBank(pub [Option<Handle<AudioSource>>; 3]);
#[derive(Component)]
pub struct ImpactVoice;
impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        crate::schedule::register(app);
        app.init_resource::<SoundSettings>()
            .init_resource::<SoundBank>()
            .add_message::<HitFeedback>()
            .add_audio_source::<ImpactSound>()
            .add_systems(Startup, setup)
            .add_systems(Update, play.in_set(crate::PresentationSet::Audio));
    }
}
#[derive(Asset, TypePath)]
pub struct ImpactSound(f32);
pub struct ImpactDecoder {
    sample: u32,
    frequency: f32,
}
impl Iterator for ImpactDecoder {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.sample >= 4410 {
            return None;
        }
        let phase = self.sample as f32 / 44100.0;
        self.sample += 1;
        Some((phase * self.frequency * std::f32::consts::TAU).sin() * (-phase * 45.0).exp())
    }
}
impl Source for ImpactDecoder {
    fn current_span_len(&self) -> Option<usize> {
        Some((4410 - self.sample) as usize)
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(1).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(44100).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_millis(100))
    }
}
impl Decodable for ImpactSound {
    type Decoder = ImpactDecoder;
    fn decoder(&self) -> Self::Decoder {
        ImpactDecoder {
            sample: 0,
            frequency: self.0,
        }
    }
}
#[derive(Resource)]
pub struct Sounds {
    hit: Handle<ImpactSound>,
    hurt: Handle<ImpactSound>,
    critical: Handle<ImpactSound>,
}
fn setup(
    mut commands: Commands,
    mut assets: ResMut<Assets<ImpactSound>>,
    settings: Res<SoundSettings>,
) {
    let fallback = SoundSettings::default();
    let settings = if settings.validate().is_ok() {
        &*settings
    } else {
        &fallback
    };
    commands.insert_resource(Sounds {
        hit: assets.add(ImpactSound(settings.frequencies[0])),
        hurt: assets.add(ImpactSound(settings.frequencies[1])),
        critical: assets.add(ImpactSound(settings.frequencies[2])),
    });
}
#[allow(clippy::too_many_arguments)]
pub fn play(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut cooldown: Local<f32>,
    sounds: Res<Sounds>,
    settings: Res<SoundSettings>,
    bank: Res<SoundBank>,
    mut events: MessageReader<HitFeedback>,
    active: Query<Entity, With<ImpactVoice>>,
) {
    *cooldown = (*cooldown - time.delta_secs()).max(0.0);
    let best = events
        .read()
        .max_by_key(|event| (event.player, event.critical));
    if !settings.enabled || settings.validate().is_err() {
        for entity in &active {
            commands.entity(entity).despawn();
        }
        return;
    }
    if *cooldown > 0.0 || active.iter().len() >= settings.max_voices {
        return;
    }
    if let Some(event) = best {
        let index = if event.player {
            1
        } else if event.critical {
            2
        } else {
            0
        };
        let playback = PlaybackSettings::DESPAWN.with_volume(Volume::Linear(settings.volume));
        if let Some(handle) = &bank.0[index] {
            commands.spawn((ImpactVoice, AudioPlayer(handle.clone()), playback));
            *cooldown = settings.cooldown;
            return;
        }
        let handle = if event.player {
            &sounds.hurt
        } else if event.critical {
            &sounds.critical
        } else {
            &sounds.hit
        };
        commands.spawn((ImpactVoice, AudioPlayer(handle.clone()), playback));
        *cooldown = settings.cooldown.max(0.0);
    }
}
