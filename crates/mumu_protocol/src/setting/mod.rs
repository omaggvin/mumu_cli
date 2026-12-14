mod command;
mod facts;
mod mode;
mod value;
mod wire;

pub use command::{
    AllSettings, DescribeSettings, Global, KeyDescription, ReadAllSettings, ReadScreen,
    ReadSettings, ReadWritableSettings, Scope, Screen, WriteSettings, WriteSettingsFile,
};
pub use facts::{Bounds, Limits, Offered, Presets, SettingFacts, Sizes, Tiers};
pub use mode::Size;
pub use value::{
    Capacity, Gpu, IpMode, Memory, Performance, RendererMode, RendererStrategy, Resolution,
    Setting, SettingKind,
};

impl SettingKind {
    pub fn keys(self) -> Vec<&'static str> {
        wire::keys(self)
    }
}
