use serde::{Deserialize, Serialize};

use super::{wire, Setting, SettingKind};
use crate::{reply, Command, Fault, OneOrMore, Output, SlotIndex};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WriteSettings {
    pub slot: SlotIndex,
    pub settings: OneOrMore<Setting>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReadSettings {
    pub slot: SlotIndex,
    pub kinds: OneOrMore<SettingKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReadScreen {
    pub slot: SlotIndex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Screen {
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
}

impl Command for WriteSettings {
    type Reply = ();

    fn args(&self) -> Vec<String> {
        let mut args = setting(self.slot);
        for (key, value) in self.settings.iter().flat_map(wire::pairs) {
            args.extend([
                "--key".to_owned(),
                key.to_owned(),
                "--value".to_owned(),
                value,
            ]);
        }
        args
    }

    fn reply(&self, output: &Output) -> Result<(), Fault> {
        let echoed = reply::object(reply::json(output)?)?;
        reply::accepted(&echoed)?;
        let ignored: Vec<String> = self
            .settings
            .iter()
            .flat_map(wire::pairs)
            .map(|(key, _)| key)
            .filter(|key| !echoed.contains_key(*key))
            .map(str::to_owned)
            .collect();
        if ignored.is_empty() {
            Ok(())
        } else {
            Err(Fault::Ignored { keys: ignored })
        }
    }
}

impl Command for ReadSettings {
    type Reply = Vec<Setting>;

    fn args(&self) -> Vec<String> {
        let mut args = setting(self.slot);
        let mut asked: Vec<&str> = Vec::new();
        for key in self.kinds.iter().flat_map(|kind| wire::keys(*kind)) {
            if !asked.contains(key) {
                asked.push(key);
                args.extend(["--key".to_owned(), (*key).to_owned()]);
            }
        }
        args
    }

    fn reply(&self, output: &Output) -> Result<Vec<Setting>, Fault> {
        let values = reply::object(reply::json(output)?)?;
        reply::accepted(&values)?;
        self.kinds
            .iter()
            .map(|kind| wire::read(*kind, &values))
            .collect()
    }
}

impl Command for ReadScreen {
    type Reply = Screen;

    fn args(&self) -> Vec<String> {
        let mut args = setting(self.slot);
        for key in ["resolution_width", "resolution_height", "resolution_dpi"] {
            args.extend(["--key".to_owned(), key.to_owned()]);
        }
        args
    }

    fn reply(&self, output: &Output) -> Result<Screen, Fault> {
        let values = reply::object(reply::json(output)?)?;
        reply::accepted(&values)?;
        Ok(Screen {
            width: wire::number(&values, "resolution_width")?,
            height: wire::number(&values, "resolution_height")?,
            dpi: wire::number(&values, "resolution_dpi")?,
        })
    }
}

fn setting(slot: SlotIndex) -> Vec<String> {
    vec![
        "setting".to_owned(),
        "--vmindex".to_owned(),
        slot.to_string(),
    ]
}
