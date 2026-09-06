use bevy::{prelude::*, state::app::StatesPlugin};
use serde::{Deserialize, Serialize};
use survivors_core::{RunRng, SaveSchema};
use survivors_gameplay::{
    builds::{BuildCatalog, BuildState, BuildsPlugin, ChooseUpgrade, UpgradeChoice, UpgradeOffer},
    loadouts::{Arsenal, WeaponCatalog},
    metagame::{MetaCatalog, MetaProgress, MetaRequest, MetagamePlugin, RunOutcome, StoredProfile},
    session::{SessionCommand, SessionPlugin, SessionRequest},
};

#[derive(Deserialize)]
struct Content {
    metagame: MetaCatalog,
    builds: BuildCatalog,
    weapons: WeaponCatalog,
}
#[derive(Clone, Serialize, Deserialize)]
struct ProfileData {
    progress: MetaProgress,
}
impl SaveSchema for ProfileData {
    const ID: &'static str = "framework-host-profile";
    const VERSION: u32 = 1;
    fn validate(&self) -> Result<(), String> {
        self.progress.validate()
    }
}
type Profile = StoredProfile<ProfileData>;

fn main() -> Result<(), String> {
    let content: Content =
        ron::from_str(include_str!("../content.ron")).map_err(|e| e.to_string())?;
    content.metagame.validate()?;
    content.builds.validate()?;
    let arsenal = Arsenal::new(&content.weapons)?;
    assert_eq!(arsenal.level(&content.weapons.weapons[0]), 1);
    let mut profile = Profile::memory(ProfileData {
        progress: MetaProgress::new(content.metagame.default_loadout.clone()),
    });
    let run = profile.transact(|p| p.progress.reserve_run())?;
    let first = profile.data().progress.snapshot(&content.metagame)?;
    let mut build = BuildState::new(content.builds, &first.effects)?;
    let mut offer = UpgradeOffer::default();
    offer.roll(
        build
            .catalog()
            .upgrades
            .iter()
            .map(|u| UpgradeChoice::Passive(u.id.clone())),
        3,
        &mut RunRng::new(7),
    )?;
    if let Some(choice) = offer.options().first().cloned() {
        let request = ChooseUpgrade {
            revision: offer.revision(),
            choice,
        };
        if offer.accepts(&request)
            && let UpgradeChoice::Passive(id) = request.choice
        {
            build.upgrade(id.as_str())?;
            offer.clear()?;
        }
    }
    profile.transact(|p| {
        p.progress.settle(
            &content.metagame,
            run,
            &RunOutcome {
                won: true,
                metrics: [("score".parse()?, 20)].into(),
            },
        )
    })?;

    // In-memory by design. A disk host supplies SaveStore to StoredProfile::load.
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        StatesPlugin,
        SessionPlugin,
        MetagamePlugin,
        BuildsPlugin,
    ))
    .insert_resource(profile)
    .insert_resource(content.metagame)
    .add_systems(Update, purchase);
    app.world_mut()
        .write_message(SessionRequest(SessionCommand::Pause));
    app.world_mut()
        .write_message(MetaRequest::Purchase("reserve".parse()?));
    app.update();
    let progress = &app.world().resource::<Profile>().data().progress;
    assert_eq!(progress.rank("reserve"), 1);
    let next = progress.snapshot(app.world().resource::<MetaCatalog>())?;
    assert_ne!(first.effects, next.effects);
    Ok(())
}

fn purchase(
    mut requests: MessageReader<MetaRequest>,
    mut profile: ResMut<Profile>,
    catalog: Res<MetaCatalog>,
    state: Res<State<survivors_gameplay::session::RunState>>,
) {
    for request in requests.read() {
        if state.get().permits_profile_changes() {
            profile
                .transact(|p| p.progress.apply(&catalog, request))
                .expect("valid demo purchase");
        }
    }
}
