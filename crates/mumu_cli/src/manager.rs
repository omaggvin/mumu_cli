use mumu_protocol::{
    setting::{confirm, ReadSettings, Setting, WriteSettings},
    Command, Fault, OneOrMore, SlotIndex,
};

use crate::Runner;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MuMuManager<R> {
    pub runner: R,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error<E> {
    #[error("runner failed: {0}")]
    Runner(E),
    #[error(transparent)]
    Fault(#[from] Fault),
    #[error("the manager stored other settings than requested")]
    NotStored {
        requested: Vec<Setting>,
        stored: Vec<Setting>,
    },
}

impl<R: Runner> MuMuManager<R> {
    pub async fn run<C: Command>(&self, command: &C) -> Result<C::Reply, Error<R::Error>> {
        let output = self
            .runner
            .run(&command.args())
            .await
            .map_err(Error::Runner)?;
        Ok(command.reply(&output)?)
    }

    pub async fn set(
        &self,
        slot: SlotIndex,
        settings: OneOrMore<Setting>,
    ) -> Result<Vec<Setting>, Error<R::Error>> {
        let kinds = OneOrMore::new(
            settings.first.kind(),
            settings.rest.iter().map(Setting::kind),
        );
        self.run(&WriteSettings {
            slot,
            settings: settings.clone(),
        })
        .await?;
        let stored = self.run(&ReadSettings { slot, kinds }).await?;
        let requested = settings.into_vec();
        if confirm(&requested, &stored) {
            Ok(stored)
        } else {
            Err(Error::NotStored { requested, stored })
        }
    }
}
