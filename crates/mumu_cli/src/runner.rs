use std::future::Future;

use mumu_protocol::Output;

pub trait Runner {
    type Error;

    fn run(&self, args: &[String]) -> impl Future<Output = Result<Output, Self::Error>> + Send;
}
