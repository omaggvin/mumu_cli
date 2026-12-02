use crate::{Data, Fault, Output};

pub trait Command {
    type Reply: Data;

    fn args(&self) -> Vec<String>;

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault>;
}
