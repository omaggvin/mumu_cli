use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    reply,
    text::{flag, optional, switch, words},
    Accepted, AndroidVersion, Command, Engine, Fault, HostPath, Output, SlotIndex, Target,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Delete<T> {
    pub target: T,
    pub detached: bool,
    pub engine: Engine,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Rename<T> {
    pub target: T,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Export<T> {
    pub target: T,
    pub directory: HostPath,
    pub file_name: Option<String>,
    pub compressed: bool,
    pub engine: Engine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Upgrade {
    pub slot: SlotIndex,
    pub to: Option<AndroidVersion>,
    pub keep_source: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CancelUpgrade {
    pub slot: SlotIndex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReadUpgrade {
    pub slot: SlotIndex,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpgradeState {
    Idle,
    Other(String),
}

impl<T: Target> Command for Delete<T> {
    type Reply = T::Each<Accepted>;

    fn args(&self) -> Vec<String> {
        let mut args = words(["delete"]);
        flag(&mut args, "--vmindex", self.target.selector());
        args.extend(self.engine.args());
        switch(&mut args, "--no_wait", self.detached);
        args
    }

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault> {
        self.target.each(output, reply::acknowledgment)
    }
}

impl<T: Target> Command for Rename<T> {
    type Reply = T::Each<Accepted>;

    fn args(&self) -> Vec<String> {
        let mut args = words(["rename"]);
        flag(&mut args, "--vmindex", self.target.selector());
        flag(&mut args, "--name", &self.name);
        args
    }

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault> {
        self.target.each(output, reply::acknowledgment)
    }
}

impl<T: Target> Command for Export<T> {
    type Reply = T::Each<Accepted>;

    fn args(&self) -> Vec<String> {
        let mut args = words(["export"]);
        flag(&mut args, "--vmindex", self.target.selector());
        flag(&mut args, "--dir", &self.directory.0);
        optional(&mut args, "--name", self.file_name.as_ref());
        switch(&mut args, "--zip", self.compressed);
        args.extend(self.engine.args());
        args
    }

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault> {
        self.target.each(output, reply::acknowledgment)
    }
}

impl Command for Upgrade {
    type Reply = Accepted;

    fn args(&self) -> Vec<String> {
        let mut args = upgrade(self.slot);
        optional(
            &mut args,
            "--android_version",
            self.to.map(AndroidVersion::wire),
        );
        switch(&mut args, "--no-keep", !self.keep_source);
        args
    }

    fn reply(&self, output: &Output) -> Result<Accepted, Fault> {
        about(self.slot, output)
    }
}

impl Command for CancelUpgrade {
    type Reply = Accepted;

    fn args(&self) -> Vec<String> {
        let mut args = upgrade(self.slot);
        switch(&mut args, "--cancel", true);
        args
    }

    fn reply(&self, output: &Output) -> Result<Accepted, Fault> {
        about(self.slot, output)
    }
}

impl Command for ReadUpgrade {
    type Reply = UpgradeState;

    fn args(&self) -> Vec<String> {
        let mut args = upgrade(self.slot);
        switch(&mut args, "--status", true);
        args
    }

    fn reply(&self, output: &Output) -> Result<UpgradeState, Fault> {
        let object = reply::whole(output)?;
        match object.get("state").and_then(Value::as_str) {
            Some("idle") => Ok(UpgradeState::Idle),
            Some(other) => Ok(UpgradeState::Other(other.to_owned())),
            None => Err(reply::malformed(
                "an upgrade status without a state",
                &Value::Object(object),
            )),
        }
    }
}

fn upgrade(slot: SlotIndex) -> Vec<String> {
    let mut args = words(["upgrade"]);
    flag(&mut args, "--vmindex", slot);
    args
}

fn about(slot: SlotIndex, output: &Output) -> Result<Accepted, Fault> {
    let object = reply::whole(output)?;
    let Some(source) = object.get("source_vmindex") else {
        return reply::acknowledgment(object);
    };
    let answered = source
        .as_u64()
        .and_then(|index| u32::try_from(index).ok())
        .map(SlotIndex)
        .ok_or_else(|| reply::unrecognized("source_vmindex", source, &object))?;
    if answered == slot {
        reply::acknowledgment(object)
    } else {
        Err(Fault::WrongSlot {
            requested: slot,
            answered,
        })
    }
}
