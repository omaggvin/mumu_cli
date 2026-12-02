use std::{collections::BTreeMap, num::NonZeroU32};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{reply, Command, Fault, Output, SlotIndex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Create {
    pub count: NonZeroU32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Created {
    pub slots: Vec<SlotIndex>,
    pub failed: BTreeMap<SlotIndex, Fault>,
}

impl Command for Create {
    type Reply = Created;

    fn args(&self) -> Vec<String> {
        vec![
            "create".to_owned(),
            "--number".to_owned(),
            self.count.to_string(),
        ]
    }

    fn reply(&self, output: &Output) -> Result<Created, Fault> {
        let object = reply::object(reply::json(output)?)?;
        reply::accepted(&object)?;
        let raw = Value::Object(object.clone());
        let mut created = Created {
            slots: Vec::new(),
            failed: BTreeMap::new(),
        };
        for (key, value) in object {
            let index = key
                .parse::<SlotIndex>()
                .map_err(|_| reply::malformed("a slot key that is no index", &raw))?;
            match reply::object(value).and_then(|slot| reply::accepted(&slot)) {
                Ok(()) => created.slots.push(index),
                Err(fault) => {
                    created.failed.insert(index, fault);
                }
            }
        }
        let answered = created.slots.len() + created.failed.len();
        if u32::try_from(answered) != Ok(self.count.get()) {
            return Err(reply::malformed(
                "a reply covering a different number of slots than requested",
                &raw,
            ));
        }
        created.slots.sort();
        Ok(created)
    }
}
