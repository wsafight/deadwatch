use bevy::{prelude::*, transform::TransformSystems};

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PresentationSet {
    Policy,
    Animation,
    Audio,
    Proxies,
    Models,
    Sync,
    Camera,
    Feedback,
}

/// Orders presentation without owning the host's playing/pause policy.
pub struct PresentationSchedulePlugin;
impl Plugin for PresentationSchedulePlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            Update,
            (PresentationSet::Policy, PresentationSet::Animation).chain(),
        )
        .configure_sets(
            Update,
            PresentationSet::Audio.after(PresentationSet::Policy),
        )
        .configure_sets(
            PostUpdate,
            (
                PresentationSet::Proxies,
                PresentationSet::Models,
                PresentationSet::Sync,
                PresentationSet::Camera,
            )
                .chain()
                .before(TransformSystems::Propagate),
        )
        .configure_sets(
            PostUpdate,
            PresentationSet::Feedback.after(TransformSystems::Propagate),
        );
    }
}
#[cfg(any(feature = "view", feature = "audio", feature = "sprite-view"))]
pub(crate) fn register(app: &mut App) {
    if !app.is_plugin_added::<PresentationSchedulePlugin>() {
        app.add_plugins(PresentationSchedulePlugin);
    }
}
