use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    reply::{self, Object},
    text::{flag, optional, switch, words},
    Accepted, AndroidVersion, Command, Fault, Output,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SortWindows;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Driver {
    Lwf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InstallDriver(pub Driver);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UninstallDriver(pub Driver);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SetManagerLog {
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct LaunchMain {
    pub params: Option<String>,
    pub as_admin: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CloseMain;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KillMain;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InstallEngine {
    pub version: AndroidVersion,
    pub extra_json: Option<String>,
    pub simulated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CancelEngineInstall {
    pub version: AndroidVersion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReadEngine {
    pub version: AndroidVersion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReadEngines;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EngineInstall {
    pub installed: bool,
    pub installing: bool,
    pub progress: u32,
    pub state: EngineState,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineState {
    Normal,
    Other(String),
}

#[derive(Deserialize)]
struct Wire {
    installed: bool,
    installing: bool,
    progress: u32,
    state: String,
}

impl Driver {
    pub fn wire(self) -> &'static str {
        match self {
            Self::Lwf => "lwf",
        }
    }
}

macro_rules! acknowledged {
    ($command:ty, |$this:ident| $args:expr) => {
        impl Command for $command {
            type Reply = Accepted;

            fn args(&self) -> Vec<String> {
                let $this = self;
                $args
            }

            fn reply(&self, output: &Output) -> Result<Accepted, Fault> {
                reply::acknowledgment(reply::whole(output)?)
            }
        }
    };
}

acknowledged!(SortWindows, |_sort| words(["sort"]));
acknowledged!(InstallDriver, |install| {
    let mut args = words(["driver", "install"]);
    flag(&mut args, "--name", install.0.wire());
    args
});
acknowledged!(UninstallDriver, |uninstall| {
    let mut args = words(["driver", "uninstall"]);
    flag(&mut args, "--name", uninstall.0.wire());
    args
});
acknowledged!(SetManagerLog, |log| words([
    "log",
    if log.enabled { "on" } else { "off" }
]));
acknowledged!(LaunchMain, |launch| {
    let mut args = words(["main", "launch"]);
    optional(&mut args, "--params", launch.params.as_ref());
    switch(&mut args, "--admin", launch.as_admin);
    args
});
acknowledged!(CloseMain, |_close| words(["main", "close"]));
acknowledged!(KillMain, |_kill| words(["main", "kill"]));
acknowledged!(InstallEngine, |install| {
    let mut args = words(["main", "engine", "install"]);
    flag(&mut args, "--version", install.version.wire());
    optional(&mut args, "--extra", install.extra_json.as_ref());
    switch(&mut args, "--debug", install.simulated);
    args
});
acknowledged!(CancelEngineInstall, |cancel| {
    let mut args = words(["main", "engine", "cancel"]);
    flag(&mut args, "--version", cancel.version.wire());
    args
});

impl Command for ReadEngine {
    type Reply = EngineInstall;

    fn args(&self) -> Vec<String> {
        let mut args = words(["main", "engine", "state"]);
        flag(&mut args, "--version", self.version.wire());
        args
    }

    fn reply(&self, output: &Output) -> Result<EngineInstall, Fault> {
        install(returned(output)?)
    }
}

impl Command for ReadEngines {
    type Reply = BTreeMap<AndroidVersion, EngineInstall>;

    fn args(&self) -> Vec<String> {
        words(["main", "engine", "state"])
    }

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault> {
        let engines = returned(output)?;
        let raw = engines.clone();
        engines
            .into_iter()
            .map(|(version, engine)| {
                let known = AndroidVersion::from_wire(&version).ok_or_else(|| {
                    reply::unrecognized("version", &Value::String(version.clone()), &raw)
                })?;
                Ok((known, install(reply::object(engine)?)?))
            })
            .collect()
    }
}

fn returned(output: &Output) -> Result<Object, Fault> {
    let mut whole = reply::whole(output)?;
    match whole.remove("return") {
        Some(returned) => reply::object(returned),
        None => Err(reply::malformed(
            "an engine reply without a return value",
            &Value::Object(whole),
        )),
    }
}

fn install(engine: Object) -> Result<EngineInstall, Fault> {
    reply::status(&engine)?;
    let wire: Wire = reply::parsed(engine)?;
    Ok(EngineInstall {
        installed: wire.installed,
        installing: wire.installing,
        progress: wire.progress,
        state: match wire.state.as_str() {
            "normal" => EngineState::Normal,
            _ => EngineState::Other(wire.state),
        },
    })
}
