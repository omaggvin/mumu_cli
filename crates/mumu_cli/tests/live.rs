use std::{env, io};

use mumu_cli::{
    protocol::{
        setting::{ReadScreen, ReadSettings, SettingKind},
        AllSlots, Info, OneOrMore, Output, Version,
    },
    MuMuManager, Runner,
};
use tokio::process::Command;

struct OverSsh {
    host: String,
    manager: String,
}

fn quoted(word: &str) -> String {
    assert!(
        !word.contains(['"', '\\', '$', '`']),
        "this test runner only quotes plain words: {word}"
    );
    format!("\"{word}\"")
}

impl Runner for OverSsh {
    type Error = io::Error;

    async fn run(&self, args: &[String]) -> io::Result<Output> {
        let remote = std::iter::once(self.manager.as_str())
            .chain(args.iter().map(String::as_str))
            .map(quoted)
            .collect::<Vec<_>>()
            .join(" ");
        let finished = Command::new("ssh")
            .args(["-o", "LogLevel=ERROR", &self.host, &remote])
            .output()
            .await?;
        Ok(Output {
            exit_code: finished.status.code(),
            stdout: finished.stdout,
            stderr: finished.stderr,
        })
    }
}

#[tokio::test]
#[ignore = "needs MUMU_SSH_HOST and MUMU_SSH_MANAGER pointing at a live manager"]
async fn read_only_commands_parse_against_a_live_manager() {
    let manager = MuMuManager {
        runner: OverSsh {
            host: env::var("MUMU_SSH_HOST").unwrap(),
            manager: env::var("MUMU_SSH_MANAGER").unwrap(),
        },
    };
    let version = manager.run(&Version).await.unwrap();
    println!("{version:?} verified={}", version.is_verified());
    let slots = manager.run(&Info { target: AllSlots }).await.unwrap();
    for (index, info) in &slots {
        let info = info.as_ref().unwrap();
        println!("{index}: {} {:?}", info.name.len(), info.state);
        let settings = manager
            .run(&ReadSettings {
                slot: *index,
                kinds: OneOrMore::new(
                    SettingKind::ScreenBrightness,
                    [SettingKind::VerticalSync, SettingKind::Resolution],
                ),
            })
            .await
            .unwrap();
        let screen = manager.run(&ReadScreen { slot: *index }).await.unwrap();
        println!("{index}: {settings:?} {screen:?}");
    }
    assert!(!slots.is_empty());
}
