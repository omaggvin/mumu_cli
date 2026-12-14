mod app;
mod tool;
mod window;

use crate::{
    reply::Object,
    text::{flag, words},
    Command, Data, Engine, Fault, Output, Target,
};

pub use app::{
    App, AppState, CloseApp, InstallApp, InstalledApps, LaunchApp, ReadAppState, ReadInstalledApps,
    UninstallApp,
};
pub use tool::{
    Coordinates, CpuCap, Gyro, Locate, Point, RunToolCommand, SetCpuCap, ToolCommand, ToolFunction,
    TriggerToolFunction,
};
pub use window::{
    CreateShortcut, DeleteShortcut, HideWindow, LayoutWindow, ShowWindow, WindowRect,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Control<T, A> {
    pub target: T,
    pub engine: Engine,
    pub action: A,
}

impl<T, A> Control<T, A> {
    pub fn new(target: T, action: A) -> Self {
        Self {
            target,
            engine: Engine::Auto,
            action,
        }
    }
}

pub trait Action<T: Target> {
    type Outcome: Data;

    fn words(&self) -> Vec<String>;

    fn outcome(&self, reply: Object) -> Result<Self::Outcome, Fault>;
}

impl<T: Target, A: Action<T>> Command for Control<T, A> {
    type Reply = T::Each<A::Outcome>;

    fn args(&self) -> Vec<String> {
        let mut args = words(["control"]);
        flag(&mut args, "--vmindex", self.target.selector());
        args.extend(self.engine.args());
        args.extend(self.action.words());
        args
    }

    fn reply(&self, output: &Output) -> Result<Self::Reply, Fault> {
        self.target.each(output, |reply| self.action.outcome(reply))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Launch {
    pub package: Option<crate::Package>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shutdown;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Restart;

macro_rules! acknowledged {
    ($action:ty, |$this:ident| $words:expr) => {
        impl<T: crate::Target> crate::control::Action<T> for $action {
            type Outcome = crate::Accepted;

            fn words(&self) -> Vec<String> {
                let $this = self;
                $words
            }

            fn outcome(
                &self,
                reply: crate::reply::Object,
            ) -> Result<crate::Accepted, crate::Fault> {
                crate::reply::acknowledgment(reply)
            }
        }
    };
}
pub(crate) use acknowledged;

acknowledged!(Launch, |launch| {
    let mut args = words(["launch"]);
    crate::text::optional(
        &mut args,
        "--package",
        launch.package.as_ref().map(|package| &package.0),
    );
    args
});
acknowledged!(Shutdown, |_shutdown| words(["shutdown"]));
acknowledged!(Restart, |_restart| words(["restart"]));
