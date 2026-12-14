mod common;

use std::{collections::BTreeMap, num::NonZeroU32};

use common::{exited, failed, slot, succeeded, survives_json, ACK, NOT_FOUND, NOT_RUNNING};
use mumu_protocol::{
    Accepted, AllSlots, AndroidVersion, CancelUpgrade, CloneSlot, Command, Create, CreateAt,
    Created, Delete, Engine, ErrorCode, Every, Export, Fault, HostPath, Import, OneOrMore,
    ReadSimulated, ReadUpgrade, Rename, Simulate, Simulated, Slots, Stored, Upgrade, UpgradeState,
};

fn count(count: u32) -> NonZeroU32 {
    NonZeroU32::new(count).unwrap()
}

fn create(number: u32) -> Create {
    Create {
        count: count(number),
        mini_disk: false,
        engine: Engine::Auto,
    }
}

#[test]
fn create_reports_the_new_slots() {
    let created = create(1)
        .reply(&succeeded(&format!(r#"{{"2": {ACK}}}"#)))
        .unwrap();
    assert_eq!(created.slots, [slot(2)]);
    assert!(created.failed.is_empty());
    survives_json(&created);

    assert!(matches!(
        create(2).reply(&succeeded(&format!(r#"{{"2": {ACK}}}"#))),
        Err(Fault::Malformed { .. })
    ));
    assert!(matches!(
        create(1).reply(&succeeded(ACK)),
        Err(Fault::Malformed { .. })
    ));
}

#[test]
fn create_only_counts_acknowledged_slots() {
    let created = create(2)
        .reply(&succeeded(r#"{"4":{}, "5":{"errcode":0}}"#))
        .unwrap();
    assert_eq!(created.slots, [slot(5)]);
    assert!(matches!(created.failed[&slot(4)], Fault::Malformed { .. }));
}

#[test]
fn create_keeps_the_slot_the_manager_could_not_make() {
    let reply = r#"{"12": {"errcode": 60014, "errmsg": "android engine not installed"}}"#;
    let created = Create {
        engine: Engine::Version(AndroidVersion::Android12),
        ..create(1)
    }
    .reply(&exited(110, reply))
    .unwrap();
    assert!(created.slots.is_empty());
    assert!(matches!(
        created.failed[&slot(12)],
        Fault::Manager {
            code: ErrorCode::EngineNotInstalled,
            ..
        }
    ));
}

#[test]
fn a_failure_exit_without_a_failed_slot_is_a_fault() {
    assert!(matches!(
        create(1).reply(&exited(110, &format!(r#"{{"2": {ACK}}}"#))),
        Err(Fault::Exit { .. })
    ));
}

#[test]
fn create_at_acknowledges_exactly_the_requested_slots() {
    let create = CreateAt {
        slots: Slots::new(slot(21), [slot(22)]),
        mini_disk: false,
        engine: Engine::Auto,
    };
    assert_eq!(
        create.args(),
        ["create", "--vmindex", "21,22"].map(str::to_owned)
    );
    let reply = create
        .reply(&succeeded(&format!(r#"{{"21": {ACK}}}"#)))
        .unwrap();
    assert_eq!(
        reply,
        BTreeMap::from([(slot(21), Ok(Accepted)), (slot(22), Err(Fault::Unanswered))])
    );
    assert!(matches!(
        create.reply(&succeeded(&format!(r#"{{"20": {ACK}}}"#))),
        Err(Fault::Malformed { .. })
    ));
}

#[test]
fn clone_reports_new_slots_and_refusals_about_its_sources() {
    let twice = CloneSlot {
        source: slot(3),
        copies: count(2),
    };
    let created = twice
        .reply(&succeeded(&format!(r#"{{"6": {ACK}, "7": {ACK}}}"#)))
        .unwrap();
    assert_eq!(created.slots, [slot(6), slot(7)]);
    assert!(matches!(
        twice.reply(&succeeded(&format!(r#"{{"6": {ACK}}}"#))),
        Err(Fault::Malformed { .. })
    ));

    let running = r#"{"3": {"errcode": -103, "errmsg": "player is running, command not allowed"}}"#;
    let busy = CloneSlot {
        source: slot(2),
        copies: count(1),
    }
    .reply(&failed(running))
    .unwrap();
    assert_eq!(busy.slots, []);
    assert!(busy.failed.contains_key(&slot(3)));

    let refused = CloneSlot {
        source: Slots::new(slot(2), [slot(99)]),
        copies: count(1),
    }
    .reply(&failed(&format!(r#"{{"2": {ACK}, "99": {NOT_FOUND}}}"#)))
    .unwrap_err();
    let Fault::Refused { slots } = refused else {
        panic!("expected a refusal");
    };
    assert_eq!(slots.keys().copied().collect::<Vec<_>>(), [slot(99)]);

    assert!(matches!(
        CloneSlot {
            source: slot(99),
            copies: count(1),
        }
        .reply(&failed(NOT_FOUND)),
        Err(Fault::Manager {
            code: ErrorCode::SlotNotFound,
            ..
        })
    ));
}

#[test]
fn import_keeps_the_slot_a_failed_file_left_behind() {
    let import = Import {
        files: OneOrMore::new(
            HostPath("C:/a.mumudata".to_owned()),
            [HostPath("C:/b.mumudata".to_owned())],
        ),
        copies: count(1),
        engine: Engine::Auto,
    };
    assert_eq!(
        import.args(),
        [
            "import",
            "--path",
            "C:/a.mumudata",
            "--path",
            "C:/b.mumudata",
            "--number",
            "1"
        ]
        .map(str::to_owned)
    );
    let reply =
        format!(r#"{{"10": {ACK}, "11": {{"errcode": 60010, "errmsg": "player import failed"}}}}"#);
    let imported: Created = import.reply(&succeeded(&reply)).unwrap();
    assert_eq!(imported.slots, [slot(10)]);
    assert!(matches!(
        imported.failed[&slot(11)],
        Fault::Manager {
            code: ErrorCode::ImportFailed,
            ..
        }
    ));
}

#[test]
fn delete_rename_and_export_acknowledge_each_slot() {
    let delete = Delete {
        target: Slots::new(slot(9), [slot(99)]),
        detached: true,
        engine: Engine::Auto,
    };
    assert_eq!(
        delete.args(),
        ["delete", "--vmindex", "9,99", "--no_wait"].map(str::to_owned)
    );
    let deleted = delete
        .reply(&succeeded(&format!(
            r#"{{"9": {ACK}, "99": {NOT_RUNNING}}}"#
        )))
        .unwrap();
    assert_eq!(deleted[&slot(9)], Ok(Accepted));
    assert!(deleted[&slot(99)].is_err());

    let rename = Rename {
        target: slot(2),
        name: "probe".to_owned(),
    };
    assert_eq!(rename.reply(&succeeded(ACK)), Ok(Accepted));
    assert!(rename.reply(&failed(ACK)).is_err());

    let export = Export {
        target: AllSlots,
        directory: HostPath("C:/out".to_owned()),
        file_name: Some("backup".to_owned()),
        compressed: true,
        engine: Engine::Auto,
    };
    assert_eq!(
        export.args(),
        [
            "export",
            "--vmindex",
            "all",
            "--dir",
            "C:/out",
            "--name",
            "backup",
            "--zip"
        ]
        .map(str::to_owned)
    );
    assert_eq!(export.reply(&succeeded(ACK)), Ok(Every::OnlySlot(Accepted)));
    let every = export
        .reply(&succeeded(&format!(r#"{{"4": {ACK}, "5": {ACK}}}"#)))
        .unwrap();
    survives_json(&every);
    assert!(matches!(every, Every::Slots(slots) if slots.len() == 2));
}

#[test]
fn upgrade_replies_name_their_slot() {
    assert_eq!(
        ReadUpgrade { slot: slot(2) }.reply(&succeeded(
            r#"{"error_code": 0, "error_msg": "", "state": "idle"}"#
        )),
        Ok(UpgradeState::Idle)
    );
    let cancelled = r#"{"error_code": 0, "error_msg": "OK", "source_vmindex": 2}"#;
    assert_eq!(
        CancelUpgrade { slot: slot(2) }.reply(&succeeded(cancelled)),
        Ok(Accepted)
    );
    assert_eq!(
        CancelUpgrade { slot: slot(3) }.reply(&succeeded(cancelled)),
        Err(Fault::WrongSlot {
            requested: slot(3),
            answered: slot(2),
        })
    );
    let upgrade = Upgrade {
        slot: slot(2),
        to: Some(AndroidVersion::Android15),
        keep_source: false,
    };
    assert_eq!(
        upgrade.args(),
        [
            "upgrade",
            "--vmindex",
            "2",
            "--android_version",
            "15",
            "--no-keep"
        ]
        .map(str::to_owned)
    );
    let already = r#"{"error_code": 60016, "error_msg": "source vm is already target version", "source_vmindex": 2, "target_version": "15.0", "mode": "copy_upgrade"}"#;
    assert!(matches!(
        upgrade.reply(&exited(112, already)),
        Err(Fault::Manager {
            code: ErrorCode::AlreadyTargetVersion,
            ..
        })
    ));
}

#[test]
fn simulation_tells_stored_from_requested() {
    let simulate = Simulate {
        target: Slots::new(slot(2), [slot(99)]),
        property: Simulated::Imei,
        value: Some("863323049158111".to_owned()),
    };
    assert_eq!(
        simulate.args(),
        [
            "simulation",
            "--vmindex",
            "2,99",
            "--simu_key",
            "imei",
            "--simu_value",
            "863323049158111"
        ]
        .map(str::to_owned)
    );
    let reply = simulate
        .reply(&succeeded(
            r#"{"99": {"imei": ""}, "2": {"imei": "863323049158111"}}"#,
        ))
        .unwrap();
    assert_eq!(reply[&slot(2)], Ok(Stored));
    assert_eq!(
        reply[&slot(99)],
        Err(Fault::NotStored {
            requested: "863323049158111".to_owned(),
            stored: String::new(),
        })
    );

    let clear = Simulate {
        target: slot(2),
        property: Simulated::Imei,
        value: None,
    };
    assert_eq!(clear.args().last().unwrap(), "__null__");
    assert_eq!(clear.reply(&succeeded(r#"{"imei": ""}"#)), Ok(Stored));

    let read = ReadSimulated {
        target: slot(2),
        property: Simulated::AndroidId,
    };
    assert_eq!(
        read.reply(&succeeded(r#"{"android_id": "abcdef0123456789"}"#)),
        Ok(Some("abcdef0123456789".to_owned()))
    );
    assert_eq!(read.reply(&succeeded(r#"{"android_id": ""}"#)), Ok(None));
    assert!(matches!(
        read.reply(&succeeded(r#"{"imei": "1"}"#)),
        Err(Fault::Malformed { .. })
    ));
}
