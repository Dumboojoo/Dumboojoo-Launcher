//! The new Epic launcher (since October 2026): a log with one JSON object per
//! line. Every change adds a line, so the last one for an installation counts.
//!
//! Epic does not document this format. Unknown fields are ignored, and missing
//! ones only affect the game they belong to.

use std::{collections::HashMap, fs, path::Path};

use serde::Deserialize;

use super::{Installation, file_error};
use crate::errors::{AppError, Cause};

const KNOWN_VERSION: u64 = 1;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Record {
    /// Only in the first line.
    version: serde_json::Value,
    installation_id: String,
    /// Only add-ons have one.
    parent_installation_id: Option<String>,
    complete: bool,
    deleted: bool,
    /// Assets for developers from Epic's other shop.
    is_fab: bool,
    dir: String,
    namespace: String,
    item_id: String,
    artifact_id: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Catalog {
    items: HashMap<String, CatalogEntry>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CatalogEntry {
    item: CatalogItem,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct CatalogItem {
    title: Option<String>,
    categories: Option<Vec<Category>>,
    main_game_item: Option<serde_json::Value>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Category {
    path: String,
}

impl CatalogItem {
    fn is_game(&self) -> bool {
        let add_on = self
            .main_game_item
            .as_ref()
            .is_some_and(|main| !main.is_null());
        let known_as_other = self.categories.as_ref().is_some_and(|categories| {
            !categories.is_empty() && !categories.iter().any(|one| one.path == "games")
        });
        !add_on && !known_as_other
    }
}

pub fn read(data: &Path, problems: &mut Vec<AppError>) -> Vec<Installation> {
    let file = data.join("installations.jsonl");
    // The launcher is there, but nothing was installed yet.
    if !file.exists() {
        return Vec::new();
    }
    let text = match fs::read(&file) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(error) => {
            problems.push(file_error(&file, Cause::from_io(&error), error));
            return Vec::new();
        }
    };

    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let mut order = Vec::new();
    let mut latest: HashMap<String, Record> = HashMap::new();
    let mut damaged = None;
    for (index, line) in lines.iter().enumerate() {
        match serde_json::from_str::<Record>(line) {
            Ok(record) if record.installation_id.is_empty() => {
                if index == 0 && record.version.as_u64() != Some(KNOWN_VERSION) {
                    log::warn!("Epic's list of games has an unknown version");
                }
            }
            Ok(record) => {
                if !latest.contains_key(&record.installation_id) {
                    order.push(record.installation_id.clone());
                }
                latest.insert(record.installation_id.clone(), record);
            }
            // The launcher may be writing the last line right now.
            Err(_) if index > 0 && index + 1 == lines.len() => {}
            Err(error) => damaged = Some(error),
        }
    }
    if let Some(error) = damaged {
        problems.push(file_error(&file, Cause::DataUnreadable, error));
    }

    let mut catalog = read_catalog(data, problems);
    order
        .iter()
        .filter_map(|id| latest.remove(id))
        .filter(|record| {
            record.complete
                && !record.deleted
                && !record.is_fab
                && record
                    .parent_installation_id
                    .as_deref()
                    .unwrap_or("")
                    .is_empty()
                && !record.artifact_id.is_empty()
                && !record.artifact_id.starts_with("UE_")
                && !record.dir.is_empty()
        })
        .filter_map(|record| {
            let item = catalog
                .items
                .remove(&record.item_id)
                .unwrap_or_default()
                .item;
            item.is_game().then(|| Installation {
                app: record.artifact_id,
                namespace: record.namespace,
                item: record.item_id,
                title: item.title,
                folder: record.dir.into(),
            })
        })
        .collect()
}

/// Titles are only in this cache. Without it, games are named after their folder.
fn read_catalog(data: &Path, problems: &mut Vec<AppError>) -> Catalog {
    let file = data.join("cache").join("prod").join("catalog-cache.json");
    let Ok(bytes) = fs::read(&file) else {
        return Catalog::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_else(|error| {
        problems.push(file_error(&file, Cause::DataUnreadable, error));
        Catalog::default()
    })
}
