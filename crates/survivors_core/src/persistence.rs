use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read, Write},
    marker::PhantomData,
    path::{Path, PathBuf},
};

pub trait SaveSchema: Serialize + DeserializeOwned {
    const ID: &'static str;
    const VERSION: u32;
    fn validate(&self) -> Result<(), String>;
    fn migrate(version: u32, value: Value) -> Result<Value, String> {
        if version == Self::VERSION {
            Ok(value)
        } else {
            Err(format!("unsupported save version: {version}"))
        }
    }
}

pub struct SaveStore<T> {
    path: PathBuf,
    marker: PhantomData<T>,
}
pub struct LoadedSave<T> {
    pub value: T,
    pub recovered: bool,
}

impl<T: SaveSchema> SaveStore<T> {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            marker: PhantomData,
        }
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    fn backup(&self) -> PathBuf {
        self.path.with_extension("backup.json")
    }
    fn decode(path: &Path) -> io::Result<T> {
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take(16 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > 16 * 1024 * 1024 {
            return Err(invalid("save exceeds 16 MiB"));
        }
        let envelope: Value = serde_json::from_slice(&bytes).map_err(invalid)?;
        if envelope.get("schema").and_then(Value::as_str) != Some(T::ID) {
            return Err(invalid("save schema mismatch"));
        }
        let version = envelope
            .get("version")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .ok_or_else(|| invalid("missing version"))?;
        if version > T::VERSION {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "save was created by a newer version",
            ));
        }
        let payload = envelope
            .get("payload")
            .cloned()
            .ok_or_else(|| invalid("missing payload"))?;
        let migrated = T::migrate(version, payload).map_err(invalid)?;
        let value: T = serde_json::from_value(migrated).map_err(invalid)?;
        value.validate().map_err(invalid)?;
        Ok(value)
    }
    pub fn load(&self) -> io::Result<LoadedSave<T>> {
        match Self::decode(&self.path) {
            Ok(value) => Ok(LoadedSave {
                value,
                recovered: false,
            }),
            Err(primary) if primary.kind() == io::ErrorKind::Unsupported => Err(primary),
            Err(primary) => Self::decode(&self.backup())
                .map(|value| LoadedSave {
                    value,
                    recovered: true,
                })
                .map_err(|backup| {
                    if backup.kind() == io::ErrorKind::Unsupported
                        || (primary.kind() == io::ErrorKind::NotFound
                            && backup.kind() != io::ErrorKind::NotFound)
                    {
                        backup
                    } else {
                        primary
                    }
                }),
        }
    }
    pub fn save(&self, value: &T) -> io::Result<()> {
        if let Err(error) = self.load()
            && error.kind() == io::ErrorKind::Unsupported
        {
            return Err(error);
        }
        value.validate().map_err(invalid)?;
        let bytes = serde_json::to_vec_pretty(
            &json!({ "schema": T::ID, "version": T::VERSION, "payload": value }),
        )
        .map_err(invalid)?;
        if bytes.len() > 16 * 1024 * 1024 {
            return Err(invalid("save exceeds 16 MiB"));
        }
        if Self::decode(&self.path).is_ok() {
            atomic_write(&self.backup(), &fs::read(&self.path)?)?;
        }
        atomic_write(&self.path, &bytes)
    }
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|error| error.error)?;
    #[cfg(unix)]
    fs::File::open(parent)?.sync_all()?;
    Ok(())
}

fn invalid(error: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Serialize, serde::Deserialize)]
    struct Data {
        value: u32,
    }
    impl SaveSchema for Data {
        const ID: &'static str = "test";
        const VERSION: u32 = 1;
        fn validate(&self) -> Result<(), String> {
            Ok(())
        }
    }
    #[test]
    fn corrupt_primary_recovers_previous_valid_save() {
        let directory = tempfile::tempdir().unwrap();
        let store = SaveStore::<Data>::new(directory.path().join("save.json"));
        store.save(&Data { value: 1 }).unwrap();
        store.save(&Data { value: 2 }).unwrap();
        fs::write(store.path(), b"broken").unwrap();
        let recovered = store.load().unwrap();
        assert!(recovered.recovered);
        assert_eq!(recovered.value.value, 1);
    }
    #[test]
    fn newer_backup_is_protected_even_without_primary() {
        let directory = tempfile::tempdir().unwrap();
        let store = SaveStore::<Data>::new(directory.path().join("save.json"));
        let newer = serde_json::to_vec(&json!({"schema":"test","version":2,"payload":{"value":9}}))
            .unwrap();
        fs::write(store.backup(), &newer).unwrap();
        assert!(matches!(store.load(),Err(error) if error.kind()==io::ErrorKind::Unsupported));
        assert!(
            matches!(store.save(&Data { value:1 }),Err(error) if error.kind()==io::ErrorKind::Unsupported)
        );
        assert_eq!(fs::read(store.backup()).unwrap(), newer);
        assert!(!store.path().exists());
    }
    #[test]
    fn missing_primary_does_not_hide_a_corrupt_existing_backup() {
        let directory = tempfile::tempdir().unwrap();
        let store = SaveStore::<Data>::new(directory.path().join("save.json"));
        fs::write(store.backup(), b"invalid backup").unwrap();
        assert!(matches!(store.load(), Err(error) if error.kind() == io::ErrorKind::InvalidData));
    }
}
