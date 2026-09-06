use super::StoredProfile;
use std::{collections::HashSet, io::ErrorKind, path::PathBuf};
use survivors_core::{SaveSchema, SaveStore};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotStatus {
    Empty,
    Ready,
    Recovered,
    Blocked,
}

pub struct SlotPreview<T> {
    pub status: SlotStatus,
    pub data: Option<T>,
    pub error: Option<String>,
}

/// Host-named slots with read-only inspection. Opening an empty slot never writes it.
/// Selection, content-specific validation and lifecycle policy belong to the host.
pub struct ProfileSlots<T> {
    stores: Vec<SaveStore<T>>,
}

impl<T: SaveSchema + Clone + Send + Sync + 'static> ProfileSlots<T> {
    pub fn new(paths: impl IntoIterator<Item = PathBuf>) -> Result<Self, String> {
        let paths: Vec<_> = paths.into_iter().collect();
        if paths.is_empty() {
            return Err("at least one profile slot is required".into());
        }
        let mut occupied = HashSet::new();
        for path in &paths {
            if path.file_name().is_none()
                || !occupied.insert(path.clone())
                || !occupied.insert(path.with_extension("backup.json"))
            {
                return Err("profile and backup paths must be distinct".into());
            }
        }
        Ok(Self {
            stores: paths.into_iter().map(SaveStore::new).collect(),
        })
    }

    pub fn inspect(&self) -> Vec<SlotPreview<T>> {
        self.stores
            .iter()
            .map(|store| match store.load() {
                Ok(loaded) => SlotPreview {
                    status: if loaded.recovered {
                        SlotStatus::Recovered
                    } else {
                        SlotStatus::Ready
                    },
                    data: Some(loaded.value),
                    error: None,
                },
                Err(error) if error.kind() == ErrorKind::NotFound => SlotPreview {
                    status: SlotStatus::Empty,
                    data: None,
                    error: None,
                },
                Err(error) => SlotPreview {
                    status: SlotStatus::Blocked,
                    data: None,
                    error: Some(error.to_string()),
                },
            })
            .collect()
    }

    /// Reload from disk, not a cached preview, before changing the active profile.
    pub fn open(&self, index: usize, fallback: T) -> Result<StoredProfile<T>, String> {
        let store = self.stores.get(index).ok_or("unknown profile slot")?;
        Ok(StoredProfile::load(
            Some(SaveStore::new(store.path())),
            fallback,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};
    #[derive(Clone, Serialize, Deserialize)]
    struct Data(u32);
    impl SaveSchema for Data {
        const ID: &'static str = "slots-test";
        const VERSION: u32 = 1;
        fn validate(&self) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn inspection_is_read_only_and_slots_are_isolated() {
        let dir = tempfile::tempdir().unwrap();
        let paths = [
            dir.path().join("profile.json"),
            dir.path().join("profile-2.json"),
        ];
        let slots = ProfileSlots::new(paths.clone()).unwrap();
        assert!(
            slots
                .inspect()
                .iter()
                .all(|p| p.status == SlotStatus::Empty)
        );
        let mut first = slots.open(0, Data(3)).unwrap();
        assert!(!paths[0].exists());
        first.save().unwrap();
        let mut second = slots.open(1, Data(7)).unwrap();
        second.save().unwrap();
        first
            .transact(|data| {
                data.0 = 9;
                Ok(())
            })
            .unwrap();
        assert_eq!(slots.open(0, Data(0)).unwrap().data().0, 9);
        assert_eq!(slots.open(1, Data(0)).unwrap().data().0, 7);
        assert!(slots.open(2, Data(0)).is_err());
    }

    #[test]
    fn invalid_and_future_slots_are_not_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        let slots = ProfileSlots::new([path.clone()]).unwrap();
        for bytes in [
            b"broken".as_slice(),
            br#"{"schema":"slots-test","version":2,"payload":5}"#,
        ] {
            std::fs::write(&path, bytes).unwrap();
            assert_eq!(slots.inspect()[0].status, SlotStatus::Blocked);
            assert!(slots.open(0, Data(0)).unwrap().save().is_err());
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
    }

    #[test]
    fn recovered_backup_is_visible_and_backup_collisions_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        let slots = ProfileSlots::new([path.clone()]).unwrap();
        let mut first = slots.open(0, Data(3)).unwrap();
        first.save().unwrap();
        first.save().unwrap();
        std::fs::write(&path, b"broken").unwrap();
        assert_eq!(slots.inspect()[0].status, SlotStatus::Recovered);
        assert_eq!(slots.open(0, Data(0)).unwrap().data().0, 3);
        assert!(
            ProfileSlots::<Data>::new([path.clone(), path.with_extension("backup.json")]).is_err()
        );
    }
}
