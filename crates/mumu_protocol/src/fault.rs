use std::collections::BTreeMap;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
#[repr(i32)]
pub enum ErrorCode {
    #[error("command not handled")]
    NotHandled = -1,
    #[error("invalid command parameters")]
    InvalidCommand = -12,
    #[error("missing parameter")]
    MissingParameter = -21,
    #[error("missing parameter value")]
    MissingValue = -22,
    #[error("invalid parameter")]
    InvalidParameter = -23,
    #[error("key not writable")]
    KeyNotWritable = -101,
    #[error("key not readable")]
    KeyNotReadable = -102,
    #[error("slot is running")]
    Running = -103,
    #[error("cpu count not offered")]
    CpuNotOffered = -105,
    #[error("memory size not offered")]
    MemoryNotOffered = -106,
    #[error("invalid resolution mode")]
    InvalidResolutionMode = -107,
    #[error("invalid setting value")]
    InvalidSettingValue = -108,
    #[error("slot not found")]
    SlotNotFound = -200,
    #[error("not running")]
    NotRunning = -201,
    #[error("unknown error")]
    Unknown = 500,
    #[error("import failed")]
    ImportFailed = 60010,
    #[error("android engine not installed")]
    EngineNotInstalled = 60014,
    #[error("already at the target version")]
    AlreadyTargetVersion = 60016,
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
        self as i64
    }

    pub fn from_wire(code: i64) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.wire() == code)
    }
}
