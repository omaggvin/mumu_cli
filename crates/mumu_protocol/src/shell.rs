use serde::{Deserialize, Serialize};

use crate::{
    reply,
    text::{flag, words},
    Command, Fault, Output, SlotIndex,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    Back,
    Home,
    Task,
    Delete,
    Enter,
    Space,
    VolumeUp,
    VolumeDown,
    VolumeMute,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShellInput {
    Line(String),
    Text(String),
    Key(Key),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdbInput {
    Connect,
    Disconnect,
    Arguments(String),
    Text(String),
    Key(Key),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Sh {
    pub slot: SlotIndex,
    pub input: ShellInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Adb {
    pub slot: SlotIndex,
    pub input: AdbInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ShellText(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AdbExit {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Key {
    pub const ALL: [Self; 9] = [
        Self::Back,
        Self::Home,
        Self::Task,
        Self::Delete,
        Self::Enter,
        Self::Space,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::VolumeMute,
    ];

    pub fn wire(self) -> &'static str {
        match self {
            Self::Back => "go_back",
            Self::Home => "go_home",
            Self::Task => "go_task",
            Self::Delete => "key_delete",
            Self::Enter => "key_enter",
            Self::Space => "key_space",
            Self::VolumeUp => "volume_up",
            Self::VolumeDown => "volume_down",
            Self::VolumeMute => "volume_mute",
        }
    }
}

impl ShellInput {
    fn wire(&self) -> String {
        match self {
            Self::Line(line) => line.clone(),
            Self::Text(text) => format!("input_text {text}"),
            Self::Key(key) => key.wire().to_owned(),
        }
    }
}

impl AdbInput {
    fn wire(&self) -> String {
        match self {
            Self::Connect => "connect".to_owned(),
            Self::Disconnect => "disconnect".to_owned(),
            Self::Arguments(arguments) => arguments.clone(),
            Self::Text(text) => format!("input_text {text}"),
            Self::Key(key) => key.wire().to_owned(),
        }
    }
}

impl Command for Sh {
    type Reply = ShellText;

    fn args(&self) -> Vec<String> {
        let mut args = words(["sh"]);
        flag(&mut args, "--vmindex", self.slot);
        flag(&mut args, "--cmd", self.input.wire());
        args
    }

    fn reply(&self, output: &Output) -> Result<ShellText, Fault> {
        refusal(output)?;
        reply::finished(output)?;
        Ok(ShellText(reply::text(&output.stdout)))
    }
}

impl Command for Adb {
    type Reply = AdbExit;

    fn args(&self) -> Vec<String> {
        let mut args = words(["adb"]);
        flag(&mut args, "--vmindex", self.slot);
        flag(&mut args, "--cmd", self.input.wire());
        args
    }

    fn reply(&self, output: &Output) -> Result<AdbExit, Fault> {
        refusal(output)?;
        let Some(code) = output.exit_code else {
            return Err(reply::exit(output));
        };
        Ok(AdbExit {
            code,
            stdout: reply::text(&output.stdout),
            stderr: reply::text(&output.stderr),
        })
    }
}

fn refusal(output: &Output) -> Result<(), Fault> {
    if output.exit_code == Some(0) {
        return Ok(());
    }
    match reply::json(output).and_then(reply::object) {
        Ok(object) => reply::status(&object).map(|_| ()),
        Err(_) => Ok(()),
    }
}
