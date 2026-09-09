use bevy::prelude::Resource;
use survivors_core::{SaveSchema, SaveStore};

/// Read-only public access, clone/validate/persist/commit mutations. Errors freeze writes
/// because a filesystem error after rename can leave the disk commit outcome uncertain.
#[derive(Resource)]
pub struct StoredProfile<T: Send + Sync + 'static> {
    value: T,
    store: Option<SaveStore<T>>,
    error: Option<String>,
    blocked: bool,
    memory: bool,
    saves: u64,
}
impl<T: SaveSchema + Clone + Send + Sync + 'static> StoredProfile<T> {
    pub fn load(store: Option<SaveStore<T>>, fallback: T) -> Self {
        let mut result = Self {
            value: fallback,
            store,
            error: None,
            blocked: false,
            memory: false,
            saves: 0,
        };
        match result.store.as_ref().map(SaveStore::load) {
            Some(Ok(loaded)) => {
                result.value = loaded.value;
                if loaded.recovered {
                    result.error = Some("Recovered backup profile".into());
                }
            }
            Some(Err(error)) if error.kind() == std::io::ErrorKind::NotFound => {}
            Some(Err(error)) => result.block(error.to_string()),
            None => result.block("Profile directory unavailable".into()),
        }
        result
    }
    /// Explicit storage-free host. Never silently selected when disk persistence fails.
    pub fn memory(value: T) -> Self {
        Self {
            value,
            store: None,
            error: None,
            blocked: false,
            memory: true,
            saves: 0,
        }
    }
    pub fn data(&self) -> &T {
        &self.value
    }
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
    pub fn writable(&self) -> bool {
        !self.blocked
    }
    pub fn saves(&self) -> u64 {
        self.saves
    }
    pub fn path(&self) -> Option<&std::path::Path> {
        self.store.as_ref().map(SaveStore::path)
    }
    pub fn save(&mut self) -> Result<(), String> {
        self.transact(|_| Ok(()))
    }
    pub fn block(&mut self, error: String) {
        self.error = Some(error);
        self.blocked = true;
    }
    pub fn report(&mut self, error: String) {
        self.error = Some(error);
    }
    /// In-memory only. Used for device settings that must not create or rewrite save slots.
    pub fn patch_local(&mut self, update: impl FnOnce(&mut T)) {
        update(&mut self.value);
    }
    pub fn transact<R>(
        &mut self,
        update: impl FnOnce(&mut T) -> Result<R, String>,
    ) -> Result<R, String> {
        if self.blocked {
            return Err(self.error.clone().unwrap_or("Profile is read-only".into()));
        }
        let mut candidate = self.value.clone();
        let result =
            match update(&mut candidate).and_then(|value| candidate.validate().map(|()| value)) {
                Ok(value) => value,
                Err(error) => {
                    self.error = Some(error.clone());
                    return Err(error);
                }
            };
        if !self.memory {
            let saved = self
                .store
                .as_ref()
                .ok_or("Profile directory unavailable".to_owned())
                .and_then(|store| store.save(&candidate).map_err(|e| e.to_string()));
            if let Err(error) = saved {
                self.block(error.clone());
                return Err(error);
            }
        }
        self.value = candidate;
        self.saves = self.saves.saturating_add(1);
        self.error = None;
        Ok(result)
    }
}
