//! The old Epic launcher: one JSON file with the ending `.item` per game.

use std::{fs, path::Path};

use serde::Deserialize;

use super::{Installation, file_error};
use crate::errors::{AppError, Cause};

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct Item {
    app_name: String,
    display_name: String,
    catalog_namespace: String,
    catalog_item_id: String,
    main_game_app_name: String,
    app_categories: Vec<String>,
    compatible_apps: Vec<String>,
    technical_type: String,
    install_location: String,
    #[serde(rename = "bIsIncompleteInstall")]
    is_incomplete: bool,
}

impl Item {
    /// Add-ons, the Unreal Engine and its plugins are installed the same way.
    fn is_game(&self) -> bool {
        let has = |category: &str| self.app_categories.iter().any(|one| one == category);
        let own_program = has("addons/launchable");
        let add_on = has("addons")
            || (!self.main_game_app_name.is_empty() && self.main_game_app_name != self.app_name);
        let engine = has("plugins")
            || has("plugins/engine")
            || has("engines")
            || self.app_name.starts_with("UE_")
            || self.technical_type.contains("plugins/engine")
            || self
                .compatible_apps
                .iter()
                .any(|app| app.starts_with("UE_"));
        !engine && (own_program || !add_on)
    }
}

pub fn read(folder: &Path, problems: &mut Vec<AppError>) -> Vec<Installation> {
    let files = match fs::read_dir(folder) {
        Ok(files) => files,
        Err(error) => {
            problems.push(file_error(folder, Cause::from_io(&error), error));
            return Vec::new();
        }
    };
    let mut files: Vec<_> = files
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|end| end == "item"))
        .collect();
    files.sort();

    let mut found = Vec::new();
    for file in files {
        let item: Item = match fs::read(&file) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(item) => item,
                Err(error) => {
                    problems.push(file_error(&file, Cause::DataUnreadable, error));
                    continue;
                }
            },
            Err(error) => {
                problems.push(file_error(&file, Cause::from_io(&error), error));
                continue;
            }
        };
        if item.app_name.is_empty() || item.install_location.is_empty() {
            problems.push(file_error(
                &file,
                Cause::DataUnreadable,
                "fields are missing",
            ));
            continue;
        }
        if item.is_incomplete || !item.is_game() {
            continue;
        }
        found.push(Installation {
            app: item.app_name,
            namespace: item.catalog_namespace,
            item: item.catalog_item_id,
            title: Some(item.display_name),
            folder: item.install_location.into(),
        });
    }
    found
}
