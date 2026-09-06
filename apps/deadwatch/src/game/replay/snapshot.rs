use super::super::*;
use bevy::{ecs::system::SystemParam, prelude::*};
use survivors_core::checksum;

type Actor = (
    u64,
    [f32; 2],
    Option<(f32, f32)>,
    Option<[f32; 2]>,
    Option<u64>,
    Option<f32>,
    Option<f32>,
    Option<[f32; 16]>,
    Option<(f32, f32)>,
);

#[derive(Default)]
pub(super) struct Snapshot {
    actors: Vec<Actor>,
    weapons: Vec<(String, u32, f32)>,
    seed: u64,
    rng: u64,
    kills: u32,
    level: u32,
    experience: u64,
    ranks: std::collections::BTreeMap<survivors_gameplay::content::ContentId, u32>,
}
impl Snapshot {
    pub fn digest(&mut self) -> Result<String, serde_json::Error> {
        self.actors.sort_unstable_by_key(|actor| actor.0);
        checksum(&(
            &self.actors,
            self.seed,
            self.rng,
            self.kills,
            self.level,
            self.experience,
            &self.ranks,
            &self.weapons,
        ))
    }
}

#[derive(SystemParam)]
pub struct SnapshotSource<'w, 's> {
    stats: Res<'w, RunStats>,
    rng: Res<'w, RunRng>,
    build: Res<'w, PlayerBuild>,
    arsenal: Res<'w, Arsenal>,
    #[allow(clippy::type_complexity)]
    actors: Query<
        'w,
        's,
        (
            &'static identity::SimId,
            &'static WorldPosition,
            Option<&'static Health>,
            Option<&'static Velocity>,
            Option<&'static ExperienceGem>,
            Option<&'static Lifetime>,
            Option<&'static survivors_gameplay::abilities::AbilityClock>,
            Option<&'static survivors_gameplay::skills::SkillBook>,
            Option<&'static survivors_gameplay::skills::Barrier>,
        ),
    >,
}
impl SnapshotSource<'_, '_> {
    pub(super) fn capture(&self, snapshot: &mut Snapshot) {
        snapshot.actors.clear();
        snapshot.actors.extend(self.actors.iter().map(
            |(id, p, h, v, g, l, abilities, skills, barrier)| {
                (
                    id.0,
                    p.0.to_array(),
                    h.map(|h| (h.current, h.max)),
                    v.map(|v| v.0.to_array()),
                    g.map(|g| g.value),
                    l.map(|l| l.remaining),
                    abilities.map(|clock| clock.pulse_remaining()),
                    skills.map(|book| {
                        std::array::from_fn(|i| book.slots().get(i).map_or(0.0, |s| s.remaining()))
                    }),
                    barrier.map(|b| (b.current(), b.capacity())),
                )
            },
        ));
        // Weapon IDs rarely change; preserve their String allocations across ticks.
        snapshot
            .weapons
            .resize_with(self.arsenal.0.entries().len(), || (String::new(), 0, 0.0));
        for (cached, slot) in snapshot.weapons.iter_mut().zip(self.arsenal.0.entries()) {
            if cached.0 != *slot.id() {
                cached.0.clear();
                cached.0.push_str(slot.id());
            }
            cached.1 = slot.level();
            cached.2 = slot.cooldown();
        }
        snapshot.seed = self.stats.seed;
        snapshot.rng = self.rng.state();
        snapshot.kills = self.stats.kills;
        snapshot.level = self.stats.progression.level();
        snapshot.experience = self.stats.progression.current();
        if snapshot.ranks != *self.build.ranks() {
            snapshot.ranks.clone_from(self.build.ranks());
        }
    }
}
