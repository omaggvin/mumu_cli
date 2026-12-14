use std::convert::Infallible;

use mumu_cli::{
    protocol::{setting::Setting, OneOrMore, Output, SlotIndex},
    Error, MuMuManager, Runner,
};

struct EchoOnly;

impl Runner for EchoOnly {
    type Error = Infallible;

    async fn run(&self, args: &[String]) -> Result<Output, Infallible> {
        let body = if args.iter().any(|arg| arg == "--value") {
            r#"{"net_bridge_ip_addr":"192.0.2.1"}"#
        } else {
            r#"{"net_bridge_ip_addr":"0.0.0.0"}"#
        };
        Ok(Output {
            exit_code: Some(0),
            stdout: body.as_bytes().to_vec(),
            stderr: Vec::new(),
        })
    }
}

#[tokio::test]
async fn an_echo_the_manager_did_not_store_is_an_error() {
    let manager = MuMuManager { runner: EchoOnly };
    let address = Setting::NetBridgeIpAddr(Some([192, 0, 2, 1].into()));
    let result = manager
        .set(SlotIndex(7), OneOrMore::one(address.clone()))
        .await;
    assert_eq!(
        result,
        Err(Error::NotStored {
            requested: vec![address],
            stored: vec![Setting::NetBridgeIpAddr(Some([0; 4].into()))],
        })
    );
}
