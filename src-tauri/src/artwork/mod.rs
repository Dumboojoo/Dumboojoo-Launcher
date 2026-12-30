//! Pictures that are not in the library yet: files the user picked and
//! suggestions from SteamGridDB.

pub mod key;
pub mod steamgriddb;

use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
};

use uuid::Uuid;

use self::steamgriddb::Client;
use crate::{
    errors::{AppError, AppResult, Cause, ErrorCode},
    library::images::{self, Frame, ImageStore},
};

#[derive(Debug, Clone)]
enum Pick {
    File(PathBuf),
    Online(steamgriddb::Picture),
}

/// The interface only gets ids. It can neither read other files nor load other
/// addresses.
#[derive(Default)]
pub struct Picks(Mutex<HashMap<String, Pick>>);

impl Picks {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Pick>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, pick: Pick) -> String {
        let id = Uuid::new_v4().to_string();
        self.lock().insert(id.clone(), pick);
        id
    }

    /// Checks the file right away, so that a problem shows up before saving.
    pub fn add_file(&self, path: PathBuf) -> AppResult<String> {
        images::check(&path)?;
        Ok(self.add(Pick::File(path)))
    }

    pub fn add_online(&self, pictures: Vec<steamgriddb::Picture>) -> Vec<String> {
        pictures
            .into_iter()
            .map(|picture| self.add(Pick::Online(picture)))
            .collect()
    }

    /// A small version for the interface.
    pub fn preview(&self, id: &str) -> Option<Vec<u8>> {
        let pick = self.lock().get(id).cloned()?;
        match pick {
            Pick::File(path) => fs::read(path).ok(),
            Pick::Online(picture) => Client::public()
                .and_then(|client| client.download(&picture.thumb))
                .inspect_err(AppError::log)
                .ok(),
        }
    }

    /// Copies the picture into the library and returns its new name.
    pub fn import(
        &self,
        images: &ImageStore,
        id: &str,
        frame: impl Into<Frame>,
    ) -> AppResult<String> {
        let pick = self.lock().get(id).cloned();
        match pick {
            Some(Pick::File(path)) => images.import(&path, frame),
            Some(Pick::Online(picture)) => import_online(images, &picture, frame),
            None => {
                Err(AppError::new(ErrorCode::ImageImport, Cause::Unknown)
                    .with("path", "SteamGridDB"))
            }
        }
    }
}

pub fn import_online(
    images: &ImageStore,
    picture: &steamgriddb::Picture,
    frame: impl Into<Frame>,
) -> AppResult<String> {
    let bytes = Client::public()?.download(&picture.url)?;
    images
        .store(&bytes, frame)
        .map_err(|error| error.with("path", "SteamGridDB"))
}
