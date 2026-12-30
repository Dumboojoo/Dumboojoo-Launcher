//! The user's profile.

use super::{AppStateRef, artwork::delete_pictures, guarded};
use crate::{
    errors::AppResult,
    library::{Library, PictureChange, Profile, ProfileForm, images::Frame},
    state::AppState,
};

const AVATAR: Frame = Frame(320, 320);
const BANNER: Frame = Frame(2560, 1440);

#[tauri::command(async)]
pub fn get_profile(state: AppStateRef) -> AppResult<Profile> {
    guarded(|| state.with_db(|db| Library::new(db).profile()))
}

/// Copies new pictures first. If anything fails, everything stays as it was.
#[tauri::command(async)]
pub fn save_profile(state: AppStateRef, form: ProfileForm) -> AppResult<Profile> {
    guarded(|| {
        let old = state.with_db(|db| Library::new(db).profile())?;
        let mut added = Vec::new();
        let saved = (|| {
            let avatar = picture(
                &state,
                form.avatar.as_ref(),
                &old.avatar,
                AVATAR,
                &mut added,
            )?;
            let banner = picture(
                &state,
                form.banner.as_ref(),
                &old.banner,
                BANNER,
                &mut added,
            )?;
            state.with_db(|db| {
                Library::new(db).save_profile(&form, avatar.as_deref(), banner.as_deref())
            })
        })();
        match &saved {
            Ok(new) => {
                let replaced = [(&old.avatar, &new.avatar), (&old.banner, &new.banner)]
                    .into_iter()
                    .filter(|(old, new)| old != new)
                    .filter_map(|(old, _)| old.as_ref());
                delete_pictures(&state, replaced);
            }
            Err(_) => delete_pictures(&state, added.iter()),
        }
        saved
    })
}

fn picture(
    state: &AppState,
    change: Option<&PictureChange>,
    current: &Option<String>,
    frame: Frame,
    added: &mut Vec<String>,
) -> AppResult<Option<String>> {
    match change {
        None => Ok(current.clone()),
        Some(PictureChange::Remove) => Ok(None),
        Some(PictureChange::Replace { pick }) => {
            let name = state.picks.import(&state.images(), pick, frame)?;
            added.push(name.clone());
            Ok(Some(name))
        }
    }
}
