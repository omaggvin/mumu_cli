use serde::{Deserialize, Serialize};

use super::idx::SlotIndex;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlayerInfo {
    pub index: String,
    pub name: String,
    #[serde(default)]
    pub is_process_started: bool,
    #[serde(default)]
    pub is_android_started: bool,
    #[serde(default)]
    pub is_main: bool,
    #[serde(default)]
    pub hyperv_enabled: bool,
    pub vt_enabled: Option<bool>,
    pub pid: Option<u32>,
    pub headless_pid: Option<u32>,
    pub adb_host_ip: Option<String>,
    pub adb_port: Option<u32>,
    pub player_state: Option<String>,
    pub disk_size_bytes: Option<u64>,
    pub created_timestamp: Option<u64>,
    pub launch_time: Option<u64>,
    pub error_code: Option<i32>,
    pub launch_err_code: Option<i32>,
    pub launch_err_msg: Option<String>,
}

impl PlayerInfo {
    pub fn slot_index(&self) -> SlotIndex {
        self.index.parse().unwrap_or(SlotIndex::new(0))
    }

    pub fn is_running(&self) -> bool {
        self.is_process_started
    }

    pub fn is_android_ready(&self) -> bool {
        self.is_android_started
    }
}
