use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU32,
};

use mumu_protocol::{
    control::{
        Action, CloseApp, Control, Coordinates, CpuCap, CreateShortcut, DeleteShortcut, Gyro,
        HideWindow, InstallApp, Launch, LaunchApp, LayoutWindow, Locate, ReadAppState,
        ReadInstalledApps, Restart, RunToolCommand, SetCpuCap, ShowWindow, Shutdown, ToolCommand,
        ToolFunction, TriggerToolFunction, UninstallApp,
    },
    setting::{
        DescribeSettings, Global, ReadAllSettings, ReadSettings, ReadWritableSettings, Setting,
        SettingKind, WriteSettings, WriteSettingsFile,
    },
    Adb, AdbInput, AllSlots, AndroidVersion, CancelEngineInstall, CancelUpgrade, CloneSlot,
    CloseMain, Command, Create, CreateAt, Delete, Driver, Engine, Export, HostPath, Import, Info,
    InstallDriver, InstallEngine, KillMain, LaunchMain, OneOrMore, Package, ReadEngine,
    ReadEngines, ReadSimulated, ReadUpgrade, Rename, SetManagerLog, Sh, ShellInput, Simulate,
    Simulated, SlotIndex, Slots, SortWindows, UninstallDriver, Upgrade, Version,
};

const HELP: &str = include_str!("fixtures/6.8.9.0/help.txt");

struct Surface {
    entries: BTreeSet<String>,
    takes_value: BTreeMap<String, bool>,
}

fn manager_surface() -> Surface {
    let mut surface = Surface {
        entries: BTreeSet::new(),
        takes_value: BTreeMap::new(),
    };
    for page in HELP.split("\n# ") {
        let (header, body) = page.split_once('\n').unwrap();
        let path = header
            .trim_start_matches("# ")
            .rsplit_once(" exit=")
            .unwrap()
            .0
            .trim();
        if body.contains("SUBCOMMANDS:") {
            continue;
        }
        let usage = body
            .lines()
            .find_map(|line| line.strip_prefix("USAGE: "))
            .unwrap();
        surface.entries.insert(path.to_owned());
        for option in usage.split('[').skip(1) {
            let option = option.split(']').next().unwrap();
            let (flag, value) = match option.split_once(' ') {
                Some((flag, _)) => (flag, true),
                None => (option, false),
            };
            let known = surface.takes_value.insert(flag.to_owned(), value);
            assert!(known.is_none() || known == Some(value), "{flag}");
            surface.entries.insert(format!("{path} {flag}"));
        }
    }
    surface
}

fn entries(surface: &Surface, args: &[String]) -> BTreeSet<String> {
    let mut path = Vec::new();
    let mut flags = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg.starts_with("--") {
            let takes_value = *surface
                .takes_value
                .get(arg)
                .unwrap_or_else(|| panic!("{arg} is no manager flag"));
            if takes_value {
                args.next().unwrap();
            }
            flags.push(arg.clone());
        } else {
            path.push(arg.clone());
        }
    }
    let path = path.join(" ");
    flags
        .into_iter()
        .map(|flag| format!("{path} {flag}"))
        .chain([path.clone()])
        .collect()
}

fn controls<A>(action: A) -> Vec<Vec<String>>
where
    A: Action<SlotIndex> + Clone,
{
    vec![
        Control::new(SlotIndex(0), action.clone()).args(),
        Control {
            target: SlotIndex(0),
            engine: Engine::Version(AndroidVersion::Android15),
            action,
        }
        .args(),
    ]
}

fn every_command() -> Vec<Vec<String>> {
    let slot = SlotIndex(0);
    let one = NonZeroU32::MIN;
    let android = Engine::Version(AndroidVersion::Android15);
    let path = HostPath("C:/file".to_owned());
    let package = Package("com.example".to_owned());
    let kinds = OneOrMore::one(SettingKind::VerticalSync);
    let mut commands = vec![
        Version.args(),
        Info { target: AllSlots }.args(),
        Create {
            count: one,
            mini_disk: true,
            engine: android,
        }
        .args(),
        CreateAt {
            slots: Slots::one(slot),
            mini_disk: false,
            engine: Engine::Auto,
        }
        .args(),
        CloneSlot {
            source: slot,
            copies: one,
        }
        .args(),
        Upgrade {
            slot,
            to: Some(AndroidVersion::Android15),
            keep_source: false,
        }
        .args(),
        CancelUpgrade { slot }.args(),
        ReadUpgrade { slot }.args(),
        Delete {
            target: slot,
            detached: true,
            engine: android,
        }
        .args(),
        Rename {
            target: slot,
            name: "name".to_owned(),
        }
        .args(),
        Import {
            files: OneOrMore::one(path.clone()),
            copies: one,
            engine: android,
        }
        .args(),
        Export {
            target: slot,
            directory: path.clone(),
            file_name: Some("name".to_owned()),
            compressed: true,
            engine: android,
        }
        .args(),
        WriteSettings {
            scope: slot,
            settings: OneOrMore::one(Setting::VerticalSync(true)),
        }
        .args(),
        WriteSettingsFile {
            scope: Global,
            file: path.clone(),
        }
        .args(),
        ReadSettings { scope: slot, kinds }.args(),
        ReadWritableSettings { scope: slot }.args(),
        ReadAllSettings { scope: slot }.args(),
        DescribeSettings { scope: slot }.args(),
        Adb {
            slot,
            input: AdbInput::Connect,
        }
        .args(),
        Sh {
            slot,
            input: ShellInput::Line("true".to_owned()),
        }
        .args(),
        Simulate {
            target: slot,
            property: Simulated::Imei,
            value: None,
        }
        .args(),
        ReadSimulated {
            target: slot,
            property: Simulated::Imei,
        }
        .args(),
        SortWindows.args(),
        InstallDriver(Driver::Lwf).args(),
        UninstallDriver(Driver::Lwf).args(),
        SetManagerLog { enabled: true }.args(),
        SetManagerLog { enabled: false }.args(),
        LaunchMain {
            params: Some("params".to_owned()),
            as_admin: true,
        }
        .args(),
        CloseMain.args(),
        KillMain.args(),
        InstallEngine {
            version: AndroidVersion::Android12,
            extra_json: Some("{}".to_owned()),
            simulated: true,
        }
        .args(),
        CancelEngineInstall {
            version: AndroidVersion::Android12,
        }
        .args(),
        ReadEngine {
            version: AndroidVersion::Android12,
        }
        .args(),
        ReadEngines.args(),
    ];
    let actions = [
        controls(Launch {
            package: Some(package.clone()),
        }),
        controls(Shutdown),
        controls(Restart),
        controls(ShowWindow),
        controls(HideWindow),
        controls(LayoutWindow {
            x: Some(0),
            y: Some(0),
            width: Some(1),
            height: Some(1),
        }),
        controls(InstallApp { file: path.clone() }),
        controls(UninstallApp {
            package: package.clone(),
        }),
        controls(LaunchApp {
            package: package.clone(),
        }),
        controls(CloseApp {
            package: package.clone(),
        }),
        controls(ReadAppState {
            package: package.clone(),
        }),
        controls(ReadInstalledApps),
        controls(TriggerToolFunction(ToolFunction::Rotate)),
        controls(RunToolCommand(ToolCommand::Text("text".to_owned()))),
        controls(SetCpuCap(CpuCap::new(50).unwrap())),
        controls(Locate(Coordinates::new(0.0, 0.0).unwrap())),
        controls(Gyro {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }),
        controls(CreateShortcut {
            name: Some("name".to_owned()),
            icon: Some(path),
            package: Some(package),
        }),
        controls(DeleteShortcut),
    ];
    commands.extend(actions.into_iter().flatten());
    commands
}

#[test]
fn the_commands_cover_the_manager_surface_and_nothing_else() {
    let surface = manager_surface();
    let covered: BTreeSet<String> = every_command()
        .iter()
        .flat_map(|args| entries(&surface, args))
        .collect();
    let invented: Vec<&String> = covered.difference(&surface.entries).collect();
    let missing: Vec<&String> = surface.entries.difference(&covered).collect();
    assert!(invented.is_empty(), "outside the manager: {invented:#?}");
    assert!(missing.is_empty(), "left uncovered: {missing:#?}");
}

#[test]
fn the_surface_is_read_from_every_leaf_help_page() {
    let surface = manager_surface();
    let leaves = surface
        .entries
        .iter()
        .filter(|entry| !entry.contains(" --"))
        .count();
    assert_eq!(leaves, 42);
    assert_eq!(surface.entries.len() - leaves, 107);
}
