use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum Fault {
    #[error("{code}: {message}")]
    Manager { code: ErrorCode, message: String },
    #[error("unrecognized {field}: {value}")]
    Unrecognized {
        field: String,
        value: String,
        raw: String,
    },
    #[error("malformed reply: {detail}")]
    Malformed { detail: String, raw: String },
    #[error("settings ignored by the manager: {keys:?}")]
    Ignored { keys: Vec<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    MissingParameter,
    InvalidParameter,
    KeyNotWritable,
    KeyNotReadable,
    InvalidSettingValue,
    SlotNotFound,
    NotRunning,
}

impl ErrorCode {
    pub(crate) fn from_wire(code: i64) -> Option<Self> {
        Some(match code {
            -21 => Self::MissingParameter,
            -23 => Self::InvalidParameter,
            -101 => Self::KeyNotWritable,
            -102 => Self::KeyNotReadable,
            -108 => Self::InvalidSettingValue,
            -200 => Self::SlotNotFound,
            -201 => Self::NotRunning,
            _ => return None,
        })
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MissingParameter => "missing parameter",
            Self::InvalidParameter => "invalid parameter",
            Self::KeyNotWritable => "key not writable",
            Self::KeyNotReadable => "key not readable",
            Self::InvalidSettingValue => "invalid setting value",
            Self::SlotNotFound => "slot not found",
            Self::NotRunning => "not running",
        })
    }
}
