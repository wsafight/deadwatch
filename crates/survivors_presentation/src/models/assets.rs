use bevy::{asset::LoadState, prelude::*};
use survivors_core::{ValidationError, validate_range};

/// Startup snapshot. Indices stay stable for the session; not catalog hot reload.
#[derive(Resource, Default)]
pub struct ModelCatalog(pub Vec<ModelSource>);
#[derive(Clone)]
pub struct ModelSource {
    pub path: String,
    /// Idle, moving, death clips, in that order.
    pub animations: [String; 3],
    pub scale: f32,
}
impl ModelSource {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.path.trim().is_empty() || self.animations.iter().any(|name| name.trim().is_empty())
        {
            return Err(ValidationError::new(
                "model.source",
                "path and clip names must not be empty",
            ));
        }
        validate_range("model.scale", self.scale, f32::MIN_POSITIVE..=f32::MAX)
    }
}
#[derive(Resource)]
pub struct ModelPolicy {
    pub max_rigs: usize,
    pub interval: f32,
    pub max_attachments: usize,
    pub attach_distance: f32,
    pub detach_distance: f32,
}
impl Default for ModelPolicy {
    fn default() -> Self {
        Self {
            max_rigs: 48,
            interval: 0.2,
            max_attachments: 8,
            attach_distance: 700.0,
            detach_distance: 800.0,
        }
    }
}
impl ModelPolicy {
    pub fn validate(&self) -> Result<(), ValidationError> {
        validate_range(
            "model.interval",
            self.interval,
            f32::MIN_POSITIVE..=f32::MAX,
        )?;
        validate_range(
            "model.attach_distance",
            self.attach_distance,
            0.0..=f32::MAX.sqrt(),
        )?;
        validate_range(
            "model.detach_distance",
            self.detach_distance,
            self.attach_distance..=f32::MAX.sqrt(),
        )
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelLoadState {
    Loading,
    Ready,
    Failed(String),
}
#[derive(Resource, Default)]
pub struct ModelLoadReport {
    states: Vec<ModelLoadState>,
}
impl ModelLoadReport {
    pub fn states(&self) -> &[ModelLoadState] {
        &self.states
    }
}
#[derive(Message, Debug, Clone)]
pub struct ModelLoadChanged {
    pub index: usize,
    pub state: ModelLoadState,
}
#[derive(Resource)]
pub struct ActorAssets {
    files: Vec<Option<Handle<Gltf>>>,
    pub(super) ready: Vec<Option<Rig>>,
    sources: Vec<ModelSource>,
}
#[derive(Clone)]
pub(super) struct Rig {
    pub scene: Handle<bevy::world_serialization::WorldAsset>,
    pub graph: Handle<AnimationGraph>,
    pub nodes: Vec<AnimationNodeIndex>,
    pub scale: f32,
}
pub fn setup(
    mut commands: Commands,
    server: Res<AssetServer>,
    catalog: Res<ModelCatalog>,
    mut report: ResMut<ModelLoadReport>,
    mut changes: MessageWriter<ModelLoadChanged>,
) {
    let mut files = Vec::with_capacity(catalog.0.len());
    report.states.clear();
    for (index, source) in catalog.0.iter().enumerate() {
        let state = match source.validate() {
            Ok(()) => {
                files.push(Some(server.load(source.path.clone())));
                ModelLoadState::Loading
            }
            Err(error) => {
                files.push(None);
                ModelLoadState::Failed(error.to_string())
            }
        };
        report.states.push(state.clone());
        changes.write(ModelLoadChanged { index, state });
    }
    commands.insert_resource(ActorAssets {
        files,
        ready: vec![None; catalog.0.len()],
        sources: catalog.0.clone(),
    });
}
pub fn prepare(
    mut assets: ResMut<ActorAssets>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut report: ResMut<ModelLoadReport>,
    mut changes: MessageWriter<ModelLoadChanged>,
) {
    for index in 0..assets.files.len() {
        if report.states[index] != ModelLoadState::Loading {
            continue;
        }
        let Some(handle) = &assets.files[index] else {
            continue;
        };
        let result = if let Some(gltf) = gltfs.get(handle) {
            Some(prepare_rig(gltf, &assets.sources[index], &mut graphs))
        } else if let LoadState::Failed(error) = server.load_state(handle.id()) {
            Some(Err(error.to_string()))
        } else {
            None
        };
        let Some(result) = result else {
            continue;
        };
        let state = match result {
            Ok(rig) => {
                assets.ready[index] = Some(rig);
                ModelLoadState::Ready
            }
            Err(error) => ModelLoadState::Failed(error),
        };
        report.states[index] = state.clone();
        changes.write(ModelLoadChanged { index, state });
    }
}
fn prepare_rig(
    gltf: &Gltf,
    source: &ModelSource,
    graphs: &mut Assets<AnimationGraph>,
) -> Result<Rig, String> {
    let scene = gltf.scenes.first().ok_or("model contains no scene")?;
    let clips = source
        .animations
        .iter()
        .map(|name| {
            gltf.named_animations
                .get(name.as_str())
                .cloned()
                .ok_or_else(|| format!("missing animation: {name}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (graph, nodes) = AnimationGraph::from_clips(clips);
    Ok(Rig {
        scene: scene.clone(),
        graph: graphs.add(graph),
        nodes,
        scale: source.scale,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_animation_fails_without_allocating_a_graph() {
        let gltf = Gltf {
            scenes: vec![Handle::default()],
            named_scenes: default(),
            meshes: default(),
            named_meshes: default(),
            materials: default(),
            named_materials: default(),
            nodes: default(),
            named_nodes: default(),
            skins: default(),
            named_skins: default(),
            default_scene: None,
            animations: default(),
            named_animations: default(),
            source: None,
        };
        let source = ModelSource {
            path: "actor.glb".into(),
            animations: ["idle", "run", "death"].map(str::to_owned),
            scale: 1.0,
        };
        let mut graphs = Assets::<AnimationGraph>::default();
        let result = prepare_rig(&gltf, &source, &mut graphs);
        assert!(matches!(result, Err(error) if error == "missing animation: idle"));
        assert_eq!(graphs.len(), 0);
    }
    #[test]
    fn policy_rejects_invalid_hysteresis_and_time() {
        let mut policy = ModelPolicy::default();
        assert!(policy.validate().is_ok());
        policy.detach_distance = 1.0;
        assert!(policy.validate().is_err());
        policy = ModelPolicy::default();
        policy.interval = f32::NAN;
        assert!(policy.validate().is_err());
    }
}
