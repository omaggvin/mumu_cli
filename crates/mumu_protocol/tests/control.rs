mod common;

use std::num::NonZeroU32;

use common::{exited, failed, slot, succeeded, survives_json, ACK, NOT_FOUND, NOT_RUNNING};
use mumu_protocol::{
    control::{
        AppState, Control, Coordinates, CpuCap, Launch, LaunchApp, LayoutWindow, Locate, Point,
        ReadAppState, ReadInstalledApps, RunToolCommand, SetCpuCap, ShowWindow, Shutdown,
        ToolCommand, WindowRect,
    },
    Accepted, Adb, AdbExit, AdbInput, AndroidVersion, Command, Engine, EngineState, ErrorCode,
    Fault, Key, Package, ReadEngine, ReadEngines, Sh, ShellInput, ShellText, Slots,
};

#[test]
fn control_addresses_the_target_before_the_action() {
    let launch = Control {
        target: Slots::new(slot(2), [slot(3)]),
        engine: Engine::Version(AndroidVersion::Android15),
        action: Launch {
            package: Some(Package("com.android.settings".to_owned())),
        },
    };
    assert_eq!(
        launch.args(),
        [
            "control",
            "--vmindex",
            "2,3",
            "--version",
            "15",
            "launch",
            "--package",
            "com.android.settings"
        ]
        .map(str::to_owned)
    );
}

#[test]
fn shutdown_needs_an_acknowledgment_for_the_target() {
    let shutdown = Control::new(slot(2), Shutdown);
    for other in ["{}", r#"{"state":"idle"}"#, r#"{"9":{"errcode":0}}"#] {
        assert!(matches!(
            shutdown.reply(&succeeded(other)),
            Err(Fault::Malformed { .. })
        ));
    }
    let both = Control::new(Slots::new(slot(2), [slot(3)]), Shutdown);
    let partial = both
        .reply(&succeeded(r#"{"2":{"errcode":0},"3":{}}"#))
        .unwrap();
    assert_eq!(partial[&slot(2)], Ok(Accepted));
    assert!(matches!(partial[&slot(3)], Err(Fault::Malformed { .. })));
}

#[test]
fn a_missing_slot_refuses_the_request_for_every_slot() {
    let shutdown = Control::new(Slots::new(slot(2), [slot(99)]), Shutdown);
    let refused = shutdown
        .reply(&failed(&format!(r#"{{"2": {ACK}, "99": {NOT_FOUND}}}"#)))
        .unwrap_err();
    let Fault::Refused { slots } = refused else {
        panic!("expected a refusal");
    };
    assert_eq!(slots.keys().copied().collect::<Vec<_>>(), [slot(99)]);
    assert!(matches!(
        shutdown.reply(&failed(&format!(r#"{{"2": {ACK}, "99": {ACK}}}"#))),
        Err(Fault::Exit { .. })
    ));
    assert!(matches!(
        Control::new(slot(2), ShowWindow).reply(&failed(NOT_RUNNING)),
        Err(Fault::Manager {
            code: ErrorCode::NotRunning,
            ..
        })
    ));
}

#[test]
fn a_slot_that_failed_leaves_the_others_served() {
    let launch = Control::new(
        Slots::new(slot(2), [slot(3)]),
        LaunchApp {
            package: Package("com.android.settings".to_owned()),
        },
    );
    let reply = launch
        .reply(&succeeded(&format!(
            r#"{{"3": {NOT_RUNNING}, "2": {ACK}}}"#
        )))
        .unwrap();
    assert_eq!(reply[&slot(2)], Ok(Accepted));
    assert!(matches!(
        reply[&slot(3)],
        Err(Fault::Manager {
            code: ErrorCode::NotRunning,
            ..
        })
    ));
}

#[test]
fn layout_reports_the_window_the_slot_has() {
    let layout = Control::new(
        slot(2),
        LayoutWindow {
            x: Some(40),
            width: Some(10),
            ..LayoutWindow::default()
        },
    );
    assert_eq!(
        layout.args(),
        [
            "control",
            "--vmindex",
            "2",
            "layout_window",
            "--pos_x",
            "40",
            "--size_w",
            "10"
        ]
        .map(str::to_owned)
    );
    let placed = layout
        .reply(&succeeded(
            r#"{"height": 39, "width": 201, "x": 40, "y": 50}"#,
        ))
        .unwrap();
    assert_eq!(
        placed,
        Some(WindowRect {
            x: 40,
            y: 50,
            width: NonZeroU32::new(201).unwrap(),
            height: NonZeroU32::new(39).unwrap(),
        })
    );
    survives_json(&placed);
    assert_eq!(
        layout.reply(&succeeded(r#"{"height": 0, "width": 0, "x": 0, "y": 0}"#)),
        Ok(None)
    );
}

#[test]
fn app_state_and_installed_apps_are_read_per_slot() {
    let state = Control::new(
        slot(2),
        ReadAppState {
            package: Package("com.android.settings".to_owned()),
        },
    );
    assert_eq!(
        state.reply(&succeeded(r#"{"state": "running"}"#)),
        Ok(AppState::Running)
    );
    assert_eq!(
        state.reply(&succeeded(r#"{"state": "not_installed"}"#)),
        Ok(AppState::NotInstalled)
    );
    assert!(matches!(
        state.reply(&succeeded(r#"{"state": "frozen"}"#)),
        Err(Fault::Unrecognized { .. })
    ));
    assert!(matches!(
        state.reply(&succeeded(ACK)),
        Err(Fault::Malformed { .. })
    ));

    let installed = Control::new(slot(2), ReadInstalledApps)
        .reply(&succeeded(
            r#"{
                "active": "app.lawnchair",
                "android": {"app_name": "Android System", "version": "15", "version_code": "35"},
                "app.lawnchair": {"app_name": "Lawnchair", "version": "15.0.0.7", "version_code": "15000007"}
            }"#,
        ))
        .unwrap();
    assert_eq!(installed.active, Some(Package("app.lawnchair".to_owned())));
    assert_eq!(
        installed.apps[&Package("android".to_owned())].name,
        "Android System"
    );
    survives_json(&installed);

    assert_eq!(
        Control::new(
            slot(2),
            LaunchApp {
                package: Package("com.nonexistent.pkg".to_owned())
            }
        )
        .reply(&succeeded(ACK)),
        Ok(Accepted)
    );
}

#[test]
fn tool_inputs_are_spelled_for_the_manager() {
    let args = |command| Control::new(slot(2), RunToolCommand(command)).args()[3..].to_vec();
    assert_eq!(
        args(ToolCommand::Tap(Point { x: 400, y: 300 })),
        ["tool", "cmd", "--cmd", "input tap 400 300"]
    );
    assert_eq!(
        args(ToolCommand::Swipe {
            from: Point { x: 300, y: 400 },
            to: Point { x: 500, y: 400 },
            milliseconds: 100,
        }),
        ["tool", "cmd", "--cmd", "input swipe 300 400 500 400 100"]
    );
    assert_eq!(
        args(ToolCommand::Text("hello".to_owned())),
        ["tool", "cmd", "--cmd", "input_text", "--text", "hello"]
    );

    assert_eq!(CpuCap::new(0), None);
    assert_eq!(CpuCap::new(101), None);
    let cap = Control::new(slot(2), SetCpuCap(CpuCap::new(50).unwrap()));
    assert_eq!(cap.args()[3..], ["tool", "downcpu", "--cap", "50"]);
    let unknown = r#"{"errcode": 500, "errmsg": "unknown error"}"#;
    assert!(matches!(
        cap.reply(&exited(244, unknown)),
        Err(Fault::Manager {
            code: ErrorCode::Unknown,
            ..
        })
    ));

    assert_eq!(Coordinates::new(500.0, 60.0), None);
    assert_eq!(Coordinates::new(f64::NAN, 60.0), None);
    let locate = Control::new(slot(2), Locate(Coordinates::new(10.5, 60.25).unwrap()));
    assert_eq!(
        locate.args()[3..],
        [
            "tool",
            "location",
            "--longitude",
            "10.5",
            "--latitude",
            "60.25"
        ]
    );
}

#[test]
fn shell_text_is_what_the_slot_printed() {
    let sh = Sh {
        slot: slot(2),
        input: ShellInput::Line("getprop ro.build.version.release".to_owned()),
    };
    assert_eq!(
        sh.reply(&succeeded("15\n")),
        Ok(ShellText("15\n".to_owned()))
    );
    let stopped = r#"{"errcode": -201, "errmsg": "vm not running, can not connect NemuShell !!"}"#;
    assert!(matches!(
        sh.reply(&failed(stopped)),
        Err(Fault::Manager {
            code: ErrorCode::NotRunning,
            ..
        })
    ));
    assert_eq!(
        sh.reply(&succeeded(stopped)),
        Ok(ShellText(stopped.to_owned()))
    );
    assert!(matches!(
        sh.reply(&exited(1, "15\n")),
        Err(Fault::Exit { .. })
    ));
    assert_eq!(
        Sh {
            slot: slot(2),
            input: ShellInput::Key(Key::Home)
        }
        .args(),
        ["sh", "--vmindex", "2", "--cmd", "go_home"].map(str::to_owned)
    );
}

#[test]
fn adb_passes_its_exit_through() {
    let adb = Adb {
        slot: slot(2),
        input: AdbInput::Arguments("shell ls /nonexistent".to_owned()),
    };
    let missing = "ls: /nonexistent: No such file or directory\n";
    assert_eq!(
        adb.reply(&exited(1, missing)),
        Ok(AdbExit {
            code: 1,
            stdout: missing.to_owned(),
            stderr: String::new(),
        })
    );
    assert!(matches!(
        adb.reply(&failed(NOT_RUNNING)),
        Err(Fault::Manager { .. })
    ));
}

#[test]
fn engine_installs_are_read_per_version() {
    let one = r#"{"errcode": 0, "errmsg": "", "return": {"errcode": 0, "errmsg": "", "installed": true, "installing": false, "progress": 0, "state": "normal"}}"#;
    let engine = ReadEngine {
        version: AndroidVersion::Android15,
    }
    .reply(&succeeded(one))
    .unwrap();
    assert!(engine.installed);
    assert_eq!(engine.state, EngineState::Normal);

    let both = r#"{"errcode": 0, "errmsg": "", "return": {
        "12": {"errcode": 0, "errmsg": "", "installed": false, "installing": false, "progress": 0, "state": "normal"},
        "15": {"errcode": 0, "errmsg": "", "installed": true, "installing": false, "progress": 0, "state": "normal"}}}"#;
    let engines = ReadEngines.reply(&succeeded(both)).unwrap();
    assert!(!engines[&AndroidVersion::Android12].installed);
    assert!(engines[&AndroidVersion::Android15].installed);
    survives_json(&engines);
    assert!(matches!(
        ReadEngine {
            version: AndroidVersion::Android15
        }
        .reply(&succeeded(both)),
        Err(Fault::Malformed { .. })
    ));
}
