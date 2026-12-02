use std::{collections::VecDeque, convert::Infallible, sync::Mutex};

use mumu_cli::{
    protocol::{
        setting::{Brightness, Setting},
        Info, ManagerVersion, OneOrMore, Output, SlotIndex, SlotState, Version,
    },
    Error, MuMuManager, Runner,
};

struct Scripted {
    replies: Mutex<VecDeque<(Vec<&'static str>, &'static str)>>,
}

impl Scripted {
    fn manager(
        replies: impl IntoIterator<Item = (Vec<&'static str>, &'static str)>,
    ) -> MuMuManager<Self> {
        MuMuManager {
            runner: Self {
                replies: Mutex::new(replies.into_iter().collect()),
            },
        }
    }
}

impl Runner for Scripted {
    type Error = Infallible;

    async fn run(&self, args: &[String]) -> Result<Output, Infallible> {
        let (expected, stdout) = self
            .replies
            .lock()
            .unwrap()
            .pop_front()
            .expect("an unscripted call");
        assert_eq!(args, expected);
        Ok(Output {
            exit_code: Some(0),
            stdout: stdout.as_bytes().to_vec(),
            stderr: Vec::new(),
        })
    }
}

const STOPPED: &str = r#"{
  "android_version": "15.0", "created_timestamp": 1795036951332585, "disk_size_bytes": 639961048,
  "error_code": 0, "hyperv_enabled": true, "index": "0", "info_source": "rpc",
  "is_android_started": false, "is_main": false, "is_process_started": false, "name": "first"
}"#;

fn brightness(percent: u8) -> Setting {
    Setting::ScreenBrightness(Brightness::new(percent).unwrap())
}

#[tokio::test]
async fn commands_run_through_the_runner() {
    let manager = Scripted::manager([
        (vec!["version"], r#"{"version": "6.8.9.0"}"#),
        (vec!["info", "--vmindex", "0"], STOPPED),
    ]);
    assert_eq!(
        manager.run(&Version).await,
        Ok(ManagerVersion("6.8.9.0".to_owned()))
    );
    let info = manager
        .run(&Info {
            target: SlotIndex(0),
        })
        .await
        .unwrap();
    assert_eq!(info.state, SlotState::Stopped);
}

#[tokio::test]
async fn set_returns_what_the_manager_stored() {
    let manager = Scripted::manager([
        (
            vec![
                "setting",
                "--vmindex",
                "0",
                "--key",
                "screen_brightness",
                "--value",
                "40",
            ],
            r#"{"screen_brightness": "40"}"#,
        ),
        (
            vec!["setting", "--vmindex", "0", "--key", "screen_brightness"],
            r#"{"screen_brightness": "40"}"#,
        ),
    ]);
    assert_eq!(
        manager
            .set(SlotIndex(0), OneOrMore::one(brightness(40)))
            .await,
        Ok(vec![brightness(40)])
    );
}

#[tokio::test]
async fn set_fails_when_the_manager_stored_something_else() {
    let manager = Scripted::manager([
        (
            vec![
                "setting",
                "--vmindex",
                "0",
                "--key",
                "screen_brightness",
                "--value",
                "40",
            ],
            r#"{"screen_brightness": "40"}"#,
        ),
        (
            vec!["setting", "--vmindex", "0", "--key", "screen_brightness"],
            r#"{"screen_brightness": "100"}"#,
        ),
    ]);
    assert_eq!(
        manager
            .set(SlotIndex(0), OneOrMore::one(brightness(40)))
            .await,
        Err(Error::NotStored {
            requested: vec![brightness(40)],
            stored: vec![brightness(100)],
        })
    );
}
