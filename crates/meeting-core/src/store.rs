//! Persistence behind a trait, so the JSON file can later be swapped for a database
//! without touching meeting or settings behavior.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use thiserror::Error;

use crate::data::Data;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("could not read or write stored data: {0}")]
    Io(#[from] io::Error),
    /// The stored data exists but cannot be understood. It is left untouched on disk.
    #[error("stored data at {} could not be loaded: {reason}", .path.display())]
    Corrupt { path: PathBuf, reason: String },
}

pub trait Store: Send {
    /// A store with nothing in it yet loads as empty `Data`, not as an error.
    fn load(&self) -> Result<Data, StoreError>;
    fn save(&self, data: &Data) -> Result<(), StoreError>;
}

/// Whole data set in one JSON file, rewritten atomically on every save.
#[derive(Debug, Clone)]
pub struct JsonStore {
    path: PathBuf,
}

impl JsonStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn temp_path(&self) -> PathBuf {
        let mut name = self.path.file_name().unwrap_or_default().to_os_string();
        name.push(".tmp");
        self.path.with_file_name(name)
    }
}

impl Store for JsonStore {
    fn load(&self) -> Result<Data, StoreError> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Data::default()),
            Err(e) => return Err(e.into()),
        };
        serde_json::from_slice(&bytes).map_err(|e| StoreError::Corrupt {
            path: self.path.clone(),
            reason: e.to_string(),
        })
    }

    /// Writes to a temp file, flushes it to disk, then renames over the real file, so an
    /// interrupted save leaves either the old or the new complete file, never a partial one.
    fn save(&self, data: &Data) -> Result<(), StoreError> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = self.temp_path();
        let json = serde_json::to_vec_pretty(data).map_err(io::Error::other)?;
        {
            let mut file = File::create(&tmp)?;
            file.write_all(&json)?;
            file.sync_all()?;
        }
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

/// In-memory store for tests and as a reference implementation of the contract.
#[derive(Debug, Default)]
pub struct MemoryStore {
    data: Mutex<Data>,
}

impl MemoryStore {
    pub fn with(data: Data) -> Self {
        Self {
            data: Mutex::new(data),
        }
    }
}

impl Store for MemoryStore {
    fn load(&self) -> Result<Data, StoreError> {
        Ok(self.data.lock().expect("store mutex poisoned").clone())
    }

    fn save(&self, data: &Data) -> Result<(), StoreError> {
        *self.data.lock().expect("store mutex poisoned") = data.clone();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::Cents;

    const MIN: i64 = 60_000;

    fn temp_store() -> (tempfile::TempDir, JsonStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonStore::new(dir.path().join("data.json"));
        (dir, store)
    }

    fn sample() -> Data {
        let mut d = Data::default();
        let junior = d.add_grade("Junior", Cents(6_000)).unwrap().id;
        let id = d
            .start_meeting("Weekly sync", "notes", &[(junior, 2)], 0)
            .unwrap();
        d.meeting_mut(id).unwrap().pause(10 * MIN).unwrap();
        d
    }

    #[test]
    fn missing_file_loads_empty_and_is_not_created_by_load() {
        let (_dir, store) = temp_store();
        assert_eq!(store.load().unwrap(), Data::default());
        assert!(!store.path().exists());
    }

    #[test]
    fn save_then_load_round_trips() {
        let (_dir, store) = temp_store();
        let data = sample();
        store.save(&data).unwrap();
        assert_eq!(store.load().unwrap(), data);
    }

    #[test]
    fn save_creates_missing_parent_directories() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonStore::new(dir.path().join("a").join("b").join("data.json"));
        store.save(&sample()).unwrap();
        assert!(store.path().exists());
    }

    #[test]
    fn successful_save_leaves_no_temp_file() {
        let (dir, store) = temp_store();
        store.save(&sample()).unwrap();
        store.save(&Data::default()).unwrap();
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, ["data.json"]);
    }

    #[test]
    fn stale_temp_file_from_an_interrupted_save_does_not_affect_load() {
        let (_dir, store) = temp_store();
        let data = sample();
        store.save(&data).unwrap();
        // simulate a crash mid-save: a half-written temp file next to the good file
        fs::write(store.temp_path(), b"{\"schema_ver").unwrap();
        assert_eq!(store.load().unwrap(), data);
        // and the next save succeeds and replaces it
        store.save(&data).unwrap();
        assert!(!store.temp_path().exists());
    }

    #[test]
    fn corrupt_file_is_an_error_and_is_left_byte_for_byte_unchanged() {
        let (_dir, store) = temp_store();
        let garbage: &[u8] = b"{ this is not json \xff\xfe";
        fs::write(store.path(), garbage).unwrap();

        let err = store.load().unwrap_err();
        assert!(matches!(err, StoreError::Corrupt { .. }), "{err:?}");
        assert!(err.to_string().contains("data.json"), "{err}");
        assert_eq!(fs::read(store.path()).unwrap(), garbage);
    }

    #[test]
    fn valid_json_of_the_wrong_shape_is_also_corrupt() {
        let (_dir, store) = temp_store();
        fs::write(store.path(), br#"{"hello":"world"}"#).unwrap();
        assert!(matches!(store.load(), Err(StoreError::Corrupt { .. })));
        assert_eq!(fs::read(store.path()).unwrap(), br#"{"hello":"world"}"#);
    }

    /// The same scripted sequence of user actions, captured as the state after each step.
    fn scripted_states() -> Vec<Data> {
        let mut states = vec![Data::default()];
        let mut d = Data::default();

        let junior = d.add_grade("Junior", Cents(6_000)).unwrap().id;
        let senior = d.add_grade("Senior", Cents(12_000)).unwrap().id;
        states.push(d.clone());

        let id = d
            .start_meeting("Weekly sync", "", &[(junior, 5), (senior, 2)], 0)
            .unwrap();
        states.push(d.clone());

        d.meeting_mut(id)
            .unwrap()
            .adjust_headcount(senior, 1, 20 * MIN)
            .unwrap();
        states.push(d.clone());

        d.meeting_mut(id).unwrap().pause(30 * MIN).unwrap();
        d.meeting_mut(id).unwrap().set_notes("break");
        states.push(d.clone());

        d.meeting_mut(id).unwrap().resume(40 * MIN).unwrap();
        d.meeting_mut(id).unwrap().finish(70 * MIN).unwrap();
        states.push(d.clone());

        d.delete_grade(senior).unwrap();
        states.push(d);
        states
    }

    /// Applies the scripted sequence to a store, loading after every save.
    fn run_contract(store: &dyn Store, states: &[Data]) -> Vec<Data> {
        assert_eq!(store.load().unwrap(), Data::default(), "starts empty");
        states
            .iter()
            .map(|state| {
                store.save(state).unwrap();
                store.load().unwrap()
            })
            .collect()
    }

    #[test]
    fn json_and_memory_stores_behave_identically() {
        let states = scripted_states();
        let (_dir, json) = temp_store();
        let memory = MemoryStore::default();

        let from_json = run_contract(&json, &states);
        let from_memory = run_contract(&memory, &states);

        assert_eq!(from_json, states, "json store returns what was saved");
        assert_eq!(from_memory, states, "memory store returns what was saved");
        assert_eq!(from_json, from_memory);

        // observable results match too
        let last = states.last().unwrap();
        assert_eq!(
            from_json.last().unwrap().home_summary(100 * MIN),
            last.home_summary(100 * MIN)
        );
    }
}
