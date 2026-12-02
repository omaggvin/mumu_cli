use std::{io, path::PathBuf};

use mumu_protocol::Output;
use tokio::process::Command;

use crate::Runner;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LocalRunner {
    pub manager: PathBuf,
}

impl Runner for LocalRunner {
    type Error = io::Error;

    async fn run(&self, args: &[String]) -> io::Result<Output> {
        let finished = Command::new(&self.manager).args(args).output().await?;
        Ok(Output {
            exit_code: finished.status.code(),
            stdout: finished.stdout,
            stderr: finished.stderr,
        })
    }
}
