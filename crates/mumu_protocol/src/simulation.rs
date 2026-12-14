use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    reply::{self, Object},
    text::{flag, words},
    Command, Fault, Output, Target,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Simulated {
    AndroidId,
    MacAddress,
    Imei,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Simulate<T> {
    pub target: T,
    pub property: Simulated,
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReadSimulated<T> {
    pub target: T,
    pub property: Simulated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Stored;

impl Simulated {
    pub const ALL: [Self; 3] = [Self::AndroidId, Self::MacAddress, Self::Imei];

    pub fn wire(self) -> &'static str {
        match self {
            Self::AndroidId => "android_id",
            Self::MacAddress => "mac_address",
            Self::Imei => "imei",
        }
    }
}

impl<T: Target> Command for Simulate<T> {
    type Reply = T::Each<Stored>;

    fn args(&self) -> Vec<String> {
        let mut args = simulation(&self.target, self.property);
        flag(
            &mut args,
            "--simu_value",
            self.value.as_deref().unwrap_or("__null__"),
        );
        args
    }

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault> {
        let requested = self.value.as_deref().unwrap_or_default();
        self.target.each(output, |reply| {
            let stored = held(self.property, reply)?;
            if stored == requested {
                Ok(Stored)
            } else {
                Err(Fault::NotStored {
                    requested: requested.to_owned(),
                    stored,
                })
            }
        })
    }
}

impl<T: Target> Command for ReadSimulated<T> {
    type Reply = T::Each<Option<String>>;

    fn args(&self) -> Vec<String> {
        simulation(&self.target, self.property)
    }

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault> {
        self.target.each(output, |reply| {
            held(self.property, reply).map(|stored| Some(stored).filter(|text| !text.is_empty()))
        })
    }
}

fn simulation(target: &impl Target, property: Simulated) -> Vec<String> {
    let mut args = words(["simulation"]);
    flag(&mut args, "--vmindex", target.selector());
    flag(&mut args, "--simu_key", property.wire());
    args
}

fn held(property: Simulated, reply: Object) -> Result<String, Fault> {
    match reply.get(property.wire()) {
        Some(Value::String(stored)) => Ok(stored.clone()),
        _ => Err(reply::malformed(
            &format!("a simulation reply without the text {}", property.wire()),
            &Value::Object(reply),
        )),
    }
}
