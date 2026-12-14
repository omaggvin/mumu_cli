mod common;

use std::{net::Ipv4Addr, num::NonZeroU8};

use common::{failed, slot, succeeded, survives_json};
use mumu_protocol::{
    setting::{
        Capacity, DescribeSettings, Global, Gpu, Memory, Performance, ReadAllSettings, ReadScreen,
        ReadSettings, RendererMode, Resolution, Screen, Setting, SettingKind, Size, WriteSettings,
        WriteSettingsFile,
    },
    Accepted, Brightness, Command, CustomResolution, ErrorCode, Fault, HostPath, OneOrMore, Slots,
};

const SLOT: &str = include_str!("fixtures/6.8.9.0/setting_all_slot.json");
const GLOBAL: &str = include_str!("fixtures/6.8.9.0/setting_all_global.json");
const DESCRIBED: &str = include_str!("fixtures/6.8.9.0/setting_info.json");

fn custom_capacity(cores: u8, megabytes: u32) -> Setting {
    Setting::Performance(Performance::Custom(Capacity {
        cpu_cores: NonZeroU8::new(cores).unwrap(),
        memory: Memory::megabytes(megabytes).unwrap(),
    }))
}

#[test]
fn write_reply_names_the_keys_the_manager_dropped() {
    let write = WriteSettings {
        scope: slot(2),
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
    assert_eq!(write.reply(&succeeded(echo)), Ok(Accepted));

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
    assert!(matches!(
        write.reply(&failed(echo)),
        Err(Fault::Exit { .. })
    ));
}

#[test]
fn a_write_to_several_slots_keeps_each_outcome() {
    let write = WriteSettings {
        scope: Slots::new(slot(2), [slot(99)]),
        settings: OneOrMore::one(Setting::VerticalSync(false)),
    };
    assert_eq!(
        write.args(),
        [
            "setting",
            "--vmindex",
            "2,99",
            "--key",
            "vertical_sync",
            "--value",
            "false"
        ]
        .map(str::to_owned)
    );
    let reply = write
        .reply(&succeeded(
            r#"{"2": {"vertical_sync": "false"}, "99": {"errcode": -200, "errmsg": "player index not exists in vms"}}"#,
        ))
        .unwrap();
    assert_eq!(reply[&slot(2)], Ok(Accepted));
    assert!(matches!(
        reply[&slot(99)],
        Err(Fault::Manager {
            code: ErrorCode::SlotNotFound,
            ..
        })
    ));
}

#[test]
fn grouped_settings_spell_every_key_they_need() {
    let pairs = |setting: Setting| {
        WriteSettings {
            scope: Global,
            settings: OneOrMore::one(setting),
        }
        .args()[1..]
            .to_vec()
    };
    assert_eq!(
        pairs(custom_capacity(2, 768)),
        [
            "--key",
            "performance_mode",
            "--value",
            "custom",
            "--key",
            "performance_cpu.custom",
            "--value",
            "2",
            "--key",
            "performance_mem.custom",
            "--value",
            "0.75"
        ]
    );
    assert_eq!(
        pairs(Setting::Gpu(Gpu::Custom("Adreno (TM) 640".to_owned()))),
        [
            "--key",
            "gpu_mode",
            "--value",
            "custom",
            "--key",
            "gpu_model.custom",
            "--value",
            "Adreno (TM) 640"
        ]
    );
    assert_eq!(
        pairs(Setting::PhoneNumber(String::new())),
        ["--key", "phone_number", "--value", "__null__"]
    );
    assert_eq!(
        pairs(Setting::NetBridgeDns1(None)),
        ["--key", "net_bridge_dns1", "--value", "__null__"]
    );
    assert_eq!(
        pairs(Setting::NetBridgeGateway(Some(Ipv4Addr::new(1, 2, 3, 1)))),
        ["--key", "net_bridge_gateway", "--value", "1.2.3.1"]
    );
    assert_eq!(
        pairs(Setting::RendererMode(RendererMode::DirectX)),
        ["--key", "renderer_mode", "--value", "dx"]
    );
    assert_eq!(
        pairs(Setting::ApkAssociation(true)),
        ["--key", "apk_asscciation", "--value", "true"]
    );
}

#[test]
fn settings_are_read_back_as_typed_values() {
    let read = ReadSettings {
        scope: slot(2),
        kinds: OneOrMore::new(
            SettingKind::ScreenBrightness,
            [
                SettingKind::VerticalSync,
                SettingKind::Resolution,
                SettingKind::Performance,
            ],
        ),
    };
    let preset = r#"{
        "performance_cpu.custom": "4",
        "performance_mem.custom": "0.750000",
        "performance_mode": "custom",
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
            custom_capacity(4, 768),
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
    let odd_memory = preset.replace("0.750000", "0.800000");
    assert!(matches!(
        read.reply(&succeeded(&odd_memory)),
        Err(Fault::Unrecognized { field, .. }) if field == "performance_mem.custom"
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
    let read = ReadScreen { scope: slot(2) };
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
    assert_eq!(
        ReadScreen { scope: Global }
            .reply(&succeeded(global_form))
            .unwrap()
            .width,
        1280
    );
}

#[test]
fn settings_match_the_manager_metadata() {
    let described = DescribeSettings { scope: Global }
        .reply(&succeeded(DESCRIBED))
        .unwrap();
    let mut writable: Vec<_> = SettingKind::ALL
        .iter()
        .flat_map(|kind| kind.keys())
        .collect();
    writable.sort_unstable();
    let expected: Vec<_> = described
        .iter()
        .filter(|(_, d)| d.writable)
        .map(|(key, _)| key.as_str())
        .collect();
    assert_eq!(writable, expected);

    let read = ReadAllSettings { scope: slot(2) };
    let row: serde_json::Value = serde_json::from_str(SLOT).unwrap();
    read.reply(&succeeded(SLOT)).unwrap();
    for (key, description) in described {
        if !description.writable {
            let mut broken = row.clone();
            broken[&key] = serde_json::Value::Null;
            assert!(
                read.reply(&succeeded(&broken.to_string())).is_err(),
                "unread field: {key}"
            );
        }
    }
}

#[test]
fn slot_and_global_settings_decode_the_managers_formats() {
    let slot_settings = ReadAllSettings { scope: slot(2) }
        .reply(&succeeded(SLOT))
        .unwrap();
    survives_json(&slot_settings);
    let facts = slot_settings.facts;
    assert!(facts.device_created.is_some());
    assert!(facts.device_thumbnail.is_none());
    assert_eq!(
        facts.offered.memory.first(),
        Some(&Memory::megabytes(768).unwrap())
    );
    assert_eq!(facts.offered.best_memory, Memory::megabytes(6144).unwrap());
    assert_eq!(
        facts.presets.phone.medium,
        Screen {
            width: 720,
            height: 1280,
            dpi: 320
        }
    );
    let global = ReadAllSettings { scope: Global }
        .reply(&succeeded(GLOBAL))
        .unwrap();
    assert!(global.facts.device_created.is_none());
}

#[test]
fn a_settings_file_reports_the_keys_it_changed() {
    let write = WriteSettingsFile {
        scope: slot(2),
        file: HostPath("C:/settings.json".to_owned()),
    };
    assert_eq!(
        write.args(),
        ["setting", "--vmindex", "2", "--path", "C:/settings.json"].map(str::to_owned)
    );
    assert_eq!(
        write
            .reply(&succeeded(
                r#"{"max_frame_rate": "45", "vertical_sync": "false"}"#
            ))
            .unwrap(),
        ["max_frame_rate", "vertical_sync"]
    );
}
