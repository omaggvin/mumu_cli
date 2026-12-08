use serde::{Deserialize, Serialize};

use crate::{reply, Command, Fault, Output};

pub const VERIFIED_MANAGER_VERSIONS: &[&str] = &["6.8.9.0"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Version;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ManagerVersion(pub String);

impl ManagerVersion {
    pub fn is_verified(&self) -> bool {
        VERIFIED_MANAGER_VERSIONS.contains(&self.0.as_str())
    }
}

#[derive(Deserialize)]
struct Wire {
    version: String,
}

impl Command for Version {
    type Reply = ManagerVersion;

    fn args(&self) -> Vec<String> {
        vec!["version".to_owned()]
    }

    fn reply(&self, output: &Output) -> Result<ManagerVersion, Fault> {
        let object = reply::object(reply::json(output)?)?;
        reply::accepted(&object)?;
        Ok(ManagerVersion(reply::parsed::<Wire>(object)?.version))
    }
}
