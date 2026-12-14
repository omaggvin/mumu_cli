use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AndroidVersion {
    Android12,
    Android15,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    #[default]
    Auto,
    Version(AndroidVersion),
}

impl AndroidVersion {
    pub const ALL: [Self; 2] = [Self::Android12, Self::Android15];

    pub fn wire(self) -> &'static str {
        match self {
            Self::Android12 => "12",
            Self::Android15 => "15",
        }
    }

    pub fn from_wire(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|version| version.wire() == text)
    }
}

impl Engine {
    pub(crate) fn args(self) -> Vec<String> {
        match self {
            Self::Auto => Vec::new(),
            Self::Version(version) => vec!["--version".to_owned(), version.wire().to_owned()],
        }
    }
}
