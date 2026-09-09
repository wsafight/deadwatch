use super::*;
use survivors_gameplay::builds::{AugmentDefinition, AugmentState};
use survivors_gameplay::skills::*;
#[cfg(test)]
mod tests;

fn skill_augment(definition: &AugmentDefinition) -> SkillAugment {
    SkillAugment {
        id: definition.id.clone(),
        damage: definition.damage,
        cooldown: definition.cooldown,
        radius: definition.radius,
        extra_targets: definition.extra_targets,
        burn: definition.burn,
        chill: definition.chill,
        pure: definition.pure,
        lifesteal: definition.lifesteal,
        echo_chance: definition.echo_chance,
        echo_scale: definition.echo_scale,
    }
}

#[allow(clippy::type_complexity)]
pub fn configure(
    mut commands: Commands,
    build: Res<PlayerBuild>,
    framework: Res<framework::FrameworkConfig>,
    augments: Res<AugmentState>,
    mut players: Query<(Entity, Option<&mut SkillBook>, Option<&mut Barrier>), With<Player>>,
) {
    for (entity, book, barrier) in &mut players {
        if !build.is_changed() && !augments.is_changed() && book.is_some() && barrier.is_some() {
            continue;
        }
        let synchronize = |book: &mut SkillBook| {
            book.synchronize_with(
                &build.skills,
                |id| build.rank(id),
                build.stat("cooldown"),
                build.value("range").unwrap_or(1.0),
                &framework.evolutions,
                |id| {
                    augments
                        .get(id)
                        .and_then(|bound| framework.augments.get(bound.as_str()).map(skill_augment))
                },
            )
            .expect("validated skills")
        };
        let capacity = if let Some(mut book) = book {
            synchronize(&mut book);
            book.barrier_capacity()
        } else {
            let mut book = SkillBook::default();
            synchronize(&mut book);
            let capacity = book.barrier_capacity();
            commands.entity(entity).insert(book);
            capacity
        };
        if let Some(mut barrier) = barrier {
            barrier.configure(capacity);
        } else {
            let mut barrier = Barrier::default();
            barrier.configure(capacity);
            commands.entity(entity).insert(barrier);
        }
    }
}

impl SkillSpatialIndex for EnemySpatialIndex {
    fn candidates(&self, origin: Vec2, range: f32) -> impl Iterator<Item = Entity> {
        self.nearby(origin, range)
    }
}

pub fn apply_skill_hits(
    mut casts: MessageReader<SkillCastHit>,
    mut damage: MessageWriter<DamageMessage>,
    mut players: Query<(Entity, &mut Health), With<Player>>,
    mut healing: MessageWriter<survivors_gameplay::abilities::AbilityHealing>,
) {
    let mut stolen = 0.0;
    for cast in casts.read() {
        damage.write(DamageMessage {
            target: cast.hit.target,
            amount: cast.hit.damage,
            source: DamageSource::Skill {
                skill: cast.skill,
                duration_ms: (cast.hit.duration * 1000.0).round() as u32,
                damage_kind: cast.hit.damage_kind,
                status: cast.hit.status,
            },
        });
        stolen += cast.hit.damage * cast.hit.lifesteal.max(0.0);
    }
    if stolen > 0.0
        && let Ok((actor, mut health)) = players.single_mut()
    {
        let amount = health.heal(stolen);
        if amount > 0.0 {
            healing.write(survivors_gameplay::abilities::AbilityHealing { actor, amount });
        }
    }
}
