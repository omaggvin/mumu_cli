use std::{collections::BTreeMap, fmt};

use serde::{Deserialize, Serialize};

use crate::SlotIndex;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum Fault {
    #[error("{code}: {message}")]
    Manager { code: ErrorCode, message: String },
    #[error("the manager exited with {code:?} without reporting an error")]
    Exit {
        code: Option<i32>,
        stdout: String,
        stderr: String,
    },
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
    #[error("asked about slot {requested}, answered about slot {answered}")]
    WrongSlot {
        requested: SlotIndex,
        answered: SlotIndex,
    },
    #[error("the reply leaves this slot out")]
    Unanswered,
    #[error("the manager refused the whole request because of slots {:?}", slots.keys())]
    Refused { slots: BTreeMap<SlotIndex, Fault> },
    #[error("the manager holds {stored:?} where {requested:?} was requested")]
    NotStored { requested: String, stored: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    NotHandled,
    InvalidCommand,
    MissingParameter,
    MissingValue,
    InvalidParameter,
    KeyNotWritable,
    KeyNotReadable,
    Running,
    CpuNotOffered,
    MemoryNotOffered,
    InvalidResolutionMode,
    InvalidSettingValue,
    SlotNotFound,
    NotRunning,
    Unknown,
    ImportFailed,
    EngineNotInstalled,
    AlreadyTargetVersion,
}

impl ErrorCode {
    pub const ALL: [Self; 18] = [
        Self::NotHandled,
        Self::InvalidCommand,
        Self::MissingParameter,
        Self::MissingValue,
        Self::InvalidParameter,
        Self::KeyNotWritable,
        Self::KeyNotReadable,
        Self::Running,
        Self::CpuNotOffered,
        Self::MemoryNotOffered,
        Self::InvalidResolutionMode,
        Self::InvalidSettingValue,
        Self::SlotNotFound,
        Self::NotRunning,
        Self::Unknown,
        Self::ImportFailed,
        Self::EngineNotInstalled,
        Self::AlreadyTargetVersion,
    ];

    pub fn wire(self) -> i64 {
        match self {
            Self::NotHandled => -1,
            Self::InvalidCommand => -12,
            Self::MissingParameter => -21,
            Self::MissingValue => -22,
            Self::InvalidParameter => -23,
            Self::KeyNotWritable => -101,
            Self::KeyNotReadable => -102,
            Self::Running => -103,
            Self::CpuNotOffered => -105,
            Self::MemoryNotOffered => -106,
            Self::InvalidResolutionMode => -107,
            Self::InvalidSettingValue => -108,
            Self::SlotNotFound => -200,
            Self::NotRunning => -201,
            Self::Unknown => 500,
            Self::ImportFailed => 60010,
            Self::EngineNotInstalled => 60014,
            Self::AlreadyTargetVersion => 60016,
        }
    }

    pub fn from_wire(code: i64) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.wire() == code)
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotHandled => "command not handled",
            Self::InvalidCommand => "invalid command parameters",
            Self::MissingParameter => "missing parameter",
            Self::MissingValue => "missing parameter value",
            Self::InvalidParameter => "invalid parameter",
            Self::KeyNotWritable => "key not writable",
            Self::KeyNotReadable => "key not readable",
            Self::Running => "slot is running",
            Self::CpuNotOffered => "cpu count not offered",
            Self::MemoryNotOffered => "memory size not offered",
            Self::InvalidResolutionMode => "invalid resolution mode",
            Self::InvalidSettingValue => "invalid setting value",
            Self::SlotNotFound => "slot not found",
            Self::NotRunning => "not running",
            Self::Unknown => "unknown error",
            Self::ImportFailed => "import failed",
            Self::EngineNotInstalled => "android engine not installed",
            Self::AlreadyTargetVersion => "already at the target version",
        })
    }
}
