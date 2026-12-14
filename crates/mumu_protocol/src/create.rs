use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU32,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    reply::{self, Keyed},
    target::PerSlot,
    text::{flag, switch, words},
    Accepted, Command, Engine, Fault, HostPath, OneOrMore, Output, SlotIndex, Slots, Target,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Create {
    pub count: NonZeroU32,
    pub mini_disk: bool,
    pub engine: Engine,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CreateAt {
    pub slots: Slots,
    pub mini_disk: bool,
    pub engine: Engine,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CloneSlot<T> {
    pub source: T,
    pub copies: NonZeroU32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Import {
    pub files: OneOrMore<HostPath>,
    pub copies: NonZeroU32,
    pub engine: Engine,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Created {
    pub slots: Vec<SlotIndex>,
    pub failed: BTreeMap<SlotIndex, Fault>,
}

impl Command for Create {
    type Reply = Created;

    fn args(&self) -> Vec<String> {
        let mut args = words(["create"]);
        flag(&mut args, "--number", self.count);
        switch(&mut args, "--mini", self.mini_disk);
        args.extend(self.engine.args());
        args
    }

    fn reply(&self, output: &Output) -> Result<Created, Fault> {
        let (created, raw) = created(output)?;
        let answered = created.slots.len() + created.failed.len();
        if u32::try_from(answered) != Ok(self.count.get()) {
            return Err(reply::malformed(
                "a reply covering a different number of slots than requested",
                &raw,
            ));
        }
        Ok(created)
    }
}

impl Command for CreateAt {
    type Reply = PerSlot<Accepted>;

    fn args(&self) -> Vec<String> {
        let mut args = words(["create"]);
        flag(&mut args, "--vmindex", self.slots.selector());
        switch(&mut args, "--mini", self.mini_disk);
        args.extend(self.engine.args());
        args
    }

    fn reply(&self, output: &Output) -> Result<PerSlot<Accepted>, Fault> {
        let (mut answers, raw) = keyed(output)?;
        let requested: BTreeSet<SlotIndex> = self.slots.iter().copied().collect();
        if answers.keys().any(|slot| !requested.contains(slot)) {
            return Err(reply::malformed(
                "an answer about a slot that was not requested",
                &raw,
            ));
        }
        Ok(requested
            .into_iter()
            .map(|slot| {
                let answer = match answers.remove(&slot) {
                    Some(answer) => answer.map(|_| Accepted),
                    None => Err(Fault::Unanswered),
                };
                (slot, answer)
            })
            .collect())
    }
}

impl<T: Target> Command for CloneSlot<T> {
    type Reply = Created;

    fn args(&self) -> Vec<String> {
        let mut args = words(["clone"]);
        flag(&mut args, "--vmindex", self.source.selector());
        flag(&mut args, "--number", self.copies);
        args
    }

    fn reply(&self, output: &Output) -> Result<Created, Fault> {
        let (answers, raw) = keyed(output)?;
        let Some(sources) = self.source.slots() else {
            return Ok(sorted(answers));
        };
        let about_sources = answers.keys().any(|slot| sources.contains(slot));
        if about_sources {
            let slots: BTreeMap<SlotIndex, Fault> = answers
                .into_iter()
                .filter_map(|(slot, answer)| answer.err().map(|fault| (slot, fault)))
                .collect();
            if slots.is_empty() {
                return Err(reply::malformed(
                    "a clone reply naming its sources without a failure",
                    &raw,
                ));
            }
            return Err(Fault::Refused { slots });
        }
        let distinct: BTreeSet<&SlotIndex> = sources.iter().collect();
        let expected =
            u64::try_from(distinct.len()).unwrap_or(u64::MAX) * u64::from(self.copies.get());
        if distinct.len() == sources.len() && u64::try_from(answers.len()) != Ok(expected) {
            return Err(reply::malformed(
                "a reply covering a different number of slots than requested",
                &raw,
            ));
        }
        Ok(sorted(answers))
    }
}

impl Command for Import {
    type Reply = Created;

    fn args(&self) -> Vec<String> {
        let mut args = words(["import"]);
        for file in self.files.iter() {
            flag(&mut args, "--path", &file.0);
        }
        flag(&mut args, "--number", self.copies);
        args.extend(self.engine.args());
        args
    }

    fn reply(&self, output: &Output) -> Result<Created, Fault> {
        created(output).map(|(created, _)| created)
    }
}

fn keyed(output: &Output) -> Result<(Keyed, Value), Fault> {
    let object = reply::object(reply::json(output)?)?;
    reply::accepted(&object)?;
    let raw = Value::Object(object.clone());
    if object.is_empty() || !reply::is_keyed(&object) {
        reply::finished(output)?;
        return Err(reply::malformed("a reply that names no slot", &raw));
    }
    Ok((reply::keyed(output, object)?, raw))
}

fn created(output: &Output) -> Result<(Created, Value), Fault> {
    let (answers, raw) = keyed(output)?;
    Ok((sorted(answers), raw))
}

fn sorted(answers: Keyed) -> Created {
    let mut created = Created {
        slots: Vec::new(),
        failed: BTreeMap::new(),
    };
    for (slot, answer) in answers {
        match answer {
            Ok(_) => created.slots.push(slot),
            Err(fault) => {
                created.failed.insert(slot, fault);
            }
        }
    }
    created
}
