//! Local user-created Albums & Playlists persisted on disk (`local-collections.json`).
//!
//! Works identically across Windows, Android, iOS, macOS, and Linux — both offline and
//! without requiring a Google sign-in — and pairs with [`crate::downloads`] so saved
//! songs can be downloaded for 100% offline playback.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::model::{Thumb, Track};

const FILE: &str = "local-collections.json";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CollectionKind {
    #[default]
    Album,
    Playlist,
}

impl CollectionKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Album => "Album",
            Self::Playlist => "Playlist",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocalCollection {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub artist: String,
    #[serde(default)]
    pub kind: CollectionKind,
    #[serde(default)]
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub created_at: u64,
}

impl LocalCollection {
    pub fn thumbs(&self) -> &[Thumb] {
        self.tracks
            .iter()
            .find(|t| !t.thumbs.is_empty())
            .map_or(&[], |t| t.thumbs.as_slice())
    }

    pub fn total_duration_secs(&self) -> u32 {
        self.tracks.iter().filter_map(|t| t.duration).sum()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct DiskStore {
    #[serde(default)]
    collections: Vec<LocalCollection>,
}

#[derive(Clone, Debug, Default)]
pub struct Store {
    path: PathBuf,
    collections: Vec<LocalCollection>,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Store {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join(FILE);
        let collections = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<DiskStore>(&bytes).ok())
            .map(|d| d.collections)
            .unwrap_or_default();
        Self { path, collections }
    }

    pub fn all(&self) -> &[LocalCollection] {
        &self.collections
    }

    pub fn get(&self, id: &str) -> Option<&LocalCollection> {
        self.collections.iter().find(|c| c.id == id)
    }

    pub fn create(
        &mut self,
        title: String,
        artist: String,
        kind: CollectionKind,
        initial_tracks: Vec<Track>,
    ) -> &LocalCollection {
        let mut tracks = Vec::with_capacity(initial_tracks.len());
        for t in initial_tracks {
            if !tracks.iter().any(|e: &Track| e.id == t.id) {
                tracks.push(t);
            }
        }
        let col = LocalCollection {
            id: uuid::Uuid::new_v4().to_string(),
            title: title.trim().to_owned(),
            artist: artist.trim().to_owned(),
            kind,
            tracks,
            created_at: unix_now(),
        };
        self.collections.insert(0, col);
        self.save();
        &self.collections[0]
    }

    pub fn update_meta(&mut self, id: &str, title: String, artist: String, kind: CollectionKind) -> bool {
        let Some(c) = self.collections.iter_mut().find(|c| c.id == id) else {
            return false;
        };
        let title = title.trim();
        if title.is_empty() {
            return false;
        }
        c.title = title.to_owned();
        c.artist = artist.trim().to_owned();
        c.kind = kind;
        self.save();
        true
    }

    pub fn delete(&mut self, id: &str) -> bool {
        let before = self.collections.len();
        self.collections.retain(|c| c.id != id);
        if self.collections.len() != before {
            self.save();
            true
        } else {
            false
        }
    }

    /// Appends tracks not already in the collection and returns the count added.
    pub fn add_tracks(&mut self, id: &str, tracks: &[Track]) -> usize {
        let Some(c) = self.collections.iter_mut().find(|c| c.id == id) else {
            return 0;
        };
        let mut added = 0;
        for t in tracks {
            if !c.tracks.iter().any(|e| e.id == t.id) {
                c.tracks.push(t.clone());
                added += 1;
            }
        }
        if added > 0 {
            self.save();
        }
        added
    }

    pub fn remove_track(&mut self, id: &str, video_id: &str) -> bool {
        let Some(c) = self.collections.iter_mut().find(|c| c.id == id) else {
            return false;
        };
        let before = c.tracks.len();
        c.tracks.retain(|t| t.id != video_id);
        if c.tracks.len() != before {
            self.save();
            true
        } else {
            false
        }
    }

    pub fn move_track(&mut self, id: &str, from: usize, to: usize) -> bool {
        let Some(c) = self.collections.iter_mut().find(|c| c.id == id) else {
            return false;
        };
        if from >= c.tracks.len() || to >= c.tracks.len() || from == to {
            return false;
        }
        let item = c.tracks.remove(from);
        c.tracks.insert(to, item);
        self.save();
        true
    }

    fn save(&self) {
        if self.path.as_os_str().is_empty() {
            return;
        }
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let payload = DiskStore { collections: self.collections.clone() };
        let tmp = self.path.with_extension("json.tmp");
        let res = serde_json::to_vec_pretty(&payload)
            .map_err(std::io::Error::other)
            .and_then(|bytes| std::fs::write(&tmp, bytes))
            .and_then(|()| std::fs::rename(&tmp, &self.path));
        if let Err(e) = res {
            log::warn!("local collections save failed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str, title: &str) -> Track {
        Track {
            id: id.into(),
            title: title.into(),
            duration: Some(180),
            ..Track::default()
        }
    }

    #[test]
    fn create_add_reorder_and_reload_local_album() {
        let dir = std::env::temp_dir().join(format!("ytm-rust-local-col-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();

        let mut store = Store::load(&dir);
        let id = store
            .create("Midnight Drive".into(), "My Album".into(), CollectionKind::Album, vec![track("v1", "Song 1")])
            .id
            .clone();
        assert_eq!(store.add_tracks(&id, &[track("v1", "Song 1"), track("v2", "Song 2")]), 1);
        assert!(store.move_track(&id, 1, 0));

        let reloaded = Store::load(&dir);
        let col = reloaded.get(&id).expect("persisted album");
        assert_eq!(col.title, "Midnight Drive");
        assert_eq!(col.artist, "My Album");
        assert_eq!(col.kind, CollectionKind::Album);
        assert_eq!(col.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), vec!["v2", "v1"]);
        assert_eq!(col.total_duration_secs(), 360);

        let mut store2 = reloaded;
        assert!(store2.remove_track(&id, "v2"));
        assert_eq!(store2.get(&id).unwrap().tracks.len(), 1);
        assert!(store2.delete(&id));
        assert!(store2.all().is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
