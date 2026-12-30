//! The four pictures a game can have.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PictureKind {
    Cover,
    Hero,
    Logo,
    Icon,
}

impl PictureKind {
    pub const ALL: [Self; 4] = [Self::Cover, Self::Hero, Self::Logo, Self::Icon];

    /// The largest size the interface shows, with room for sharp displays.
    pub fn view_size(self) -> (u32, u32) {
        match self {
            Self::Cover => (600, 900),
            Self::Hero => (2560, 1440),
            Self::Logo => (960, 320),
            Self::Icon => (128, 128),
        }
    }
}

/// One value for each kind of picture. For a stored game these are file names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pictures<T = String> {
    pub cover: Option<T>,
    pub hero: Option<T>,
    pub logo: Option<T>,
    pub icon: Option<T>,
}

impl<T> Default for Pictures<T> {
    fn default() -> Self {
        Self {
            cover: None,
            hero: None,
            logo: None,
            icon: None,
        }
    }
}

impl<T> Pictures<T> {
    pub fn get(&self, kind: PictureKind) -> Option<&T> {
        match kind {
            PictureKind::Cover => self.cover.as_ref(),
            PictureKind::Hero => self.hero.as_ref(),
            PictureKind::Logo => self.logo.as_ref(),
            PictureKind::Icon => self.icon.as_ref(),
        }
    }

    pub fn set(&mut self, kind: PictureKind, value: Option<T>) {
        *match kind {
            PictureKind::Cover => &mut self.cover,
            PictureKind::Hero => &mut self.hero,
            PictureKind::Logo => &mut self.logo,
            PictureKind::Icon => &mut self.icon,
        } = value;
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        PictureKind::ALL
            .into_iter()
            .filter_map(|kind| self.get(kind))
    }
}
