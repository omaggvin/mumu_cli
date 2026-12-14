mod common;

use std::collections::BTreeMap;

use common::{exited, failed, slot, succeeded, survives_json};
use mumu_protocol::{
    AllSlots, Boot, Command, ErrorCode, Fault, Info, ManagerVersion, SlotInfo, SlotState, Slots,
    Version, WindowHandle,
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

#[test]
fn stopped_slot_has_no_running_details() {
    let info = Info { target: slot(0) };
    let reply: SlotInfo = info.reply(&succeeded(STOPPED)).unwrap();
    survives_json(&reply);
    assert_eq!(reply.index, slot(0));
    assert_eq!(reply.name, "first");
    assert_eq!(reply.state, SlotState::Stopped);
}

#[test]
fn failed_import_is_still_an_identifiable_slot() {
    let failed_import = r#"{
        "android_version":"15.0", "created_timestamp":1797275174596598,
        "disk_size_bytes":0, "error_code":60010, "hyperv_enabled":true,
        "index":"5", "info_source":"rpc", "is_android_started":false,
        "is_main":false, "is_process_started":false, "name":"absent"
    }"#;
    let observed = Info { target: slot(5) }
        .reply(&succeeded(failed_import))
        .unwrap();
    assert_eq!(observed.state, SlotState::ImportFailed);
    assert_eq!(observed.created.0, 1797275174596598);
    survives_json(&observed);
    let batch = succeeded(&format!(r#"{{"0": {STOPPED}, "5": {failed_import}}}"#));
    let all = Info { target: AllSlots }.reply(&batch).unwrap();
    let listed = Info {
        target: Slots::new(slot(0), [slot(5)]),
    }
    .reply(&batch)
    .unwrap();
    assert_eq!(all, listed);
    assert_eq!(all[&slot(5)], Ok(observed));
    assert!(matches!(
        Info { target: slot(4) }.reply(&succeeded(failed_import)),
        Err(Fault::WrongSlot { .. })
    ));
    assert!(matches!(
        Info { target: slot(5) }.reply(&succeeded(r#"{"errcode":60010}"#)),
        Err(Fault::Manager {
            code: ErrorCode::ImportFailed,
            ..
        })
    ));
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
fn version_is_read_from_the_reply() {
    let version = Version
        .reply(&succeeded(r#"{"version": "6.8.9.0"}"#))
        .unwrap();
    assert_eq!(version, ManagerVersion("6.8.9.0".to_owned()));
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

#[test]
fn an_answer_about_another_slot_is_refused() {
    let fault = Info { target: slot(7) }
        .reply(&succeeded(STOPPED))
        .unwrap_err();
    assert_eq!(
        fault,
        Fault::WrongSlot {
            requested: slot(7),
            answered: slot(0),
        }
    );

    let one_listed = Info {
        target: Slots::one(slot(7)),
    }
    .reply(&succeeded(STOPPED))
    .unwrap();
    assert_eq!(
        one_listed,
        BTreeMap::from([(
            slot(7),
            Err(Fault::WrongSlot {
                requested: slot(7),
                answered: slot(0),
            })
        )])
    );
}

#[test]
fn a_key_must_agree_with_the_slot_it_holds() {
    let mislabeled = format!(r#"{{"7": {STOPPED}, "2": {RUNNING}}}"#);
    let wrong = Fault::WrongSlot {
        requested: slot(7),
        answered: slot(0),
    };

    let listed = Info {
        target: Slots::new(slot(7), [slot(2)]),
    }
    .reply(&succeeded(&mislabeled))
    .unwrap();
    assert_eq!(listed[&slot(7)], Err(wrong.clone()));
    assert_eq!(listed[&slot(2)].as_ref().unwrap().index, slot(2));

    let all = Info { target: AllSlots }
        .reply(&succeeded(&mislabeled))
        .unwrap();
    assert_eq!(all[&slot(7)], Err(wrong));
    assert!(all[&slot(2)].is_ok());
}

#[test]
fn listed_slots_are_each_answered_or_marked() {
    let info = Info {
        target: Slots::new(slot(0), [slot(2)]),
    };
    let partial = info
        .reply(&succeeded(&format!(r#"{{"0": {STOPPED}}}"#)))
        .unwrap();
    assert!(partial[&slot(0)].is_ok());
    assert_eq!(partial[&slot(2)], Err(Fault::Unanswered));

    let uninvited = info.reply(&succeeded(&format!(
        r#"{{"0": {STOPPED}, "5": {STOPPED}}}"#
    )));
    assert!(matches!(uninvited, Err(Fault::Malformed { .. })));
}

#[test]
fn a_failure_exit_overrides_a_plausible_reply() {
    let exit = |code| Fault::Exit {
        code,
        stdout: STOPPED.to_owned(),
        stderr: String::new(),
    };
    assert_eq!(
        Info { target: slot(0) }.reply(&failed(STOPPED)),
        Err(exit(Some(127)))
    );
    let killed = mumu_protocol::Output {
        exit_code: None,
        ..succeeded(STOPPED)
    };
    assert_eq!(Info { target: slot(0) }.reply(&killed), Err(exit(None)));
    assert!(matches!(
        Info {
            target: Slots::one(slot(0))
        }
        .reply(&failed(STOPPED)),
        Err(Fault::Exit { .. })
    ));
    assert!(matches!(
        Info { target: AllSlots }.reply(&failed(&format!(r#"{{"0": {STOPPED}}}"#))),
        Err(Fault::Exit { .. })
    ));
    assert!(matches!(
        Version.reply(&exited(1, r#"{"version": "6.8.9.0"}"#)),
        Err(Fault::Exit { code: Some(1), .. })
    ));
}

#[test]
fn a_failure_exit_with_a_failed_slot_refuses_every_slot() {
    let refused = Info {
        target: Slots::new(slot(0), [slot(99)]),
    }
    .reply(&failed(&format!(
        r#"{{"0": {STOPPED}, "99": {NOT_FOUND}}}"#
    )))
    .unwrap_err();
    let Fault::Refused { slots } = refused else {
        panic!("expected a refusal");
    };
    assert_eq!(slots.keys().copied().collect::<Vec<_>>(), [slot(99)]);
}

#[test]
fn a_reported_error_stands_whatever_the_exit() {
    assert!(matches!(
        Info { target: slot(99) }.reply(&succeeded(NOT_FOUND)),
        Err(Fault::Manager {
            code: ErrorCode::SlotNotFound,
            ..
        })
    ));
}

#[test]
fn early_boot_stages_are_known() {
    let reply = Info { target: slot(2) }
        .reply(&succeeded(
            &STARTING_RENDERER.replace("starting_renderer", "starting_vm"),
        ))
        .unwrap();
    assert!(matches!(
        reply.state,
        SlotState::Running(running) if running.boot == Boot::StartingVm
    ));
}

#[test]
fn error_codes_map_one_to_one() {
    for code in ErrorCode::ALL {
        assert_eq!(ErrorCode::from_wire(code.wire()), Some(code));
    }
    assert_eq!(ErrorCode::from_wire(0), None);
}

#[test]
fn every_fault_survives_json() {
    let manager = Fault::Manager {
        code: ErrorCode::SlotNotFound,
        message: "player index not found".to_owned(),
    };
    for fault in [
        manager.clone(),
        Fault::Exit {
            code: None,
            stdout: "out".to_owned(),
            stderr: "err".to_owned(),
        },
        Fault::Unrecognized {
            field: "player_state".to_owned(),
            value: "warming_up".to_owned(),
            raw: "{}".to_owned(),
        },
        Fault::Malformed {
            detail: "expected a JSON object".to_owned(),
            raw: "[]".to_owned(),
        },
        Fault::Ignored {
            keys: vec!["resolution_mode".to_owned()],
        },
        Fault::WrongSlot {
            requested: slot(7),
            answered: slot(0),
        },
        Fault::Unanswered,
        Fault::Refused {
            slots: BTreeMap::from([(slot(99), manager)]),
        },
        Fault::NotStored {
            requested: "1".to_owned(),
            stored: String::new(),
        },
    ] {
        survives_json(&fault);
    }
}
