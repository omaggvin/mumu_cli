mod common;

use std::{net::Ipv4Addr, num::NonZeroU8};

use common::{failed, slot, succeeded, survives_json};
use mumu_protocol::{
    setting::{
        Capacity, DescribeSettings, Global, Gpu, IpMode, Memory, Performance, ReadAllSettings,
        ReadScreen, ReadSettings, ReadWritableSettings, RendererMode, Resolution, Screen, Setting,
        SettingKind, Size, WriteSettings, WriteSettingsFile,
    },
    Accepted, Brightness, Command, CustomResolution, ErrorCode, Fault, FrameRate, HostPath,
    LowFrameRateLimit, OneOrMore, Slots,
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
fn value_ranges_follow_what_the_manager_stores() {
    assert!(FrameRate::new(2_147_483_647).is_some());
    assert_eq!(FrameRate::new(2_147_483_648), None);
    assert!(LowFrameRateLimit::new(5).is_some());
    assert!(LowFrameRateLimit::new(60).is_some());
    assert_eq!(LowFrameRateLimit::new(7), None);
    assert_eq!(LowFrameRateLimit::new(65), None);
    assert_eq!(Brightness::new(101), None);
    assert_eq!(CustomResolution::new(379, 900, 240), None);
    assert_eq!(CustomResolution::new(1600, 900, 961), None);
    assert_eq!(Memory::megabytes(700), None);
    assert_eq!(Memory::megabytes(1792).unwrap().in_megabytes(), 1792);
    assert!(serde_json::from_str::<Brightness>("101").is_err());
    assert!(serde_json::from_str::<FrameRate>("2147483648").is_err());
    assert!(serde_json::from_str::<Memory>("700").is_err());
    assert_eq!(
        serde_json::from_str::<LowFrameRateLimit>("15").unwrap(),
        LowFrameRateLimit::new(15).unwrap()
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
    assert_eq!(
        read.args()[3..],
        [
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
            "--key",
            "performance_mode",
            "--key",
            "performance_cpu.custom",
            "--key",
            "performance_mem.custom"
        ]
    );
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
    assert_eq!(
        ReadScreen { scope: Global }.args(),
        [
            "setting",
            "--key",
            "resolution_width",
            "--key",
            "resolution_height",
            "--key",
            "resolution_dpi"
        ]
        .map(str::to_owned)
    );
}

#[test]
fn every_setting_of_a_slot_is_read_at_once() {
    let all = ReadAllSettings { scope: slot(2) }
        .reply(&succeeded(SLOT))
        .unwrap();
    survives_json(&all);
    assert_eq!(
        all.settings.iter().map(Setting::kind).collect::<Vec<_>>(),
        SettingKind::ALL
    );
    assert!(all
        .settings
        .contains(&Setting::Resolution(Resolution::Tablet(Size::Large))));
    assert!(all
        .settings
        .contains(&Setting::Performance(Performance::Middle)));
    assert!(all
        .settings
        .contains(&Setting::NetBridgeIpMode(IpMode::Dhcp)));
    assert!(all.settings.contains(&Setting::NetBridgeIpAddr(None)));
    assert!(all
        .settings
        .contains(&Setting::MaxFrameRate(FrameRate::new(60).unwrap())));

    let facts = all.facts;
    assert_eq!(facts.product_version, "6.8.9.0");
    assert_eq!(
        (facts.limits.width.min, facts.limits.width.max),
        (380, 4096)
    );
    assert_eq!((facts.limits.dpi.min, facts.limits.dpi.max), (10, 960));
    assert_eq!(facts.limits.brightness.max, 100);
    assert_eq!(facts.offered.cpu_cores.first(), Some(&1));
    assert_eq!(facts.offered.best_cpu_cores, 4);
    assert_eq!(
        facts.offered.memory.first(),
        Some(&Memory::megabytes(768).unwrap())
    );
    assert_eq!(facts.offered.best_memory, Memory::megabytes(6144).unwrap());
    assert_eq!(
        facts.offered.low_frame_rate_limits,
        (1..=12).map(|step| step * 5).collect::<Vec<u8>>()
    );
    assert!(facts.offered.bridge_cards.is_empty());
    assert_eq!(facts.presets.cpu_cores.high, 6);
    assert_eq!(facts.presets.memory.low, Memory::megabytes(1024).unwrap());
    assert_eq!(facts.presets.gpu_model.middle, "Adreno (TM) 640");
    assert_eq!(
        facts.presets.phone.medium,
        Screen {
            width: 720,
            height: 1280,
            dpi: 320
        }
    );
    assert_eq!(
        facts.presets.widescreen.very_large,
        Screen {
            width: 3440,
            height: 1440,
            dpi: 480
        }
    );
    assert!(facts.device_created.is_some());
    assert_eq!(facts.device_thumbnail, None);

    let global = ReadAllSettings { scope: Global }
        .reply(&succeeded(GLOBAL))
        .unwrap();
    assert_eq!(global.facts.device_created, None);
    assert_eq!(
        ReadAllSettings { scope: Global }.args(),
        ["setting", "--all"]
    );

    let writable = ReadWritableSettings { scope: slot(2) };
    assert_eq!(
        writable.args(),
        ["setting", "--vmindex", "2", "--all_writable"].map(str::to_owned)
    );
    assert_eq!(writable.reply(&succeeded(SLOT)).unwrap(), all.settings);
}

#[test]
fn key_descriptions_keep_the_offered_options() {
    let described = DescribeSettings { scope: Global }
        .reply(&succeeded(DESCRIBED))
        .unwrap();
    assert_eq!(described.len(), 113);
    assert_eq!(described["renderer_mode"].options, ["vk", "dx"]);
    assert!(described["renderer_mode"].writable);
    assert!(!described["vm_cpu"].writable);
    assert!(described["vm_cpu"].options.is_empty());
    survives_json(&described);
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

#[test]
fn every_setting_kind_names_its_keys() {
    let mut keys: Vec<&str> = SettingKind::ALL
        .iter()
        .flat_map(|kind| kind.keys())
        .collect();
    assert_eq!(keys.len(), 44);
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), 44);
}
