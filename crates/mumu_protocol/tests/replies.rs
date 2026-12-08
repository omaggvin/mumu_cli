use std::{collections::BTreeMap, num::NonZeroU32};

use mumu_protocol::{
    setting::{
        Brightness, CustomResolution, ReadScreen, ReadSettings, Resolution, Screen, Setting,
        SettingKind, Size, WriteSettings,
    },
    AllSlots, Boot, Command, Create, Data, ErrorCode, Fault, Info, ManagerVersion, OneOrMore,
    Output, SlotIndex, SlotInfo, SlotState, Slots, Version, WindowHandle,
};

const STOPPED: &str = r#"{
  "android_version": "15.0",
  "created_timestamp": 1795036951332585,
  "disk_size_bytes": 639961048,
  "error_code": 0,
  "hyperv_enabled": true,
  "index": "0",
  "info_source": "rpc",
  "is_android_started": false,
  "is_main": false,
  "is_process_started": false,
  "name": "first"
}"#;

const RUNNING: &str = r#"{
  "adb_host_ip": "127.0.0.1",
  "adb_port": 16448,
  "android_version": "15.0",
  "created_timestamp": 1796230461722361,
  "disk_size_bytes": 101333504,
  "error_code": 0,
  "hyperv_enabled": true,
  "index": "2",
  "info_source": "rpc",
  "is_android_started": true,
  "is_main": false,
  "is_process_started": true,
  "launch_err_code": 0,
  "launch_err_msg": "",
  "launch_time": 29263,
  "main_wnd": "0003046A",
  "name": "scratch probe",
  "pid": 18076,
  "player_state": "start_finished",
  "render_wnd": "00A404BC",
  "vt_enabled": true
}"#;

const STARTING_RENDERER: &str = r#"{
  "adb_host_ip": "127.0.0.1",
  "adb_port": 16448,
  "android_version": "15.0",
  "created_timestamp": 1796230461722361,
  "disk_size_bytes": 101333504,
  "error_code": 0,
  "hyperv_enabled": true,
  "index": "2",
  "info_source": "rpc",
  "is_android_started": false,
  "is_main": false,
  "is_process_started": true,
  "launch_err_code": 0,
  "launch_err_msg": "",
  "launch_time": 1714,
  "name": "scratch probe",
  "pid": 44,
  "player_state": "starting_renderer",
  "vt_enabled": true
}"#;

const NOT_FOUND: &str = r#"{
  "errcode": -200,
  "errmsg": "player index not found",
  "info_source": "rpc"
}"#;

fn succeeded(stdout: &str) -> Output {
    Output {
        exit_code: Some(0),
        stdout: stdout.as_bytes().to_vec(),
        stderr: Vec::new(),
    }
}

fn failed(stdout: &str) -> Output {
    Output {
        exit_code: Some(127),
        ..succeeded(stdout)
    }
}

fn slot(index: u32) -> SlotIndex {
    SlotIndex(index)
}

fn survives_json<T: Data>(value: &T) {
    let json = serde_json::to_string(value).unwrap();
    assert_eq!(&serde_json::from_str::<T>(&json).unwrap(), value, "{json}");
}

#[test]
fn stopped_slot_has_no_running_details() {
    let info = Info { target: slot(0) };
    let reply: SlotInfo = info.reply(&succeeded(STOPPED)).unwrap();
    assert_eq!(reply.index, slot(0));
    assert_eq!(reply.name, "first");
    assert_eq!(reply.state, SlotState::Stopped);
}

#[test]
fn running_slot_carries_its_endpoint_and_windows() {
    let reply = Info { target: slot(2) }.reply(&succeeded(RUNNING)).unwrap();
    let SlotState::Running(running) = &reply.state else {
        panic!("expected a running slot");
    };
    assert_eq!(running.boot, Boot::Finished);
    assert!(running.android_started);
    assert_eq!(running.adb.host.to_string(), "127.0.0.1");
    assert_eq!(running.adb.port, 16448);
    assert_eq!(running.pid, 18076);
    assert_eq!(running.windows.unwrap().main, WindowHandle(0x0003046A));
    assert_eq!(running.since_launch_ms, 29263);
    assert_eq!(running.launch_error, None);
}

#[test]
fn early_boot_has_no_windows_yet() {
    let reply = Info { target: slot(2) }
        .reply(&succeeded(STARTING_RENDERER))
        .unwrap();
    let SlotState::Running(running) = reply.state else {
        panic!("expected a running slot");
    };
    assert_eq!(running.boot, Boot::StartingRenderer);
    assert!(!running.android_started);
    assert_eq!(running.windows, None);
}

#[test]
fn missing_slot_is_a_manager_fault() {
    let fault = Info { target: slot(99) }
        .reply(&failed(NOT_FOUND))
        .unwrap_err();
    assert_eq!(
        fault,
        Fault::Manager {
            code: ErrorCode::SlotNotFound,
            message: "player index not found".to_owned(),
        }
    );
}

#[test]
fn several_slots_keep_each_outcome() {
    let info = Info {
        target: Slots::new(slot(0), [slot(99)]),
    };
    let reply = info
        .reply(&succeeded(&format!(
            r#"{{"0": {STOPPED}, "99": {NOT_FOUND}}}"#
        )))
        .unwrap();
    assert_eq!(reply[&slot(0)].as_ref().unwrap().name, "first");
    assert!(matches!(
        reply[&slot(99)],
        Err(Fault::Manager {
            code: ErrorCode::SlotNotFound,
            ..
        })
    ));
}

#[test]
fn one_listed_slot_answers_with_a_bare_object() {
    let info = Info {
        target: Slots::one(slot(0)),
    };
    let reply = info.reply(&succeeded(STOPPED)).unwrap();
    assert_eq!(reply.keys().copied().collect::<Vec<_>>(), [slot(0)]);
}

#[test]
fn all_slots_accepts_a_keyed_map_and_a_bare_object() {
    let info = Info { target: AllSlots };
    let keyed = info
        .reply(&succeeded(&format!(
            r#"{{"0": {STOPPED}, "2": {RUNNING}}}"#
        )))
        .unwrap();
    assert_eq!(
        keyed.keys().copied().collect::<Vec<_>>(),
        [slot(0), slot(2)]
    );
    let bare = info.reply(&succeeded(RUNNING)).unwrap();
    assert_eq!(bare.keys().copied().collect::<Vec<_>>(), [slot(2)]);
}

#[test]
fn unknown_boot_stage_is_a_fault_naming_the_field() {
    let reply = RUNNING.replace("start_finished", "warming_up");
    let fault = Info { target: slot(2) }
        .reply(&succeeded(&reply))
        .unwrap_err();
    let Fault::Unrecognized { field, value, raw } = fault else {
        panic!("expected an unrecognized value");
    };
    assert_eq!(
        (field.as_str(), value.as_str()),
        ("player_state", "warming_up")
    );
    assert!(raw.contains("\"adb_port\":16448"));
}

#[test]
fn unknown_error_code_is_a_fault_keeping_the_reply() {
    let fault = Info { target: slot(0) }
        .reply(&failed(r#"{"errcode": -999, "errmsg": "new failure"}"#))
        .unwrap_err();
    let Fault::Unrecognized { field, value, raw } = fault else {
        panic!("expected an unrecognized value");
    };
    assert_eq!((field.as_str(), value.as_str()), ("errcode", "-999"));
    assert!(raw.contains("new failure"));
}

#[test]
fn help_text_is_malformed() {
    let fault = Info { target: slot(0) }
        .reply(&failed("\nOVERVIEW: A utility for control mumu player.\n"))
        .unwrap_err();
    assert!(matches!(fault, Fault::Malformed { .. }));
}

#[test]
fn create_reports_the_new_slots() {
    let create = Create {
        count: NonZeroU32::new(1).unwrap(),
    };
    let created = create
        .reply(&succeeded(r#"{"2": {"errcode": 0, "errmsg": ""}}"#))
        .unwrap();
    assert_eq!(created.slots, [slot(2)]);
    assert!(created.failed.is_empty());

    let two = Create {
        count: NonZeroU32::new(2).unwrap(),
    };
    assert!(matches!(
        two.reply(&succeeded(r#"{"2": {"errcode": 0, "errmsg": ""}}"#)),
        Err(Fault::Malformed { .. })
    ));
}

#[test]
fn version_is_read_from_the_reply() {
    let version = Version
        .reply(&succeeded(r#"{"version": "6.8.9.0"}"#))
        .unwrap();
    assert_eq!(version, ManagerVersion("6.8.9.0".to_owned()));
}

#[test]
fn write_reply_names_the_keys_the_manager_dropped() {
    let write = WriteSettings {
        slot: slot(2),
        settings: OneOrMore::new(
            Setting::ScreenBrightness(Brightness::new(40).unwrap()),
            [
                Setting::VerticalSync(true),
                Setting::Resolution(Resolution::Phone(Size::Medium)),
            ],
        ),
    };
    let echo =
        r#"{"resolution_mode": "phone.2", "screen_brightness": "40", "vertical_sync": "true"}"#;
    assert_eq!(write.reply(&succeeded(echo)), Ok(()));

    let dropped = r#"{"screen_brightness": "40", "vertical_sync": "true"}"#;
    assert_eq!(
        write.reply(&succeeded(dropped)),
        Err(Fault::Ignored {
            keys: vec!["resolution_mode".to_owned()]
        })
    );

    let refused = r#"{"errcode": -108, "errmsg": "player setting value invalid"}"#;
    assert!(matches!(
        write.reply(&failed(refused)),
        Err(Fault::Manager {
            code: ErrorCode::InvalidSettingValue,
            ..
        })
    ));
}

#[test]
fn settings_are_read_back_as_typed_values() {
    let read = ReadSettings {
        slot: slot(2),
        kinds: OneOrMore::new(
            SettingKind::ScreenBrightness,
            [SettingKind::VerticalSync, SettingKind::Resolution],
        ),
    };
    let preset = r#"{
        "resolution_dpi.custom": "240.000000",
        "resolution_height.custom": "900.000000",
        "resolution_mode": "tablet.1",
        "resolution_width.custom": "1600.000000",
        "screen_brightness": "100",
        "vertical_sync": "true"
    }"#;
    assert_eq!(
        read.reply(&succeeded(preset)).unwrap(),
        [
            Setting::ScreenBrightness(Brightness::new(100).unwrap()),
            Setting::VerticalSync(true),
            Setting::Resolution(Resolution::Tablet(Size::Large)),
        ]
    );

    let custom = preset.replace("tablet.1", "custom");
    assert_eq!(
        read.reply(&succeeded(&custom)).unwrap()[2],
        Setting::Resolution(Resolution::Custom(
            CustomResolution::new(1600, 900, 240).unwrap()
        ))
    );

    let unknown = preset.replace("tablet.1", "foldable.0");
    assert!(matches!(
        read.reply(&succeeded(&unknown)),
        Err(Fault::Unrecognized { field, value, .. })
            if field == "resolution_mode" && value == "foldable.0"
    ));

    let unreadable = r#"{"errcode": -102, "errmsg": "key not readable"}"#;
    assert!(matches!(
        read.reply(&failed(unreadable)),
        Err(Fault::Manager {
            code: ErrorCode::KeyNotReadable,
            ..
        })
    ));
}

#[test]
fn screen_reports_what_the_slot_actually_has() {
    let read = ReadScreen { slot: slot(2) };
    let slot_form = r#"{"resolution_dpi": "320.000000", "resolution_height": "1280.000000", "resolution_width": "720.000000"}"#;
    assert_eq!(
        read.reply(&succeeded(slot_form)).unwrap(),
        Screen {
            width: 720,
            height: 1280,
            dpi: 320
        }
    );
    let global_form =
        r#"{"resolution_dpi": "160", "resolution_height": "720", "resolution_width": "1280"}"#;
    assert_eq!(read.reply(&succeeded(global_form)).unwrap().width, 1280);
}

#[test]
fn slot_keyed_replies_survive_json() {
    let reply = Info { target: AllSlots }
        .reply(&succeeded(&format!(
            r#"{{"0": {STOPPED}, "2": {RUNNING}}}"#
        )))
        .unwrap();
    survives_json(&reply);
    survives_json(&BTreeMap::from([(
        slot(3),
        Err::<SlotInfo, _>(Fault::Ignored { keys: vec![] }),
    )]));
}
