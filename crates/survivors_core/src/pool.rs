use bevy::prelude::*;

/// Use one inactive iterator for the whole spawning batch; commands are deferred.
/// The host owns the active budget and supplies a complete, reset gameplay bundle.
pub fn spawn_pooled<M: Component, B: Bundle>(
    commands: &mut Commands,
    available: &mut impl Iterator<Item = Entity>,
    bundle: B,
) -> Entity {
    if let Some(entity) = available.next() {
        commands.entity(entity).remove::<M>().insert(bundle);
        entity
    } else {
        commands.spawn(bundle).id()
    }
}

/// Removes the host-defined gameplay bundle while preserving presentation components.
pub fn release_pooled<M: Component + Default, B: Bundle>(commands: &mut Commands, entity: Entity) {
    commands.entity(entity).remove::<B>().insert(M::default());
}

/// Call after deferred releases have been applied. Only inactive entities may be supplied.
pub fn trim_pool(commands: &mut Commands, inactive: impl Iterator<Item = Entity>, retain: usize) {
    for entity in inactive.skip(retain) {
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Component, Default)]
    struct Inactive;

    #[derive(Component)]
    struct Active(u32);

    #[derive(Component)]
    struct Retained;

    #[test]
    fn batch_reuses_each_entity_once_and_allocates_the_remainder() {
        let mut world = World::new();
        let pooled = world.spawn((Inactive, Retained)).id();
        let mut available = [pooled].into_iter();
        let first = spawn_pooled::<Inactive, _>(&mut world.commands(), &mut available, Active(1));
        let second = spawn_pooled::<Inactive, _>(&mut world.commands(), &mut available, Active(2));
        world.flush();

        assert_eq!(first, pooled);
        assert_ne!(first, second);
        assert!(world.get::<Inactive>(first).is_none());
        assert!(world.get::<Retained>(first).is_some());
        assert_eq!(world.get::<Active>(first).unwrap().0, 1);
        assert_eq!(world.get::<Active>(second).unwrap().0, 2);
    }

    #[test]
    fn release_preserves_unlisted_components_and_trim_keeps_the_budget() {
        let mut world = World::new();
        let released = world.spawn((Active(1), Retained)).id();
        let excess = world.spawn(Inactive).id();
        let still_active = world.spawn(Active(2)).id();
        release_pooled::<Inactive, Active>(&mut world.commands(), released);
        world.flush();
        assert!(world.get::<Active>(released).is_none());
        assert!(world.get::<Inactive>(released).is_some());
        assert!(world.get::<Retained>(released).is_some());

        trim_pool(&mut world.commands(), [released, excess].into_iter(), 1);
        world.flush();
        assert!(world.get_entity(released).is_ok());
        assert!(world.get_entity(excess).is_err());
        assert!(world.get::<Active>(still_active).is_some());
    }
}
