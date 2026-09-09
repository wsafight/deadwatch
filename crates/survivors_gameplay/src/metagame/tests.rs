use super::*;
use crate::content::ContentId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use survivors_core::SaveSchema;

fn id(value: &str) -> ContentId {
    value.parse().unwrap()
}
fn catalog() -> MetaCatalog {
    MetaCatalog {
        version: 1,
        currency: id("credits"),
        counters: vec![id("runs"), id("wins"), id("kills")],
        default_loadout: id("starter"),
        loadouts: vec![LoadoutDefinition {
            id: id("starter"),
            name: "Starter".into(),
            requirement: Requirement::Always,
            effects: vec![],
            starting_weapons: vec![],
            starting_skills: vec![],
        }],
        upgrades: vec![PermanentUpgrade {
            id: id("upgrade"),
            name: "Upgrade".into(),
            max_rank: 2,
            first_cost: 5,
            cost_increment: 5,
            requirement: Requirement::Always,
            effects: vec![],
        }],
        rewards: RewardDefinition {
            run_counter: id("runs"),
            victory_counter: id("wins"),
            metric: id("kills"),
            units_per_credit: 10,
            defeat_credits: 5,
            victory_credits: 50,
        },
    }
}
#[test]
fn settlement_and_purchase_are_atomic_and_duplicates_fail() {
    let catalog = catalog();
    let mut progress = MetaProgress::new(id("starter"));
    let before = progress.clone();
    assert!(
        progress
            .apply(&catalog, &MetaRequest::Purchase(id("upgrade")))
            .is_err()
    );
    assert_eq!(progress, before);
    let run = progress.reserve_run().unwrap();
    let outcome = RunOutcome {
        won: false,
        metrics: BTreeMap::from([(id("kills"), 20)]),
    };
    assert_eq!(progress.settle(&catalog, run, &outcome).unwrap().credits, 7);
    let settled = progress.clone();
    assert!(progress.settle(&catalog, run, &outcome).is_err());
    assert_eq!(progress, settled);
    progress
        .apply(&catalog, &MetaRequest::Purchase(id("upgrade")))
        .unwrap();
    assert_eq!(progress.credits(), 2);
    assert_eq!(progress.rank("upgrade"), 1);
    assert_eq!(progress.counter("runs"), 1);
}
#[test]
fn unknown_ids_and_cyclic_prerequisites_are_rejected() {
    let mut catalog = catalog();
    catalog.upgrades[0].requirement = Requirement::Rank {
        id: id("upgrade"),
        at_least: 1,
    };
    assert!(catalog.validate().is_err());
    catalog.upgrades[0].requirement = Requirement::Counter {
        id: id("missing"),
        at_least: 1,
    };
    assert!(catalog.validate().is_err());
}
#[test]
fn reserving_a_new_run_expires_old_receipts() {
    let mut progress = MetaProgress::new(id("starter"));
    let old = progress.reserve_run().unwrap();
    let current = progress.reserve_run().unwrap();
    let outcome = RunOutcome {
        won: false,
        metrics: BTreeMap::new(),
    };
    assert!(progress.settle(&catalog(), old, &outcome).is_err());
    assert!(progress.settle(&catalog(), current, &outcome).is_ok());
}
#[derive(Clone, Serialize, Deserialize)]
struct Data {
    value: u32,
}
impl SaveSchema for Data {
    const ID: &'static str = "memory-test";
    const VERSION: u32 = 1;
    fn validate(&self) -> Result<(), String> {
        if self.value > 10 {
            Err("invalid".into())
        } else {
            Ok(())
        }
    }
}
#[test]
fn rejected_transactions_do_not_change_the_visible_profile() {
    let mut store = StoredProfile::memory(Data { value: 2 });
    assert!(
        store
            .transact(|d| {
                d.value = 20;
                Ok(())
            })
            .is_err()
    );
    assert_eq!(store.data().value, 2);
    store.block("read-only".into());
    assert!(
        store
            .transact(|d| {
                d.value = 3;
                Ok(())
            })
            .is_err()
    );
    assert_eq!(store.data().value, 2);
}

#[derive(Clone, Serialize, Deserialize)]
struct Account {
    progress: MetaProgress,
}
impl SaveSchema for Account {
    const ID: &'static str = "metagame-regression";
    const VERSION: u32 = 1;
    fn validate(&self) -> Result<(), String> {
        self.progress.validate()
    }
}
#[test]
fn settlement_watermark_survives_disk_reload() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("profile.json");
    let initial = Account {
        progress: MetaProgress::new(id("starter")),
    };
    let mut profile =
        StoredProfile::load(Some(survivors_core::SaveStore::new(&path)), initial.clone());
    let run = profile.transact(|p| p.progress.reserve_run()).unwrap();
    let outcome = RunOutcome {
        won: true,
        metrics: BTreeMap::new(),
    };
    profile
        .transact(|p| p.progress.settle(&catalog(), run, &outcome))
        .unwrap();
    let mut reloaded = StoredProfile::load(Some(survivors_core::SaveStore::new(&path)), initial);
    assert!(
        reloaded
            .transact(|p| p.progress.settle(&catalog(), run, &outcome))
            .is_err()
    );
    assert_eq!(reloaded.data().progress.credits(), 50);
    assert_eq!(reloaded.data().progress.counter("wins"), 1);
}
#[test]
fn storage_failure_freezes_writes_without_committing_memory() {
    let directory = tempfile::tempdir().unwrap();
    let parent = directory.path().join("parent");
    let store = survivors_core::SaveStore::new(parent.join("profile.json"));
    let mut profile = StoredProfile::load(Some(store), Data { value: 2 });
    std::fs::write(&parent, b"not a directory").unwrap();
    assert!(
        profile
            .transact(|p| {
                p.value = 3;
                Ok(())
            })
            .is_err()
    );
    assert_eq!(profile.data().value, 2);
    assert!(!profile.writable());
}
#[test]
fn overflowing_rewards_leave_progress_and_receipt_unchanged() {
    let mut catalog = catalog();
    catalog.rewards.victory_credits = u64::MAX;
    let mut progress = MetaProgress::new(id("starter"));
    let run = progress.reserve_run().unwrap();
    let before = progress.clone();
    let outcome = RunOutcome {
        won: true,
        metrics: [(id("kills"), 10)].into(),
    };
    assert!(progress.settle(&catalog, run, &outcome).is_err());
    assert_eq!(progress, before);
}

#[test]
fn grants_and_explicit_id_migration_keep_owned_progress() {
    let mut catalog = catalog();
    catalog.loadouts.push(LoadoutDefinition {
        id: id("hero"),
        name: "Hero".into(),
        requirement: Requirement::Counter {
            id: id("wins"),
            at_least: 99,
        },
        effects: vec![],
        starting_weapons: vec![],
        starting_skills: vec![],
    });
    catalog.validate().unwrap();
    let mut progress = MetaProgress::new(id("starter"));
    assert!(!progress.unlocked(&catalog, "hero"));
    progress.grant(id("hero")).unwrap();
    progress
        .apply(&catalog, &MetaRequest::Select(id("hero")))
        .unwrap();
    let run = progress.reserve_run().unwrap();
    progress
        .settle(
            &catalog,
            run,
            &RunOutcome {
                won: false,
                metrics: [(id("kills"), 20)].into(),
            },
        )
        .unwrap();
    progress
        .apply(&catalog, &MetaRequest::Purchase(id("upgrade")))
        .unwrap();
    progress
        .remap_ids(&crate::content::ContentMigration {
            aliases: [(id("upgrade"), id("might"))].into(),
        })
        .unwrap();
    assert_eq!(progress.rank("might"), 1);
    assert_eq!(progress.rank("upgrade"), 0);
    assert_eq!(progress.selected().as_str(), "hero");
}
