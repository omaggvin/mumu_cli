use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HostPath(pub String);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Package(pub String);

pub(crate) fn words<const N: usize>(words: [&str; N]) -> Vec<String> {
    words.into_iter().map(str::to_owned).collect()
}

pub(crate) fn flag(args: &mut Vec<String>, name: &str, value: impl ToString) {
    args.push(name.to_owned());
    args.push(value.to_string());
}

pub(crate) fn optional(args: &mut Vec<String>, name: &str, value: Option<impl ToString>) {
    if let Some(value) = value {
        flag(args, name, value);
    }
}

pub(crate) fn switch(args: &mut Vec<String>, name: &str, on: bool) {
    if on {
        args.push(name.to_owned());
    }
}
