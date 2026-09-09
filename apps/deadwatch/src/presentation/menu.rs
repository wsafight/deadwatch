use super::{CAMERA_OFFSET, WorldCamera, adapters};
use crate::app_state::GameState;
use bevy::{gltf::GltfAssetLabel, prelude::*, world_serialization::WorldInstanceReady};
use survivors_gameplay::metagame::MetaView;

pub(super) struct MenuScenePlugin;
impl Plugin for MenuScenePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (sync_preview, visibility).chain());
    }
}

#[derive(Component)]
struct MenuPreview;
#[derive(Component)]
struct PreviewAnimation;
#[derive(Resource)]
struct MenuModel(Handle<Gltf>);

fn sync_preview(
    view: Res<MetaView>,
    server: Res<AssetServer>,
    mut commands: Commands,
    previews: Query<Entity, With<MenuPreview>>,
    mut current: Local<String>,
) {
    let path = adapters::player_model_path(view.selected.as_str());
    if path == current.as_str() && !previews.is_empty() {
        return;
    }
    current.clear();
    current.push_str(path);
    for entity in &previews {
        commands.entity(entity).despawn();
    }
    spawn_preview(&mut commands, &server, path);
}

fn spawn_preview(commands: &mut Commands, server: &AssetServer, path: &'static str) {
    commands.insert_resource(MenuModel(server.load(path)));
    commands
        .spawn((
            MenuPreview,
            WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(path))),
            Transform::from_xyz(260.0, 0.0, 70.0)
                .with_scale(Vec3::splat(210.0))
                .with_rotation(Quat::from_rotation_y(-0.35)),
            Visibility::Hidden,
        ))
        .observe(animate_preview);
}

fn animate_preview(
    ready: On<WorldInstanceReady>,
    models: Res<Assets<Gltf>>,
    model: Res<MenuModel>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    children: Query<&Children>,
    mut players: Query<&mut AnimationPlayer>,
    mut commands: Commands,
) {
    let Some(clip) = models
        .get(&model.0)
        .and_then(|gltf| gltf.named_animations.get("Idle"))
    else {
        return;
    };
    let (graph, node) = AnimationGraph::from_clip(clip.clone());
    let graph = graphs.add(graph);
    for entity in children.iter_descendants(ready.entity) {
        if let Ok(mut player) = players.get_mut(entity) {
            player.play(node).repeat();
            commands
                .entity(entity)
                .insert((AnimationGraphHandle(graph.clone()), PreviewAnimation));
        }
    }
}

#[allow(clippy::type_complexity)]
fn visibility(
    state: Res<State<GameState>>,
    mut previews: Query<&mut Visibility, With<MenuPreview>>,
    mut cameras: Query<&mut Transform, With<WorldCamera>>,
    mut animations: Query<&mut AnimationPlayer, With<PreviewAnimation>>,
    mut scenery: Query<&mut Visibility, (With<super::map::MapScenery>, Without<MenuPreview>)>,
) {
    for mut visibility in &mut scenery {
        visibility.set_if_neq(if *state.get() == GameState::Menu {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    for mut animation in &mut animations {
        if *state.get() == GameState::Menu {
            animation.resume_all();
        } else {
            animation.pause_all();
        }
    }
    for mut visibility in &mut previews {
        visibility.set_if_neq(if *state.get() == GameState::Menu {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }
    if state.is_changed() && *state.get() == GameState::Menu {
        for mut camera in &mut cameras {
            *camera = Transform::from_translation(CAMERA_OFFSET).looking_at(Vec3::ZERO, Vec3::Y);
        }
    }
}
