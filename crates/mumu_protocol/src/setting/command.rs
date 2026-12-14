use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{facts::Reader, wire, Setting, SettingFacts, SettingKind};
use crate::{
    reply::{self, Object},
    text::{flag, switch, words},
    Accepted, Command, Data, Fault, HostPath, OneOrMore, Output, Target,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Global;

mod sealed {
    pub trait Sealed {}
    impl<T: crate::Target> Sealed for T {}
    impl Sealed for super::Global {}
}

pub trait Scope: sealed::Sealed {
    type Reply<T: Data>: Data;

    fn selection(&self) -> Vec<String>;

    fn each<T: Data>(
        &self,
        output: &Output,
        one: impl Fn(Object) -> Result<T, Fault>,
    ) -> Result<Self::Reply<T>, Fault>;
}

impl<S: Target> Scope for S {
    type Reply<T: Data> = S::Each<T>;

    fn selection(&self) -> Vec<String> {
        vec!["--vmindex".to_owned(), self.selector()]
    }

    fn each<T: Data>(
        &self,
        output: &Output,
        one: impl Fn(Object) -> Result<T, Fault>,
    ) -> Result<Self::Reply<T>, Fault> {
        Target::each(self, output, one)
    }
}

impl Scope for Global {
    type Reply<T: Data> = T;

    fn selection(&self) -> Vec<String> {
        Vec::new()
    }

    fn each<T: Data>(
        &self,
        output: &Output,
        one: impl Fn(Object) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        one(reply::whole(output)?)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WriteSettings<S> {
    pub scope: S,
    pub settings: OneOrMore<Setting>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WriteSettingsFile<S> {
    pub scope: S,
    pub file: HostPath,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReadSettings<S> {
    pub scope: S,
    pub kinds: OneOrMore<SettingKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReadWritableSettings<S> {
    pub scope: S,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReadAllSettings<S> {
    pub scope: S,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReadScreen<S> {
    pub scope: S,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DescribeSettings<S> {
    pub scope: S,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Screen {
    pub width: u16,
    pub height: u16,
    pub dpi: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AllSettings {
    pub settings: Vec<Setting>,
    pub facts: SettingFacts,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyDescription {
    pub description: String,
    pub readable: bool,
    pub writable: bool,
    pub options: Vec<String>,
}

#[derive(Deserialize)]
struct Described {
    desc: String,
    readable: bool,
    writable: bool,
    #[serde(default)]
    option_values: Vec<String>,
}

impl<S: Scope> Command for WriteSettings<S> {
    type Reply = S::Reply<Accepted>;

    fn args(&self) -> Vec<String> {
        let mut args = setting(&self.scope);
        for (key, value) in self.settings.iter().flat_map(wire::pairs) {
            flag(&mut args, "--key", key);
            flag(&mut args, "--value", value);
        }
        args
    }

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault> {
        self.scope.each(output, |echoed| {
            let ignored: Vec<String> = self
                .settings
                .iter()
                .flat_map(wire::pairs)
                .map(|(key, _)| key)
                .filter(|key| !echoed.contains_key(*key))
                .map(str::to_owned)
                .collect();
            if ignored.is_empty() {
                Ok(Accepted)
            } else {
                Err(Fault::Ignored { keys: ignored })
            }
        })
    }
}

impl<S: Scope> Command for WriteSettingsFile<S> {
    type Reply = S::Reply<Vec<String>>;

    fn args(&self) -> Vec<String> {
        let mut args = setting(&self.scope);
        flag(&mut args, "--path", &self.file.0);
        args
    }

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault> {
        self.scope
            .each(output, |echoed| Ok(echoed.keys().cloned().collect()))
    }
}

impl<S: Scope> Command for ReadSettings<S> {
    type Reply = S::Reply<Vec<Setting>>;

    fn args(&self) -> Vec<String> {
        let mut args = setting(&self.scope);
        let mut asked: Vec<&str> = Vec::new();
        for key in self.kinds.iter().flat_map(|kind| wire::keys(*kind)) {
            if !asked.contains(&key) {
                asked.push(key);
                flag(&mut args, "--key", key);
            }
        }
        args
    }

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault> {
        self.scope.each(output, |values| {
            self.kinds
                .iter()
                .map(|kind| wire::read(*kind, &values))
                .collect()
        })
    }
}

impl<S: Scope> Command for ReadWritableSettings<S> {
    type Reply = S::Reply<Vec<Setting>>;

    fn args(&self) -> Vec<String> {
        let mut args = setting(&self.scope);
        switch(&mut args, "--all_writable", true);
        args
    }

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault> {
        self.scope.each(output, |values| every(&values))
    }
}

impl<S: Scope> Command for ReadAllSettings<S> {
    type Reply = S::Reply<AllSettings>;

    fn args(&self) -> Vec<String> {
        let mut args = setting(&self.scope);
        switch(&mut args, "--all", true);
        args
    }

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault> {
        self.scope.each(output, |values| {
            Ok(AllSettings {
                settings: every(&values)?,
                facts: Reader::new(&values).facts()?,
            })
        })
    }
}

impl<S: Scope> Command for ReadScreen<S> {
    type Reply = S::Reply<Screen>;

    fn args(&self) -> Vec<String> {
        let mut args = setting(&self.scope);
        for key in ["resolution_width", "resolution_height", "resolution_dpi"] {
            flag(&mut args, "--key", key);
        }
        args
    }

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault> {
        self.scope.each(output, |values| {
            Ok(Screen {
                width: wire::whole(&values, "resolution_width")?,
                height: wire::whole(&values, "resolution_height")?,
                dpi: wire::whole(&values, "resolution_dpi")?,
            })
        })
    }
}

impl<S: Scope> Command for DescribeSettings<S> {
    type Reply = S::Reply<BTreeMap<String, KeyDescription>>;

    fn args(&self) -> Vec<String> {
        let mut args = setting(&self.scope);
        switch(&mut args, "--all", true);
        switch(&mut args, "--info", true);
        args
    }

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault> {
        self.scope.each(output, |keys| {
            keys.into_iter()
                .map(|(key, described)| {
                    let described: Described = Described::deserialize(&described)
                        .map_err(|error| reply::malformed(&error.to_string(), &described))?;
                    let description = KeyDescription {
                        description: described.desc,
                        readable: described.readable,
                        writable: described.writable,
                        options: described.option_values,
                    };
                    Ok((key, description))
                })
                .collect()
        })
    }
}

fn setting(scope: &impl Scope) -> Vec<String> {
    let mut args = words(["setting"]);
    args.extend(scope.selection());
    args
}

fn every(values: &Object) -> Result<Vec<Setting>, Fault> {
    SettingKind::ALL
        .iter()
        .map(|kind| wire::read(*kind, values))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::Value;

    use super::*;

    const SLOT: &str = include_str!("../../tests/fixtures/6.8.9.0/setting_all_slot.json");
    const GLOBAL: &str = include_str!("../../tests/fixtures/6.8.9.0/setting_all_global.json");
    const DESCRIBED: &str = include_str!("../../tests/fixtures/6.8.9.0/setting_info.json");

    fn object(text: &str) -> Object {
        reply::object(serde_json::from_str(text).unwrap()).unwrap()
    }

    fn typed_keys(values: &Object) -> (BTreeSet<String>, BTreeSet<String>) {
        let reader = Reader::new(values);
        reader.facts().unwrap();
        let settings = SettingKind::ALL
            .iter()
            .flat_map(|kind| kind.keys())
            .map(str::to_owned)
            .collect();
        (settings, reader.consulted())
    }

    #[test]
    fn every_key_the_manager_describes_is_typed() {
        let described = object(DESCRIBED);
        let mut started = object(SLOT);
        started.insert(
            "device_thumbnail".to_owned(),
            Value::String("C:\\boot.png".to_owned()),
        );
        let (settings, facts) = typed_keys(&started);
        let writable: BTreeSet<String> = described
            .iter()
            .filter(|(_, key)| key["writable"] == true)
            .map(|(key, _)| key.clone())
            .collect();
        let read_only: BTreeSet<String> = described
            .iter()
            .filter(|(_, key)| key["writable"] == false && key["readable"] == true)
            .map(|(key, _)| key.clone())
            .collect();
        assert_eq!(settings, writable);
        assert_eq!(facts, read_only);
        assert_eq!(settings.len() + facts.len(), described.len());
    }

    #[test]
    fn global_settings_lack_only_the_device() {
        let (settings, facts) = typed_keys(&object(GLOBAL));
        let slot = typed_keys(&object(SLOT)).1;
        assert_eq!(
            slot.difference(&facts).collect::<Vec<_>>(),
            ["device_create_timestamp"]
        );
        assert_eq!(object(GLOBAL).len(), settings.len() + facts.len());
    }
}
