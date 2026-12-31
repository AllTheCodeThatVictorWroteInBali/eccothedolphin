use crate::{
    RunState,
    maze::Dive,
    player::{DashState, Player, SURFACE},
    sonar::Ping,
};
use bevy::{
    audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source},
    prelude::*,
};
use std::{sync::Arc, time::Duration};

pub struct EffectsPlugin;
impl Plugin for EffectsPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<Effect>()
            .add_systems(Startup, bake)
            .add_systems(PostUpdate, feedback);
    }
}

const RATE: u32 = 24000;
#[derive(Asset, TypePath, Clone)]
struct Effect(Arc<[f32]>);
struct Playback(Effect, usize);
impl Decodable for Effect {
    type Decoder = Playback;
    fn decoder(&self) -> Playback {
        Playback(self.clone(), 0)
    }
}
impl Iterator for Playback {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let s = self.0.0.get(self.1).copied()?;
        self.1 += 1;
        Some(s)
    }
}
impl Source for Playback {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(1).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f32(self.0.0.len() as f32 / RATE as f32))
    }
}
#[derive(Resource)]
struct Bank {
    ping: Handle<Effect>,
    pearl: Handle<Effect>,
    splash: Handle<Effect>,
    dash: Handle<Effect>,
    hurt: Handle<Effect>,
    hit: Handle<Effect>,
    shrine: Handle<Effect>,
}
fn bake(mut commands: Commands, mut clips: ResMut<Assets<Effect>>) {
    // Short, enveloped chirps and filtered noise. Share each sample buffer
    // across voices and do no synthesis during gameplay.
    let mut chirp = |duration: f32, start: f32, sweep: f32, noise: f32, level: f32| {
        let n = (RATE as f32 * duration) as usize;
        let mut random = 1329u32;
        let mut low = 0.;
        let mut samples = Vec::with_capacity(n);
        for i in 0..n {
            random = random.wrapping_mul(1664525).wrapping_add(1013904223);
            low += 0.13 * (random as f32 / (u32::MAX as f32) * 2. - 1. - low);
            let u = i as f32 / n as f32;
            let phase = std::f32::consts::TAU * duration * u * (start + 0.5 * sweep * u);
            let env = (u * 34.).min(1.) * (1. - u).powi(3);
            samples.push(level * env * ((1. - noise) * phase.sin() + noise * low * 3.));
        }
        clips.add(Effect(samples.into()))
    };
    commands.insert_resource(Bank {
        ping: chirp(0.33, 935., -370., 0., 0.053),
        pearl: chirp(0.26, 640., 1490., 0., 0.108),
        splash: chirp(0.54, 131., -75., 0.95, 0.15),
        dash: chirp(0.37, 67., 248., 0.74, 0.096),
        hurt: chirp(0.36, 168., -141., 0.42, 0.18),
        hit: chirp(0.24, 441., -370., 0.25, 0.14),
        shrine: chirp(1.24, 420., 470., 0., 0.12),
    });
}
#[derive(Default)]
struct Previous {
    pearls: usize,
    kills: usize,
    glyphs: u8,
    air: bool,
    boost: bool,
    hurt: bool,
    power: bool,
    clear: bool,
    muted: bool,
}
fn feedback(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    bank: Res<Bank>,
    mut prev: Local<Previous>,
    state: Res<RunState>,
    dive: Res<Dive>,
    pulse: Query<(), Added<Ping>>,
    player: Query<(&Transform, &DashState), With<Player>>,
) {
    let Ok((t, dash)) = player.single() else {
        return;
    };
    if keys.just_pressed(KeyCode::KeyN) {
        prev.muted = !prev.muted;
    }
    let current = Previous {
        pearls: dive.pearls,
        kills: dive.kills,
        glyphs: state.glyphs,
        air: t.translation.y >= SURFACE,
        boost: dash.active > 0.,
        hurt: dive.hurt > 0.,
        power: dive.shield > 0. || dive.rush > 0.,
        clear: state.cleared,
        muted: prev.muted,
    };
    if !current.muted {
        for (trigger, clip) in [
            (!pulse.is_empty(), &bank.ping),
            (
                current.pearls > prev.pearls || (current.power && !prev.power),
                &bank.pearl,
            ),
            (current.kills > prev.kills, &bank.hit),
            (current.hurt && !prev.hurt, &bank.hurt),
            (current.air != prev.air, &bank.splash),
            (current.boost && !prev.boost, &bank.dash),
            (
                current.glyphs > prev.glyphs || (current.clear && !prev.clear),
                &bank.shrine,
            ),
        ] {
            if trigger {
                commands.spawn((AudioPlayer(clip.clone()), PlaybackSettings::DESPAWN));
            }
        }
    }
    *prev = current;
}
