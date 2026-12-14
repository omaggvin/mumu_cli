use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    reply::{self, Object},
    Command, ErrorCode, Fault, Output, SlotIndex, Target,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Info<T> {
    pub target: T,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SlotInfo {
    pub index: SlotIndex,
    pub name: String,
    pub android_version: String,
    pub created: UnixMicros,
    pub disk_size_bytes: u64,
    pub is_main: bool,
    pub hyperv_enabled: bool,
    pub state: SlotState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UnixMicros(pub u64);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotState {
    Stopped,
    ImportFailed,
    Running(Running),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Running {
    pub boot: Boot,
    pub android_started: bool,
    pub adb: AdbEndpoint,
    pub pid: u32,
    pub headless_pid: Option<u32>,
    pub windows: Option<Windows>,
    pub since_launch_ms: u64,
    pub vt_enabled: bool,
    pub launch_error: Option<LaunchError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Boot {
    StartingVm,
    StartingRenderer,
    StartingRom,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AdbEndpoint {
    pub host: IpAddr,
    pub port: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Windows {
    pub main: WindowHandle,
    pub render: WindowHandle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WindowHandle(pub u32);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LaunchError {
    pub code: i64,
    pub message: String,
}

#[derive(Deserialize)]
struct Wire {
    index: String,
    name: String,
    android_version: String,
    created_timestamp: u64,
    disk_size_bytes: u64,
    is_main: bool,
    hyperv_enabled: bool,
    is_process_started: bool,
    is_android_started: bool,
    adb_host_ip: Option<String>,
    adb_port: Option<u16>,
    pid: Option<u32>,
    headless_pid: Option<u32>,
    player_state: Option<String>,
    launch_time: Option<u64>,
    vt_enabled: Option<bool>,
    main_wnd: Option<String>,
    render_wnd: Option<String>,
    launch_err_code: Option<i64>,
    launch_err_msg: Option<String>,
}

impl<T: Target> Command for Info<T> {
    type Reply = T::Named<SlotInfo>;

    fn args(&self) -> Vec<String> {
        vec![
            "info".to_owned(),
            "--vmindex".to_owned(),
            self.target.selector(),
        ]
    }

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault> {
        self.target.named(output, |info| info.index, slot_info)
    }
}

fn slot_info(object: Object) -> Result<SlotInfo, Fault> {
    let failed_import = object.get("error_code").and_then(Value::as_i64)
        == Some(ErrorCode::ImportFailed.wire())
        && object.contains_key("index")
        && !object.contains_key("errcode");
    if !failed_import {
        reply::status(&object)?;
    }
    let raw = object.clone();
    let wire: Wire = reply::parsed(object)?;
    let unrecognized = |field: &str, value: &str| {
        reply::unrecognized(field, &Value::String(value.to_owned()), &raw)
    };
    let missing = |field: &str| {
        reply::malformed(
            &format!("a running slot without {field}"),
            &Value::Object(raw.clone()),
        )
    };

    let index = wire
        .index
        .parse()
        .map_err(|_| unrecognized("index", &wire.index))?;

    let state = if failed_import {
        if wire.is_process_started || wire.is_android_started {
            return Err(reply::malformed(
                "failed import reported as running",
                &Value::Object(raw),
            ));
        }
        SlotState::ImportFailed
    } else if wire.is_process_started {
        let boot = wire.player_state.ok_or_else(|| missing("player_state"))?;
        let boot = match boot.as_str() {
            "starting_vm" => Boot::StartingVm,
            "starting_renderer" => Boot::StartingRenderer,
            "starting_rom" => Boot::StartingRom,
            "start_finished" => Boot::Finished,
            other => return Err(unrecognized("player_state", other)),
        };
        let host = wire.adb_host_ip.ok_or_else(|| missing("adb_host_ip"))?;
        let host = host
            .parse()
            .map_err(|_| unrecognized("adb_host_ip", &host))?;
        let window = |field: &str, handle: &str| {
            u32::from_str_radix(handle, 16)
                .map(WindowHandle)
                .map_err(|_| unrecognized(field, handle))
        };
        let windows = match (&wire.main_wnd, &wire.render_wnd) {
            (Some(main), Some(render)) => Some(Windows {
                main: window("main_wnd", main)?,
                render: window("render_wnd", render)?,
            }),
            (None, None) => None,
            (Some(_), None) => return Err(missing("render_wnd")),
            (None, Some(_)) => return Err(missing("main_wnd")),
        };
        let launch_error = match wire.launch_err_code {
            None | Some(0) => None,
            Some(code) => Some(LaunchError {
                code,
                message: wire.launch_err_msg.unwrap_or_default(),
            }),
        };
        SlotState::Running(Running {
            boot,
            android_started: wire.is_android_started,
            adb: AdbEndpoint {
                host,
                port: wire.adb_port.ok_or_else(|| missing("adb_port"))?,
            },
            pid: wire.pid.ok_or_else(|| missing("pid"))?,
            headless_pid: wire.headless_pid,
            windows,
            since_launch_ms: wire.launch_time.ok_or_else(|| missing("launch_time"))?,
            vt_enabled: wire.vt_enabled.ok_or_else(|| missing("vt_enabled"))?,
            launch_error,
        })
    } else {
        SlotState::Stopped
    };

    Ok(SlotInfo {
        index,
        name: wire.name,
        android_version: wire.android_version,
        created: UnixMicros(wire.created_timestamp),
        disk_size_bytes: wire.disk_size_bytes,
        is_main: wire.is_main,
        hyperv_enabled: wire.hyperv_enabled,
        state,
    })
}
