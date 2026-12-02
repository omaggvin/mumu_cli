use std::{collections::BTreeMap, num::NonZeroU32};

use mumu_protocol::{
    setting::{
        confirm, Brightness, CustomResolution, ReadScreen, ReadSettings, Resolution, Screen,
        Setting, SettingKind, Size, WriteSettings,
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
    assert_eq!(info.args(), ["info", "--vmindex", "0"]);
    let reply: SlotInfo = info.reply(&succeeded(STOPPED)).unwrap();
    assert_eq!(reply.index, slot(0));
    assert_eq!(reply.name, "first");
    assert_eq!(reply.state, SlotState::Stopped);
    survives_json(&reply);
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
    survives_json(&reply);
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
    survives_json(&fault);
}

#[test]
fn several_slots_keep_each_outcome() {
    let info = Info {
        target: Slots::new(slot(0), [slot(99)]),
    };
    assert_eq!(info.args(), ["info", "--vmindex", "0,99"]);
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
    survives_json(&reply);
}

#[test]
fn one_listed_slot_answers_with_a_bare_object() {
    let info = Info {
        target: Slots::one(slot(0)),
    };
    assert_eq!(info.args(), ["info", "--vmindex", "0"]);
    let reply = info.reply(&succeeded(STOPPED)).unwrap();
    assert_eq!(reply.keys().copied().collect::<Vec<_>>(), [slot(0)]);
}

#[test]
fn all_slots_accepts_a_keyed_map_and_a_bare_object() {
    let info = Info { target: AllSlots };
    assert_eq!(info.args(), ["info", "--vmindex", "all"]);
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
    assert_eq!(create.args(), ["create", "--number", "1"]);
    let created = create
        .reply(&succeeded(r#"{"2": {"errcode": 0, "errmsg": ""}}"#))
        .unwrap();
    assert_eq!(created.slots, [slot(2)]);
    assert!(created.failed.is_empty());
    survives_json(&created);

    let two = Create {
        count: NonZeroU32::new(2).unwrap(),
    };
    assert!(matches!(
        two.reply(&succeeded(r#"{"2": {"errcode": 0, "errmsg": ""}}"#)),
        Err(Fault::Malformed { .. })
    ));
}

#[test]
fn version_knows_whether_it_was_verified() {
    assert_eq!(Version.args(), ["version"]);
    let version = Version
        .reply(&succeeded(r#"{"version": "6.8.9.0"}"#))
        .unwrap();
    assert_eq!(version, ManagerVersion("6.8.9.0".to_owned()));
    assert!(version.is_verified());
    assert!(!ManagerVersion("7.0.0.0".to_owned()).is_verified());
}

#[test]
fn settings_are_written_under_the_manager_keys() {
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
    assert_eq!(
        write.args(),
        [
            "setting",
            "--vmindex",
            "2",
            "--key",
            "screen_brightness",
            "--value",
            "40",
            "--key",
            "vertical_sync",
            "--value",
            "true",
            "--key",
            "resolution_mode",
            "--value",
            "phone.2",
        ]
    );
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
fn custom_resolution_is_written_as_mode_and_dimensions() {
    let write = WriteSettings {
        slot: slot(2),
        settings: OneOrMore::one(Setting::Resolution(Resolution::Custom(
            CustomResolution::new(1080, 1920, 480).unwrap(),
        ))),
    };
    assert_eq!(
        write.args(),
        [
            "setting",
            "--vmindex",
            "2",
            "--key",
            "resolution_mode",
            "--value",
            "custom",
            "--key",
            "resolution_width.custom",
            "--value",
            "1080.000000",
            "--key",
            "resolution_height.custom",
            "--value",
            "1920.000000",
            "--key",
            "resolution_dpi.custom",
            "--value",
            "480.000000",
        ]
    );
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
    assert_eq!(
        read.args(),
        [
            "setting",
            "--vmindex",
            "2",
            "--key",
            "screen_brightness",
            "--key",
            "vertical_sync",
            "--key",
            "resolution_mode",
            "--key",
            "resolution_width.custom",
            "--key",
            "resolution_height.custom",
            "--key",
            "resolution_dpi.custom",
        ]
    );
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
fn confirm_spots_a_value_the_manager_changed() {
    let requested = vec![
        Setting::ScreenBrightness(Brightness::new(40).unwrap()),
        Setting::VerticalSync(true),
    ];
    let clamped = vec![
        Setting::ScreenBrightness(Brightness::new(100).unwrap()),
        Setting::VerticalSync(true),
    ];
    assert!(confirm(&requested, &requested.clone()));
    assert!(!confirm(&requested, &clamped));
    assert!(!confirm(&requested, &requested[..1]));
}

#[test]
fn constrained_values_refuse_what_is_out_of_range() {
    assert!(Brightness::new(100).is_some());
    assert!(Brightness::new(101).is_none());
    assert!(CustomResolution::new(380, 4096, 10).is_some());
    assert!(CustomResolution::new(379, 900, 240).is_none());
    assert!(CustomResolution::new(1600, 4097, 240).is_none());
    assert!(CustomResolution::new(1600, 900, 961).is_none());
}

#[test]
fn json_passes_through_the_same_checks() {
    assert!(serde_json::from_str::<Brightness>("100").is_ok());
    assert!(serde_json::from_str::<Brightness>("150").is_err());
    assert!(serde_json::from_str::<Resolution>(
        r#"{"custom": {"width": 100, "height": 900, "dpi": 240}}"#
    )
    .is_err());
    assert_eq!(
        serde_json::from_str::<Resolution>(r#"{"tablet": "large"}"#).unwrap(),
        Resolution::Tablet(Size::Large)
    );
    assert_eq!(
        serde_json::to_string(&Setting::Resolution(Resolution::Custom(
            CustomResolution::new(1600, 900, 240).unwrap()
        )))
        .unwrap(),
        r#"{"resolution":{"custom":{"width":1600,"height":900,"dpi":240}}}"#
    );
    survives_json(&Setting::ScreenBrightness(Brightness::new(40).unwrap()));
    survives_json(&BTreeMap::from([(
        slot(3),
        Err::<SlotInfo, _>(Fault::Ignored { keys: vec![] }),
    )]));
}

#[test]
fn presets_are_four_per_family_and_ordered_largest_first() {
    let reported: serde_json::Map<String, serde_json::Value> = serde_json::from_str(
        r#"{
        "resolution_width.phone.0": "1080.000000", "resolution_height.phone.0": "1920.000000",
        "resolution_width.phone.1": "900.000000", "resolution_height.phone.1": "1600.000000",
        "resolution_width.phone.2": "720.000000", "resolution_height.phone.2": "1280.000000",
        "resolution_width.phone.3": "540.000000", "resolution_height.phone.3": "960.000000",
        "resolution_width.tablet.0": "1920.000000", "resolution_height.tablet.0": "1080.000000",
        "resolution_width.tablet.1": "1600.000000", "resolution_height.tablet.1": "900.000000",
        "resolution_width.tablet.2": "1280.000000", "resolution_height.tablet.2": "720.000000",
        "resolution_width.tablet.3": "960.000000", "resolution_height.tablet.3": "540.000000",
        "resolution_width.widescreen.0": "3440.000000", "resolution_height.widescreen.0": "1440.000000",
        "resolution_width.widescreen.1": "2560.000000", "resolution_height.widescreen.1": "1080.000000",
        "resolution_width.widescreen.2": "1920.000000", "resolution_height.widescreen.2": "864.000000",
        "resolution_width.widescreen.3": "1680.000000", "resolution_height.widescreen.3": "720.000000"
    }"#,
    )
    .unwrap();
    for family in ["tablet", "phone", "widescreen"] {
        let area = |position: usize| -> Option<f64> {
            let side = |axis: &str| -> Option<f64> {
                reported
                    .get(&format!("resolution_{axis}.{family}.{position}"))?
                    .as_str()?
                    .parse()
                    .ok()
            };
            Some(side("width")? * side("height")?)
        };
        let areas: Vec<f64> = (0..4).map(|position| area(position).unwrap()).collect();
        assert!(area(4).is_none(), "{family} has a fifth preset");
        assert!(
            areas.windows(2).all(|pair| pair[0] > pair[1]),
            "{family}: {areas:?}"
        );
    }
}
