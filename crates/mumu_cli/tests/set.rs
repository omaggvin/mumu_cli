use std::{collections::VecDeque, convert::Infallible, sync::Mutex};

use mumu_cli::{
    protocol::{
        setting::{Resolution, Setting, Size},
        Brightness, OneOrMore, Output, SlotIndex,
    },
    Error, MuMuManager, Runner,
};

struct Scripted {
    replies: Mutex<VecDeque<&'static str>>,
    asked: Mutex<Vec<Vec<String>>>,
}

impl Scripted {
    fn new(replies: impl IntoIterator<Item = &'static str>) -> Self {
        Self {
            replies: Mutex::new(replies.into_iter().collect()),
            asked: Mutex::new(Vec::new()),
        }
    }
}

impl Runner for Scripted {
    type Error = Infallible;

    async fn run(&self, args: &[String]) -> Result<Output, Infallible> {
        self.asked.lock().unwrap().push(args.to_vec());
        let stdout = self.replies.lock().unwrap().pop_front().unwrap();
        Ok(Output {
            exit_code: Some(0),
            stdout: stdout.as_bytes().to_vec(),
            stderr: Vec::new(),
        })
    }
}

fn requested() -> OneOrMore<Setting> {
    OneOrMore::new(
        Setting::ScreenBrightness(Brightness::new(40).unwrap()),
        [Setting::Resolution(Resolution::Phone(Size::Medium))],
    )
}

const ECHO: &str = r#"{"resolution_mode": "phone.2", "screen_brightness": "40"}"#;

#[tokio::test]
async fn set_returns_what_the_manager_reads_back() {
    let manager = MuMuManager {
        runner: Scripted::new([
            ECHO,
            r#"{"resolution_mode": "phone.2", "resolution_width.custom": "1600.000000", "resolution_height.custom": "900.000000", "resolution_dpi.custom": "240.000000", "screen_brightness": "40"}"#,
        ]),
    };
    let stored = manager.set(SlotIndex(7), requested()).await.unwrap();
    assert_eq!(stored, requested().into_vec());
    let asked = manager.runner.asked.lock().unwrap();
    assert_eq!(asked.len(), 2);
    assert!(asked
        .iter()
        .all(|args| args[..3] == ["setting", "--vmindex", "7"]));
    assert!(asked[0].contains(&"--value".to_owned()));
    assert!(!asked[1].contains(&"--value".to_owned()));
}

#[tokio::test]
async fn an_echo_the_manager_did_not_store_is_an_error() {
    let manager = MuMuManager {
        runner: Scripted::new([
            ECHO,
            r#"{"resolution_mode": "phone.2", "resolution_width.custom": "1600.000000", "resolution_height.custom": "900.000000", "resolution_dpi.custom": "240.000000", "screen_brightness": "100"}"#,
        ]),
    };
    let error = manager.set(SlotIndex(7), requested()).await.unwrap_err();
    let Error::NotStored { requested, stored } = error else {
        panic!("expected the stored values");
    };
    assert_eq!(
        requested[0],
        Setting::ScreenBrightness(Brightness::new(40).unwrap())
    );
    assert_eq!(
        stored[0],
        Setting::ScreenBrightness(Brightness::new(100).unwrap())
    );
    assert_eq!(requested[1], stored[1]);
}
