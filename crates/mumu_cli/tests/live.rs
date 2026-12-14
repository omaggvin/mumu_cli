use std::{
    collections::BTreeMap,
    env, io,
    num::{NonZeroU32, NonZeroU8},
    time::Duration,
};

use mumu_cli::{
    protocol::{
        control::{
            AppState, CloseApp, Control, CpuCap, CreateShortcut, DeleteShortcut, HideWindow,
            Launch, LaunchApp, LayoutWindow, ReadAppState, ReadInstalledApps, SetCpuCap,
            ShowWindow, Shutdown, ToolFunction, TriggerToolFunction,
        },
        setting::{
            Capacity, DescribeSettings, Global, KeyDescription, Memory, Performance,
            ReadAllSettings, ReadScreen, ReadSettings, ReadWritableSettings, Resolution, Setting,
            SettingKind, WriteSettings,
        },
        Accepted, Adb, AdbInput, AllSlots, AndroidVersion, Brightness, CloneSlot, Command, Create,
        CreateAt, CustomResolution, Delete, Engine, ErrorCode, Export, Fault, FrameRate, HostPath,
        Import, Info, OneOrMore, Output, Package, PerSlot, ReadEngine, ReadEngines, ReadSimulated,
        ReadUpgrade, Rename, Sh, ShellInput, Simulate, Simulated, SlotIndex, SlotInfo, SlotState,
        Slots, Stored, UnixMicros, Version,
    },
    Error, MuMuManager, Runner,
};
use tokio::process::Command as Process;

const HELP: &str = include_str!("../../mumu_protocol/tests/fixtures/6.8.9.0/help.txt");
const DESCRIBED: &str =
    include_str!("../../mumu_protocol/tests/fixtures/6.8.9.0/setting_info.json");

struct OverSsh {
    host: String,
    manager: String,
}

fn quoted(word: &str) -> String {
    assert!(
        !word.contains(['"', '\\', '$', '`']),
        "this test runner only quotes plain words: {word}"
    );
    format!("\"{word}\"")
}

impl OverSsh {
    async fn remote(&self, command: &str) -> io::Result<Output> {
        let finished = tokio::time::timeout(
            Duration::from_secs(120),
            Process::new("ssh")
                .args([
                    "-o",
                    "BatchMode=yes",
                    "-o",
                    "LogLevel=ERROR",
                    &self.host,
                    command,
                ])
                .kill_on_drop(true)
                .output(),
        )
        .await??;
        Ok(Output {
            exit_code: finished.status.code(),
            stdout: finished.stdout,
            stderr: finished.stderr,
        })
    }
}

impl Runner for OverSsh {
    type Error = io::Error;

    async fn run(&self, args: &[String]) -> io::Result<Output> {
        let remote = std::iter::once(self.manager.as_str())
            .chain(args.iter().map(String::as_str))
            .map(quoted)
            .collect::<Vec<_>>()
            .join(" ");
        self.remote(&remote).await
    }
}

type Live = MuMuManager<OverSsh>;
type Outcome<T = ()> = Result<T, String>;

fn live() -> Live {
    MuMuManager {
        runner: OverSsh {
            host: env::var("MUMU_SSH_HOST").unwrap(),
            manager: env::var("MUMU_SSH_MANAGER").unwrap(),
        },
    }
}

async fn run<C: Command>(manager: &Live, command: &C) -> Outcome<C::Reply> {
    manager
        .run(command)
        .await
        .map_err(|error| format!("{:?}: {error:?}", command.args()))
}

fn expect(holds: bool, what: impl FnOnce() -> String) -> Outcome {
    if holds {
        Ok(())
    } else {
        Err(what())
    }
}

async fn info(manager: &Live, slot: SlotIndex) -> Outcome<SlotInfo> {
    run(manager, &Info { target: slot }).await
}

async fn eventually(
    manager: &Live,
    slot: SlotIndex,
    what: &str,
    holds: impl Fn(&SlotInfo) -> bool,
) -> Outcome<SlotInfo> {
    let mut seen = None;
    for _ in 0..120 {
        match manager.run(&Info { target: slot }).await {
            Ok(info) if holds(&info) => return Ok(info),
            other => seen = Some(other),
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    Err(format!("slot {slot} never {what}: {seen:?}"))
}

#[tokio::test]
#[ignore = "needs MUMU_SSH_HOST and MUMU_SSH_MANAGER pointing at a live manager"]
async fn the_help_and_setting_keys_match_the_fixtures() {
    let manager = live();
    for page in HELP.split("\n# ") {
        let (header, body) = page.split_once('\n').unwrap();
        let path = header
            .trim_start_matches("# ")
            .rsplit_once(" exit=")
            .unwrap()
            .0
            .trim();
        let mut args: Vec<String> = path.split_whitespace().map(str::to_owned).collect();
        args.push("--help".to_owned());
        let output = manager.runner.run(&args).await.unwrap();
        let text = String::from_utf8_lossy(&output.stdout).replace('\r', "");
        assert_eq!(text.trim(), body.trim(), "{path}");
    }
    let described = manager
        .run(&DescribeSettings { scope: Global })
        .await
        .unwrap();
    let fixture: BTreeMap<String, KeyDescription> = DescribeSettings { scope: Global }
        .reply(&Output {
            exit_code: Some(0),
            stdout: DESCRIBED.as_bytes().to_vec(),
            stderr: Vec::new(),
        })
        .unwrap();
    assert_eq!(described, fixture);
}

#[tokio::test]
#[ignore = "needs MUMU_SSH_HOST and MUMU_SSH_MANAGER pointing at a live manager"]
async fn read_only_commands_parse_against_a_live_manager() {
    let manager = live();
    let version = manager.run(&Version).await.unwrap();
    println!("{version:?} verified={}", version.is_verified());
    let global = manager
        .run(&ReadAllSettings { scope: Global })
        .await
        .unwrap();
    println!("global: {} settings", global.settings.len());
    let engines = manager.run(&ReadEngines).await.unwrap();
    for version in AndroidVersion::ALL {
        let engine = manager.run(&ReadEngine { version }).await.unwrap();
        assert_eq!(engines[&version], engine);
    }
    let slots = manager.run(&Info { target: AllSlots }).await.unwrap();
    for (index, info) in &slots {
        let info = info.as_ref().unwrap();
        println!("{index}: {} {:?}", info.name.len(), info.state);
        let all = manager
            .run(&ReadAllSettings { scope: *index })
            .await
            .unwrap();
        let writable = manager
            .run(&ReadWritableSettings { scope: *index })
            .await
            .unwrap();
        assert_eq!(all.settings.len(), writable.len());
        for (first, second) in all.settings.iter().zip(&writable) {
            assert_eq!(first.kind(), second.kind());
            if info.state == SlotState::ImportFailed
                && matches!(
                    first,
                    Setting::PhoneModel(_)
                        | Setting::PhoneMiit(_)
                        | Setting::PhoneImei(_)
                        | Setting::PhoneBrand(_)
                )
            {
                continue;
            }
            assert_eq!(first, second, "slot {index}");
        }
        let screen = manager.run(&ReadScreen { scope: *index }).await.unwrap();
        assert_eq!(all.facts.screen, screen);
        let upgrade = manager.run(&ReadUpgrade { slot: *index }).await.unwrap();
        println!("{index}: {screen:?} {upgrade:?}");
    }
    assert!(!slots.is_empty());
    let listed = Slots::from_vec(slots.keys().copied().collect()).unwrap();
    let again = manager.run(&Info { target: listed }).await.unwrap();
    assert_eq!(
        again.keys().collect::<Vec<_>>(),
        slots.keys().collect::<Vec<_>>()
    );
    let missing = SlotIndex(slots.keys().last().unwrap().0 + 1000);
    assert!(matches!(
        manager.run(&Info { target: missing }).await,
        Err(Error::Fault(Fault::Manager {
            code: ErrorCode::SlotNotFound,
            ..
        }))
    ));
}

async fn track(
    manager: &Live,
    before: &PerSlot<SlotInfo>,
    mine: &mut BTreeMap<SlotIndex, UnixMicros>,
    slot: SlotIndex,
) -> Outcome<SlotInfo> {
    expect(
        !before.contains_key(&slot) && !mine.contains_key(&slot),
        || format!("manager returned existing slot {slot}"),
    )?;
    let appeared = eventually(manager, slot, "appeared", |_| true).await?;
    mine.insert(slot, appeared.created);
    Ok(appeared)
}

async fn exercise(
    manager: &Live,
    scratch: &str,
    mine: &mut BTreeMap<SlotIndex, UnixMicros>,
) -> Outcome {
    let before = run(manager, &Info { target: AllSlots }).await?;
    let one = NonZeroU32::MIN;

    let created = run(
        manager,
        &Create {
            count: one,
            mini_disk: false,
            engine: Engine::Auto,
        },
    )
    .await?;
    expect(created.failed.is_empty(), || format!("{created:?}"))?;
    let slot = created.slots[0];
    track(manager, &before, mine, slot).await?;
    let absent = SlotIndex(slot.0.checked_add(1000).ok_or("no spare slot index")?);
    expect(!before.contains_key(&absent), || {
        format!("slot {absent} exists")
    })?;

    let name = format!("mumu_cli-live-{slot}");
    run(
        manager,
        &Rename {
            target: slot,
            name: name.clone(),
        },
    )
    .await?;
    eventually(manager, slot, "took its name", |info| info.name == name).await?;

    let settings = OneOrMore::new(
        Setting::ScreenBrightness(Brightness::new(40).unwrap()),
        [
            Setting::VerticalSync(true),
            Setting::MaxFrameRate(FrameRate::new(45).unwrap()),
            Setting::Resolution(Resolution::Custom(
                CustomResolution::new(1000, 700, 200).unwrap(),
            )),
            Setting::Performance(Performance::Custom(Capacity {
                cpu_cores: NonZeroU8::new(2).unwrap(),
                memory: Memory::megabytes(1792).unwrap(),
            })),
            Setting::PhoneModel("mumu_cli live".to_owned()),
        ],
    );
    let stored = manager
        .set(slot, settings.clone())
        .await
        .map_err(|error| format!("set: {error:?}"))?;
    expect(stored == settings.clone().into_vec(), || {
        format!("{stored:?}")
    })?;
    let screen = run(manager, &ReadScreen { scope: slot }).await?;
    expect(
        (screen.width, screen.height, screen.dpi) == (1000, 700, 200),
        || format!("{screen:?}"),
    )?;
    let cleared = run(
        manager,
        &WriteSettings {
            scope: slot,
            settings: OneOrMore::one(Setting::PhoneNumber(String::new())),
        },
    )
    .await?;
    expect(cleared == Accepted, || "clearing a text setting".to_owned())?;
    let several = run(
        manager,
        &ReadSettings {
            scope: Slots::new(slot, [absent]),
            kinds: OneOrMore::one(SettingKind::VerticalSync),
        },
    )
    .await?;
    expect(
        several[&slot] == Ok(vec![Setting::VerticalSync(true)]) && several[&absent].is_err(),
        || format!("{several:?}"),
    )?;

    let imei = Some("863323049158111".to_owned());
    let simulated = run(
        manager,
        &Simulate {
            target: slot,
            property: Simulated::Imei,
            value: imei.clone(),
        },
    )
    .await?;
    expect(simulated == Stored, || "simulate".to_owned())?;
    let held = run(
        manager,
        &ReadSimulated {
            target: slot,
            property: Simulated::Imei,
        },
    )
    .await?;
    expect(held == imei, || format!("{held:?}"))?;
    let nowhere = manager
        .run(&Simulate {
            target: absent,
            property: Simulated::Imei,
            value: imei,
        })
        .await;
    expect(
        matches!(nowhere, Err(Error::Fault(Fault::NotStored { .. }))),
        || format!("{nowhere:?}"),
    )?;

    let again = run(
        manager,
        &CreateAt {
            slots: Slots::one(slot),
            mini_disk: false,
            engine: Engine::Auto,
        },
    )
    .await?;
    expect(again[&slot] == Ok(Accepted), || format!("{again:?}"))?;
    let kept = info(manager, slot).await?;
    expect(kept.name == name, || format!("create at replaced {kept:?}"))?;

    let cloned = run(
        manager,
        &CloneSlot {
            source: slot,
            copies: one,
        },
    )
    .await?;
    expect(cloned.failed.is_empty() && cloned.slots.len() == 1, || {
        format!("{cloned:?}")
    })?;
    track(manager, &before, mine, cloned.slots[0]).await?;

    let file_name = format!("mumu_cli-live-{slot}");
    let exported = run(
        manager,
        &Export {
            target: slot,
            directory: HostPath(scratch.to_owned()),
            file_name: Some(file_name.clone()),
            compressed: true,
            engine: Engine::Auto,
        },
    )
    .await?;
    expect(exported == Accepted, || "export".to_owned())?;
    let imported = run(
        manager,
        &Import {
            files: OneOrMore::one(HostPath(format!("{scratch}/{file_name}.mumudata"))),
            copies: one,
            engine: Engine::Auto,
        },
    )
    .await?;
    expect(
        imported.failed.is_empty() && imported.slots.len() == 1,
        || format!("{imported:?}"),
    )?;
    track(manager, &before, mine, imported.slots[0]).await?;
    eventually(manager, imported.slots[0], "took the file name", |info| {
        info.name == file_name
    })
    .await?;
    let missing = run(
        manager,
        &Import {
            files: OneOrMore::one(HostPath(format!("{scratch}/absent.mumudata"))),
            copies: one,
            engine: Engine::Auto,
        },
    )
    .await?;
    let Some((
        &failed_slot,
        Fault::Manager {
            code: ErrorCode::ImportFailed,
            ..
        },
    )) = missing.failed.first_key_value()
    else {
        return Err(format!("{missing:?}"));
    };
    let failed_import = track(manager, &before, mine, failed_slot).await?;
    expect(
        missing.slots.is_empty()
            && missing.failed.len() == 1
            && failed_import.state == SlotState::ImportFailed,
        || format!("{missing:?} left {failed_import:?}"),
    )?;

    let stopped = manager.run(&Control::new(slot, ShowWindow)).await;
    expect(
        matches!(
            stopped,
            Err(Error::Fault(Fault::Manager {
                code: ErrorCode::NotRunning,
                ..
            }))
        ),
        || format!("{stopped:?}"),
    )?;
    let no_window = run(manager, &Control::new(slot, LayoutWindow::default())).await?;
    expect(no_window.is_none(), || format!("{no_window:?}"))?;

    run(manager, &Control::new(slot, Launch { package: None })).await?;
    eventually(
        manager,
        slot,
        "booted",
        |info| matches!(&info.state, SlotState::Running(running) if running.android_started),
    )
    .await?;

    let installed = run(manager, &Control::new(slot, ReadInstalledApps)).await?;
    let settings_app = Package("com.android.settings".to_owned());
    expect(installed.apps.contains_key(&settings_app), || {
        format!("{} apps", installed.apps.len())
    })?;
    let app_state = || async {
        run(
            manager,
            &Control::new(
                slot,
                ReadAppState {
                    package: settings_app.clone(),
                },
            ),
        )
        .await
    };
    run(
        manager,
        &Control::new(
            slot,
            LaunchApp {
                package: settings_app.clone(),
            },
        ),
    )
    .await?;
    let mut state = app_state().await?;
    for _ in 0..30 {
        if state == AppState::Running {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        state = app_state().await?;
    }
    expect(state == AppState::Running, || format!("{state:?}"))?;
    run(
        manager,
        &Control::new(
            slot,
            CloseApp {
                package: settings_app.clone(),
            },
        ),
    )
    .await?;
    let absent_app = run(
        manager,
        &Control::new(
            slot,
            ReadAppState {
                package: Package("com.absent.app".to_owned()),
            },
        ),
    )
    .await?;
    expect(absent_app == AppState::NotInstalled, || {
        format!("{absent_app:?}")
    })?;

    let placed = run(
        manager,
        &Control::new(
            slot,
            LayoutWindow {
                x: Some(40),
                y: Some(50),
                width: Some(800),
                height: Some(500),
            },
        ),
    )
    .await?;
    expect(
        placed.is_some_and(|window| {
            (window.x, window.y, window.width.get(), window.height.get()) == (40, 50, 800, 500)
        }),
        || format!("{placed:?}"),
    )?;
    run(manager, &Control::new(slot, HideWindow)).await?;
    run(manager, &Control::new(slot, ShowWindow)).await?;
    run(
        manager,
        &Control::new(slot, TriggerToolFunction(ToolFunction::GoHome)),
    )
    .await?;
    run(
        manager,
        &Control::new(slot, SetCpuCap(CpuCap::new(100).unwrap())),
    )
    .await?;
    run(
        manager,
        &Control::new(
            slot,
            CreateShortcut {
                name: Some(format!("mumu_cli-live-{slot}")),
                ..CreateShortcut::default()
            },
        ),
    )
    .await?;
    run(manager, &Control::new(slot, DeleteShortcut)).await?;

    let said = run(
        manager,
        &Sh {
            slot,
            input: ShellInput::Line("echo hi".to_owned()),
        },
    )
    .await?;
    expect(said.0.trim() == "hi", || format!("{said:?}"))?;
    let adb = run(
        manager,
        &Adb {
            slot,
            input: AdbInput::Arguments("shell ls /absent".to_owned()),
        },
    )
    .await?;
    expect(adb.code != 0, || format!("{adb:?}"))?;

    let both = manager
        .run(&Control::new(Slots::new(slot, [absent]), Shutdown))
        .await;
    expect(
        matches!(&both, Err(Error::Fault(Fault::Refused { slots })) if slots.len() == 1),
        || format!("{both:?}"),
    )?;
    tokio::time::sleep(Duration::from_secs(10)).await;
    let spared = info(manager, slot).await?;
    expect(matches!(spared.state, SlotState::Running(_)), || {
        format!("a refused shutdown stopped {spared:?}")
    })?;
    run(manager, &Control::new(slot, Shutdown)).await?;
    eventually(manager, slot, "stopped", |info| {
        info.state == SlotState::Stopped
    })
    .await?;

    let after = run(manager, &Info { target: AllSlots }).await?;
    for (index, was) in &before {
        expect(after.get(index) == Some(was), || {
            format!("slot {index} changed: {:?}", after.get(index))
        })?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "creates and deletes slots; needs MUMU_SSH_HOST, MUMU_SSH_MANAGER and MUMU_SSH_SCRATCH"]
async fn disposable_slots_live_through_every_kind_of_write() {
    let manager = live();
    let scratch = env::var("MUMU_SSH_SCRATCH").unwrap();
    let made = manager
        .runner
        .remote(&format!("mkdir -- {}", quoted(&scratch)))
        .await
        .unwrap();
    assert_eq!(made.exit_code, Some(0), "{made:?}");

    let mut mine = BTreeMap::new();
    let outcome = exercise(&manager, &scratch, &mut mine).await;

    let mut left = Vec::new();
    for (slot, created) in mine {
        let Ok(current) = info(&manager, slot).await else {
            left.push(slot);
            continue;
        };
        if current.created != created {
            left.push(slot);
            continue;
        }
        if matches!(current.state, SlotState::Running(_)) {
            let _ = manager.run(&Control::new(slot, Shutdown)).await;
            if eventually(&manager, slot, "stopped", |info| {
                info.created == created && info.state == SlotState::Stopped
            })
            .await
            .is_err()
            {
                left.push(slot);
                continue;
            }
        }
        let _ = manager
            .run(&Delete {
                target: slot,
                detached: false,
                engine: Engine::Auto,
            })
            .await;
        let gone = matches!(
            manager.run(&Info { target: slot }).await,
            Err(Error::Fault(Fault::Manager {
                code: ErrorCode::SlotNotFound,
                ..
            }))
        );
        if !gone {
            left.push(slot);
        }
    }
    let removed = manager
        .runner
        .remote(&format!("rm -r -- {}", quoted(&scratch)))
        .await
        .unwrap();

    outcome.unwrap();
    assert!(left.is_empty(), "slots left behind: {left:?}");
    assert_eq!(removed.exit_code, Some(0), "{removed:?}");
}
