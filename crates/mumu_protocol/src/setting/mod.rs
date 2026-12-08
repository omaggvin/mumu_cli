mod command;
mod json;
mod mode;
mod value;
mod wire;

use serde::{Deserialize, Serialize};

pub use command::{ReadScreen, ReadSettings, Screen, WriteSettings};
pub use json::OutOfRange;
pub use value::{confirm, Brightness, CustomResolution, Resolution, Setting, Size};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingKind {
    ScreenBrightness,
    VerticalSync,
    Resolution,
}

impl Setting {
    pub fn kind(&self) -> SettingKind {
        match self {
            Self::ScreenBrightness(_) => SettingKind::ScreenBrightness,
            Self::VerticalSync(_) => SettingKind::VerticalSync,
            Self::Resolution(_) => SettingKind::Resolution,
        }
    }
}
