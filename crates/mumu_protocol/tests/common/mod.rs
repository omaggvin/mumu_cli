#![allow(dead_code)]

use mumu_protocol::{Data, Output, SlotIndex};

pub const ACK: &str = r#"{"errcode": 0, "errmsg": ""}"#;
pub const NOT_FOUND: &str = r#"{"errcode": -200, "errmsg": "player index not found"}"#;
pub const NOT_RUNNING: &str = r#"{"errcode": -201, "errmsg": "player not running"}"#;

pub fn exited(code: i32, stdout: &str) -> Output {
    Output {
        exit_code: Some(code),
        stdout: stdout.as_bytes().to_vec(),
        stderr: Vec::new(),
    }
}

pub fn succeeded(stdout: &str) -> Output {
    exited(0, stdout)
}

pub fn failed(stdout: &str) -> Output {
    exited(127, stdout)
}

pub fn slot(index: u32) -> SlotIndex {
    SlotIndex(index)
}

pub fn survives_json<T: Data>(value: &T) {
    let json = serde_json::to_string(value).unwrap();
    assert_eq!(&serde_json::from_str::<T>(&json).unwrap(), value, "{json}");
}
