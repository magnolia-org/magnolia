use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

use crate::storage::JsonFile;

#[derive(Debug, Default, Serialize, Deserialize)]
struct SavedList {
    /// tmdb titles as the frontend stores them, newest first
    items: Vec<Value>,
}

pub struct MyListManager {
    file: JsonFile<SavedList>,
}

/// what tells titles apart: tmdb reuses its ids between movies and shows.
fn identity(item: &Value) -> Option<(u64, &str)> {
    Some((item.get("id")?.as_u64()?, item.get("media_type")?.as_str()?))
}

impl MyListManager {
    pub fn new(data_dir: &Path) -> Self {
        Self { file: JsonFile::open(data_dir.join("my_list.json")) }
    }

    pub fn get(&self) -> Vec<Value> {
        self.file.read(|saved| saved.items.clone())
    }

    pub fn set(&self, items: Vec<Value>) {
        self.file.update(|saved| saved.items = items);
    }

    /// adds a title, or removes it when it is on the list already.
    pub fn toggle(&self, item: Value) -> Vec<Value> {
        self.file.update(|saved| {
            if let Some(id) = identity(&item) {
                match saved.items.iter().position(|other| identity(other) == Some(id)) {
                    Some(position) => drop(saved.items.remove(position)),
                    None => saved.items.insert(0, item),
                }
            }
            saved.items.clone()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn toggling_tells_movies_from_shows() {
        let dir = tempfile::tempdir().unwrap();
        let list = MyListManager::new(dir.path());
        let movie = json!({ "id": 5, "media_type": "movie" });
        let show = json!({ "id": 5, "media_type": "tv" });

        list.toggle(movie.clone());
        assert_eq!(list.toggle(show.clone()), vec![show.clone(), movie.clone()]);
        assert_eq!(list.toggle(movie), vec![show.clone()]);
        assert_eq!(list.toggle(json!({ "title": "no id" })), vec![show]);
    }
}
