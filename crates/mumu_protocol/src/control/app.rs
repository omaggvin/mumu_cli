use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{acknowledged, Action};
use crate::{
    reply::{self, Object},
    text::{flag, words},
    Fault, HostPath, Package, SlotIndex,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InstallApp {
    pub file: HostPath,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UninstallApp {
    pub package: Package,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LaunchApp {
    pub package: Package,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CloseApp {
    pub package: Package,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReadAppState {
    pub package: Package,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReadInstalledApps;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppState {
    Running,
    Stopped,
    NotInstalled,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct InstalledApps {
    pub active: Option<Package>,
    pub apps: BTreeMap<Package, App>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct App {
    pub name: String,
    pub version: String,
    pub version_code: String,
}

#[derive(Deserialize)]
struct Wire {
    app_name: String,
    version: String,
    version_code: String,
}

fn app(verb: &str, flag_name: &str, value: &str) -> Vec<String> {
    let mut args = words(["app"]);
    args.push(verb.to_owned());
    flag(&mut args, flag_name, value);
    args
}

acknowledged!(InstallApp, |install| app(
    "install",
    "--apk",
    &install.file.0
));
acknowledged!(UninstallApp, |uninstall| app(
    "uninstall",
    "--package",
    &uninstall.package.0
));
acknowledged!(LaunchApp, |launch| app(
    "launch",
    "--package",
    &launch.package.0
));
acknowledged!(CloseApp, |close| app(
    "close",
    "--package",
    &close.package.0
));

impl Action<SlotIndex> for ReadAppState {
    type Outcome = AppState;

    fn words(&self) -> Vec<String> {
        app("info", "--package", &self.package.0)
    }

    fn outcome(&self, reply: Object) -> Result<AppState, Fault> {
        match reply.get("state").and_then(Value::as_str) {
            Some("running") => Ok(AppState::Running),
            Some("stopped") => Ok(AppState::Stopped),
            Some("not_installed") => Ok(AppState::NotInstalled),
            Some(other) => Err(reply::unrecognized(
                "state",
                &Value::String(other.to_owned()),
                &reply,
            )),
            None => Err(reply::malformed(
                "an app reply without a state",
                &Value::Object(reply),
            )),
        }
    }
}

impl Action<SlotIndex> for ReadInstalledApps {
    type Outcome = InstalledApps;

    fn words(&self) -> Vec<String> {
        words(["app", "info", "--installed"])
    }

    fn outcome(&self, mut reply: Object) -> Result<InstalledApps, Fault> {
        let raw = Value::Object(reply.clone());
        let active = match reply.remove("active") {
            Some(Value::String(package)) if package.is_empty() => None,
            Some(Value::String(package)) => Some(Package(package)),
            Some(_) => return Err(reply::malformed("an active app that is no text", &raw)),
            None => {
                return Err(reply::malformed(
                    "an installed-app reply without the active app",
                    &raw,
                ))
            }
        };
        let apps = reply
            .into_iter()
            .map(|(package, app)| {
                let wire: Wire = reply::parsed(reply::object(app)?)?;
                let app = App {
                    name: wire.app_name,
                    version: wire.version,
                    version_code: wire.version_code,
                };
                Ok((Package(package), app))
            })
            .collect::<Result<_, Fault>>()?;
        Ok(InstalledApps { active, apps })
    }
}
