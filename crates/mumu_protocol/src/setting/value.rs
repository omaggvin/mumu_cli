use std::{net::Ipv4Addr, num::NonZeroU8};

use serde::{Deserialize, Serialize};

use super::Size;
use crate::{Brightness, CustomResolution, FrameRate, LowFrameRateLimit, OutOfRange};

macro_rules! settings {
    ($( $variant:ident($value:ty) ),* $(,)?) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum Setting {
            $( $variant($value), )*
        }

        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        #[serde(rename_all = "snake_case")]
        pub enum SettingKind {
            $( $variant, )*
        }

        impl SettingKind {
            pub const ALL: &'static [Self] = &[ $( Self::$variant, )* ];
        }

        impl Setting {
            pub fn kind(&self) -> SettingKind {
                match self {
                    $( Self::$variant(_) => SettingKind::$variant, )*
                }
            }
        }
    };
}

settings! {
    PlayerName(String),
    RendererMode(RendererMode),
    RendererStrategy(RendererStrategy),
    ForceDiscreteGraphics(bool),
    ScreenBrightness(Brightness),
    MaxFrameRate(FrameRate),
    DynamicAdjustFrameRate(bool),
    DynamicLowFrameRateLimit(LowFrameRateLimit),
    ShowFrameRate(bool),
    VerticalSync(bool),
    WindowAutoRotate(bool),
    WindowSaveRect(bool),
    WindowSizeFixed(bool),
    SystemDiskReadonly(bool),
    SystemVolumeClose(bool),
    AppKeptLive(bool),
    RootPermission(bool),
    MiniDisk(bool),
    MouseStyle(bool),
    JoystickAutoConnect(bool),
    ApkAssociation(bool),
    QuitConfirm(bool),
    PhoneBrand(String),
    PhoneModel(String),
    PhoneMiit(String),
    PhoneImei(String),
    PhoneNumber(String),
    NetBridgeOpen(bool),
    NetBridgeIpMode(IpMode),
    NetBridgeIpAddr(Option<Ipv4Addr>),
    NetBridgeGateway(Option<Ipv4Addr>),
    NetBridgeSubnetMask(Option<Ipv4Addr>),
    NetBridgeDns1(Option<Ipv4Addr>),
    NetBridgeDns2(Option<Ipv4Addr>),
    NetBridgeCard(String),
    Performance(Performance),
    Gpu(Gpu),
    Resolution(Resolution),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RendererMode {
    Vulkan,
    DirectX,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RendererStrategy {
    Auto,
    Perf,
    Dis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IpMode {
    Dhcp,
    Static,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Performance {
    Low,
    Middle,
    High,
    Custom(Capacity),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Capacity {
    pub cpu_cores: NonZeroU8,
    pub memory: Memory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct Memory {
    quarter_gigabytes: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gpu {
    Low,
    Middle,
    High,
    Custom(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Resolution {
    Tablet(Size),
    Phone(Size),
    Widescreen(Size),
    Custom(CustomResolution),
}

impl Memory {
    pub fn megabytes(megabytes: u32) -> Option<Self> {
        if !megabytes.is_multiple_of(256) {
            return None;
        }
        u16::try_from(megabytes / 256)
            .ok()
            .map(|quarter_gigabytes| Self { quarter_gigabytes })
    }

    pub fn in_megabytes(&self) -> u32 {
        u32::from(self.quarter_gigabytes) * 256
    }

    pub(crate) fn quarter_gigabytes(&self) -> u16 {
        self.quarter_gigabytes
    }

    pub(crate) fn from_quarter_gigabytes(quarter_gigabytes: u16) -> Self {
        Self { quarter_gigabytes }
    }
}

impl TryFrom<u32> for Memory {
    type Error = OutOfRange;

    fn try_from(megabytes: u32) -> Result<Self, OutOfRange> {
        Self::megabytes(megabytes).ok_or(OutOfRange)
    }
}

impl From<Memory> for u32 {
    fn from(memory: Memory) -> u32 {
        memory.in_megabytes()
    }
}
