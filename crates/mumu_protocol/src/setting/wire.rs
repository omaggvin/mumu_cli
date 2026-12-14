use std::{net::Ipv4Addr, num::NonZeroU8, str::FromStr};

use serde_json::Value;

use super::{
    mode::Mode, Capacity, Gpu, IpMode, Memory, Performance, RendererMode, RendererStrategy,
    Resolution, Setting, SettingKind,
};
use crate::{
    reply::{self, Object},
    Brightness, CustomResolution, Fault, FrameRate, LowFrameRateLimit,
};

pub(crate) const UNSET: &str = "__null__";

const PERFORMANCE_MODE: &str = "performance_mode";
const CUSTOM_CPU: &str = "performance_cpu.custom";
const CUSTOM_MEMORY: &str = "performance_mem.custom";
const GPU_MODE: &str = "gpu_mode";
const CUSTOM_GPU: &str = "gpu_model.custom";
const MODE: &str = "resolution_mode";
const CUSTOM_WIDTH: &str = "resolution_width.custom";
const CUSTOM_HEIGHT: &str = "resolution_height.custom";
const CUSTOM_DPI: &str = "resolution_dpi.custom";

pub(crate) trait Text: Sized {
    fn write(&self) -> String;

    fn read(text: &str) -> Option<Self>;
}

impl Text for bool {
    fn write(&self) -> String {
        self.to_string()
    }

    fn read(text: &str) -> Option<Self> {
        text.parse().ok()
    }
}

impl Text for String {
    fn write(&self) -> String {
        if self.is_empty() {
            UNSET.to_owned()
        } else {
            self.clone()
        }
    }

    fn read(text: &str) -> Option<Self> {
        Some(text.to_owned())
    }
}

impl Text for Option<Ipv4Addr> {
    fn write(&self) -> String {
        match self {
            Some(address) => address.to_string(),
            None => UNSET.to_owned(),
        }
    }

    fn read(text: &str) -> Option<Self> {
        if text.is_empty() {
            Some(None)
        } else {
            text.parse().ok().map(Some)
        }
    }
}

impl Text for Brightness {
    fn write(&self) -> String {
        self.percent().to_string()
    }

    fn read(text: &str) -> Option<Self> {
        Brightness::new(whole_number(text)?)
    }
}

impl Text for FrameRate {
    fn write(&self) -> String {
        self.per_second().to_string()
    }

    fn read(text: &str) -> Option<Self> {
        FrameRate::new(whole_number(text)?)
    }
}

impl Text for LowFrameRateLimit {
    fn write(&self) -> String {
        self.per_second().to_string()
    }

    fn read(text: &str) -> Option<Self> {
        LowFrameRateLimit::new(whole_number(text)?)
    }
}

impl Text for NonZeroU8 {
    fn write(&self) -> String {
        self.to_string()
    }

    fn read(text: &str) -> Option<Self> {
        whole_number(text)
    }
}

impl Text for Memory {
    fn write(&self) -> String {
        let quarters = self.quarter_gigabytes();
        let fraction = ["", ".25", ".5", ".75"][usize::from(quarters % 4)];
        format!("{}{fraction}", quarters / 4)
    }

    fn read(text: &str) -> Option<Self> {
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        let quarters = match fraction.trim_end_matches('0') {
            "" => 0,
            "25" => 1,
            "5" => 2,
            "75" => 3,
            _ => return None,
        };
        whole
            .parse::<u16>()
            .ok()?
            .checked_mul(4)?
            .checked_add(quarters)
            .map(Memory::from_quarter_gigabytes)
    }
}

macro_rules! words {
    ($choice:ty { $( $variant:ident = $word:literal ),* $(,)? }) => {
        impl Text for $choice {
            fn write(&self) -> String {
                match self {
                    $( Self::$variant => $word, )*
                }
                .to_owned()
            }

            fn read(text: &str) -> Option<Self> {
                match text {
                    $( $word => Some(Self::$variant), )*
                    _ => None,
                }
            }
        }
    };
}

words!(RendererMode { Vulkan = "vk", DirectX = "dx" });
words!(RendererStrategy { Auto = "auto", Perf = "perf", Dis = "dis" });
words!(IpMode { Dhcp = "dhcp", Static = "static" });

macro_rules! plain {
    ($( $variant:ident = $key:literal ),* $(,)?) => {
        fn plain_key(kind: SettingKind) -> Option<&'static str> {
            match kind {
                $( SettingKind::$variant => Some($key), )*
                SettingKind::Performance | SettingKind::Gpu | SettingKind::Resolution => None,
            }
        }

        fn plain_pair(setting: &Setting) -> Option<(&'static str, String)> {
            match setting {
                $( Setting::$variant(value) => Some(($key, value.write())), )*
                Setting::Performance(_) | Setting::Gpu(_) | Setting::Resolution(_) => None,
            }
        }

        fn plain_read(kind: SettingKind, values: &Object) -> Option<Result<Setting, Fault>> {
            match kind {
                $( SettingKind::$variant => Some(typed(values, $key).map(Setting::$variant)), )*
                SettingKind::Performance | SettingKind::Gpu | SettingKind::Resolution => None,
            }
        }
    };
}

plain! {
    PlayerName = "player_name",
    RendererMode = "renderer_mode",
    RendererStrategy = "renderer_strategy",
    ForceDiscreteGraphics = "force_discrete_graphics",
    ScreenBrightness = "screen_brightness",
    MaxFrameRate = "max_frame_rate",
    DynamicAdjustFrameRate = "dynamic_adjust_frame_rate",
    DynamicLowFrameRateLimit = "dynamic_low_frame_rate_limit",
    ShowFrameRate = "show_frame_rate",
    VerticalSync = "vertical_sync",
    WindowAutoRotate = "window_auto_rotate",
    WindowSaveRect = "window_save_rect",
    WindowSizeFixed = "window_size_fixed",
    SystemDiskReadonly = "system_disk_readonly",
    SystemVolumeClose = "system_volume_close",
    AppKeptLive = "app_keptlive",
    RootPermission = "root_permission",
    MiniDisk = "mini_disk",
    MouseStyle = "mouse_style",
    JoystickAutoConnect = "joystick_auto_connect",
    ApkAssociation = "apk_asscciation",
    QuitConfirm = "quit_confirm",
    PhoneBrand = "phone_brand",
    PhoneModel = "phone_model",
    PhoneMiit = "phone_miit",
    PhoneImei = "phone_imei",
    PhoneNumber = "phone_number",
    NetBridgeOpen = "net_bridge_open",
    NetBridgeIpMode = "net_bridge_ip_mode",
    NetBridgeIpAddr = "net_bridge_ip_addr",
    NetBridgeGateway = "net_bridge_gateway",
    NetBridgeSubnetMask = "net_bridge_subnet_mask",
    NetBridgeDns1 = "net_bridge_dns1",
    NetBridgeDns2 = "net_bridge_dns2",
    NetBridgeCard = "net_bridge_card",
}

pub(crate) fn keys(kind: SettingKind) -> Vec<&'static str> {
    match kind {
        SettingKind::Performance => vec![PERFORMANCE_MODE, CUSTOM_CPU, CUSTOM_MEMORY],
        SettingKind::Gpu => vec![GPU_MODE, CUSTOM_GPU],
        SettingKind::Resolution => vec![MODE, CUSTOM_WIDTH, CUSTOM_HEIGHT, CUSTOM_DPI],
        plain => plain_key(plain).into_iter().collect(),
    }
}

pub(crate) fn pairs(setting: &Setting) -> Vec<(&'static str, String)> {
    let tier = |key, word: &str| vec![(key, word.to_owned())];
    match setting {
        Setting::Performance(Performance::Low) => tier(PERFORMANCE_MODE, "low"),
        Setting::Performance(Performance::Middle) => tier(PERFORMANCE_MODE, "middle"),
        Setting::Performance(Performance::High) => tier(PERFORMANCE_MODE, "high"),
        Setting::Performance(Performance::Custom(capacity)) => vec![
            (PERFORMANCE_MODE, "custom".to_owned()),
            (CUSTOM_CPU, capacity.cpu_cores.write()),
            (CUSTOM_MEMORY, capacity.memory.write()),
        ],
        Setting::Gpu(Gpu::Low) => tier(GPU_MODE, "low"),
        Setting::Gpu(Gpu::Middle) => tier(GPU_MODE, "middle"),
        Setting::Gpu(Gpu::High) => tier(GPU_MODE, "high"),
        Setting::Gpu(Gpu::Custom(model)) => {
            vec![(GPU_MODE, "custom".to_owned()), (CUSTOM_GPU, model.write())]
        }
        Setting::Resolution(Resolution::Custom(custom)) => vec![
            (MODE, Mode::Custom.text().to_owned()),
            (CUSTOM_WIDTH, custom.width().to_string()),
            (CUSTOM_HEIGHT, custom.height().to_string()),
            (CUSTOM_DPI, custom.dpi().to_string()),
        ],
        Setting::Resolution(preset) => tier(MODE, mode(*preset).text()),
        plain => plain_pair(plain).into_iter().collect(),
    }
}

pub(crate) fn read(kind: SettingKind, values: &Object) -> Result<Setting, Fault> {
    match kind {
        SettingKind::Performance => performance(values).map(Setting::Performance),
        SettingKind::Gpu => gpu(values).map(Setting::Gpu),
        SettingKind::Resolution => resolution(values).map(Setting::Resolution),
        plain => match plain_read(plain, values) {
            Some(setting) => setting,
            None => Err(reply::malformed(
                "a setting kind without a key",
                &Value::Object(values.clone()),
            )),
        },
    }
}

pub(crate) fn typed<T: Text>(values: &Object, key: &str) -> Result<T, Fault> {
    T::read(value(values, key)?).ok_or_else(|| unrecognized(values, key))
}

pub(crate) fn whole<N: FromStr>(values: &Object, key: &str) -> Result<N, Fault> {
    whole_number(value(values, key)?).ok_or_else(|| unrecognized(values, key))
}

pub(crate) fn whole_number<N: FromStr>(text: &str) -> Option<N> {
    let (integer, fraction) = text.split_once('.').unwrap_or((text, ""));
    integer
        .parse()
        .ok()
        .filter(|_| fraction.bytes().all(|digit| digit == b'0'))
}

pub(crate) fn value<'a>(values: &'a Object, key: &str) -> Result<&'a str, Fault> {
    values.get(key).and_then(Value::as_str).ok_or_else(|| {
        reply::malformed(
            &format!("a reply without the text value {key}"),
            &Value::Object(values.clone()),
        )
    })
}

pub(crate) fn unrecognized(values: &Object, key: &str) -> Fault {
    reply::unrecognized(key, values.get(key).unwrap_or(&Value::Null), values)
}

fn performance(values: &Object) -> Result<Performance, Fault> {
    match value(values, PERFORMANCE_MODE)? {
        "low" => Ok(Performance::Low),
        "middle" => Ok(Performance::Middle),
        "high" => Ok(Performance::High),
        "custom" => Ok(Performance::Custom(Capacity {
            cpu_cores: typed(values, CUSTOM_CPU)?,
            memory: typed(values, CUSTOM_MEMORY)?,
        })),
        _ => Err(unrecognized(values, PERFORMANCE_MODE)),
    }
}

fn gpu(values: &Object) -> Result<Gpu, Fault> {
    match value(values, GPU_MODE)? {
        "low" => Ok(Gpu::Low),
        "middle" => Ok(Gpu::Middle),
        "high" => Ok(Gpu::High),
        "custom" => Ok(Gpu::Custom(typed(values, CUSTOM_GPU)?)),
        _ => Err(unrecognized(values, GPU_MODE)),
    }
}

fn resolution(values: &Object) -> Result<Resolution, Fault> {
    match Mode::read(value(values, MODE)?) {
        Some(Mode::Tablet(size)) => Ok(Resolution::Tablet(size)),
        Some(Mode::Phone(size)) => Ok(Resolution::Phone(size)),
        Some(Mode::Widescreen(size)) => Ok(Resolution::Widescreen(size)),
        Some(Mode::Custom) => custom(values).map(Resolution::Custom),
        None => Err(unrecognized(values, MODE)),
    }
}

fn custom(values: &Object) -> Result<CustomResolution, Fault> {
    let (width, height, dpi) = (
        whole(values, CUSTOM_WIDTH)?,
        whole(values, CUSTOM_HEIGHT)?,
        whole(values, CUSTOM_DPI)?,
    );
    CustomResolution::new(width, height, dpi).ok_or_else(|| {
        reply::unrecognized(
            MODE,
            &Value::String(format!("custom {width}x{height}@{dpi}")),
            values,
        )
    })
}

fn mode(resolution: Resolution) -> Mode {
    match resolution {
        Resolution::Tablet(size) => Mode::Tablet(size),
        Resolution::Phone(size) => Mode::Phone(size),
        Resolution::Widescreen(size) => Mode::Widescreen(size),
        Resolution::Custom(_) => Mode::Custom,
    }
}
