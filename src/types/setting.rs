#[derive(Debug, Clone, Copy)]
pub enum RendererMode {
    Vulkan,
    DirectX,
}

impl RendererMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Vulkan => "vk",
            Self::DirectX => "dx",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum RendererStrategy {
    Auto,
    Perf,
    Dis,
}

impl RendererStrategy {
    fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Perf => "perf",
            Self::Dis => "dis",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum PerformanceMode {
    Low,
    Middle,
    High,
    Custom,
}

impl PerformanceMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Middle => "middle",
            Self::High => "high",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum GpuMode {
    Low,
    Middle,
    High,
    Custom,
}

impl GpuMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Middle => "middle",
            Self::High => "high",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ResolutionMode {
    Tablet,
    Phone,
    Widescreen,
    Custom,
}

impl ResolutionMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Tablet => "tablet",
            Self::Phone => "phone",
            Self::Widescreen => "widescreen",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum NetBridgeIpMode {
    Dhcp,
    Static,
}

impl NetBridgeIpMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Dhcp => "dhcp",
            Self::Static => "static",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Setting {
    PlayerName(String),
    RendererMode(RendererMode),
    RendererStrategy(RendererStrategy),
    ForceDiscreteGraphics(bool),
    ScreenBrightness(u8),
    MaxFrameRate(u32),
    DynamicAdjustFrameRate(bool),
    DynamicLowFrameRateLimit(u32),
    ShowFrameRate(bool),
    VerticalSync(bool),
    WindowAutoRotate(bool),
    WindowSaveRect(bool),
    WindowSizeFixed(bool),
    SystemDiskReadonly(bool),
    SystemVolumeClose(bool),
    AppKeptlive(bool),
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
    NetBridgeIpMode(NetBridgeIpMode),
    NetBridgeIpAddr(String),
    NetBridgeGateway(String),
    NetBridgeSubnetMask(String),
    NetBridgeDns1(String),
    NetBridgeDns2(String),
    NetBridgeCard(String),
    PerformanceMode(PerformanceMode),
    PerformanceCpuCustom(u32),
    PerformanceMemCustom(f64),
    GpuMode(GpuMode),
    GpuModelCustom(String),
    ResolutionMode(ResolutionMode),
    ResolutionWidthCustom(f64),
    ResolutionHeightCustom(f64),
    ResolutionDpiCustom(f64),
}

impl Setting {
    pub fn key(&self) -> &'static str {
        match self {
            Self::PlayerName(_) => "player_name",
            Self::RendererMode(_) => "renderer_mode",
            Self::RendererStrategy(_) => "renderer_strategy",
            Self::ForceDiscreteGraphics(_) => "force_discrete_graphics",
            Self::ScreenBrightness(_) => "screen_brightness",
            Self::MaxFrameRate(_) => "max_frame_rate",
            Self::DynamicAdjustFrameRate(_) => "dynamic_adjust_frame_rate",
            Self::DynamicLowFrameRateLimit(_) => "dynamic_low_frame_rate_limit",
            Self::ShowFrameRate(_) => "show_frame_rate",
            Self::VerticalSync(_) => "vertical_sync",
            Self::WindowAutoRotate(_) => "window_auto_rotate",
            Self::WindowSaveRect(_) => "window_save_rect",
            Self::WindowSizeFixed(_) => "window_size_fixed",
            Self::SystemDiskReadonly(_) => "system_disk_readonly",
            Self::SystemVolumeClose(_) => "system_volume_close",
            Self::AppKeptlive(_) => "app_keptlive",
            Self::RootPermission(_) => "root_permission",
            Self::MiniDisk(_) => "mini_disk",
            Self::MouseStyle(_) => "mouse_style",
            Self::JoystickAutoConnect(_) => "joystick_auto_connect",
            Self::ApkAssociation(_) => "apk_asscciation",
            Self::QuitConfirm(_) => "quit_confirm",
            Self::PhoneBrand(_) => "phone_brand",
            Self::PhoneModel(_) => "phone_model",
            Self::PhoneMiit(_) => "phone_miit",
            Self::PhoneImei(_) => "phone_imei",
            Self::PhoneNumber(_) => "phone_number",
            Self::NetBridgeOpen(_) => "net_bridge_open",
            Self::NetBridgeIpMode(_) => "net_bridge_ip_mode",
            Self::NetBridgeIpAddr(_) => "net_bridge_ip_addr",
            Self::NetBridgeGateway(_) => "net_bridge_gateway",
            Self::NetBridgeSubnetMask(_) => "net_bridge_subnet_mask",
            Self::NetBridgeDns1(_) => "net_bridge_dns1",
            Self::NetBridgeDns2(_) => "net_bridge_dns2",
            Self::NetBridgeCard(_) => "net_bridge_card",
            Self::PerformanceMode(_) => "performance_mode",
            Self::PerformanceCpuCustom(_) => "performance_cpu.custom",
            Self::PerformanceMemCustom(_) => "performance_mem.custom",
            Self::GpuMode(_) => "gpu_mode",
            Self::GpuModelCustom(_) => "gpu_model.custom",
            Self::ResolutionMode(_) => "resolution_mode",
            Self::ResolutionWidthCustom(_) => "resolution_width.custom",
            Self::ResolutionHeightCustom(_) => "resolution_height.custom",
            Self::ResolutionDpiCustom(_) => "resolution_dpi.custom",
        }
    }

    pub fn value(&self) -> String {
        match self {
            Self::PlayerName(s) => s.clone(),
            Self::RendererMode(v) => v.as_str().to_string(),
            Self::RendererStrategy(v) => v.as_str().to_string(),
            Self::ForceDiscreteGraphics(b) => bool_str(*b),
            Self::ScreenBrightness(n) => n.to_string(),
            Self::MaxFrameRate(n) => n.to_string(),
            Self::DynamicAdjustFrameRate(b) => bool_str(*b),
            Self::DynamicLowFrameRateLimit(n) => n.to_string(),
            Self::ShowFrameRate(b) => bool_str(*b),
            Self::VerticalSync(b) => bool_str(*b),
            Self::WindowAutoRotate(b) => bool_str(*b),
            Self::WindowSaveRect(b) => bool_str(*b),
            Self::WindowSizeFixed(b) => bool_str(*b),
            Self::SystemDiskReadonly(b) => bool_str(*b),
            Self::SystemVolumeClose(b) => bool_str(*b),
            Self::AppKeptlive(b) => bool_str(*b),
            Self::RootPermission(b) => bool_str(*b),
            Self::MiniDisk(b) => bool_str(*b),
            Self::MouseStyle(b) => bool_str(*b),
            Self::JoystickAutoConnect(b) => bool_str(*b),
            Self::ApkAssociation(b) => bool_str(*b),
            Self::QuitConfirm(b) => bool_str(*b),
            Self::PhoneBrand(s) => s.clone(),
            Self::PhoneModel(s) => s.clone(),
            Self::PhoneMiit(s) => s.clone(),
            Self::PhoneImei(s) => s.clone(),
            Self::PhoneNumber(s) => s.clone(),
            Self::NetBridgeOpen(b) => bool_str(*b),
            Self::NetBridgeIpMode(v) => v.as_str().to_string(),
            Self::NetBridgeIpAddr(s) => s.clone(),
            Self::NetBridgeGateway(s) => s.clone(),
            Self::NetBridgeSubnetMask(s) => s.clone(),
            Self::NetBridgeDns1(s) => s.clone(),
            Self::NetBridgeDns2(s) => s.clone(),
            Self::NetBridgeCard(s) => s.clone(),
            Self::PerformanceMode(v) => v.as_str().to_string(),
            Self::PerformanceCpuCustom(n) => n.to_string(),
            Self::PerformanceMemCustom(f) => format!("{f:.6}"),
            Self::GpuMode(v) => v.as_str().to_string(),
            Self::GpuModelCustom(s) => s.clone(),
            Self::ResolutionMode(v) => v.as_str().to_string(),
            Self::ResolutionWidthCustom(f) => format!("{f:.6}"),
            Self::ResolutionHeightCustom(f) => format!("{f:.6}"),
            Self::ResolutionDpiCustom(f) => format!("{f:.6}"),
        }
    }

    pub fn as_pair(&self) -> (&'static str, String) {
        (self.key(), self.value())
    }
}

fn bool_str(b: bool) -> String {
    if b { "true" } else { "false" }.to_string()
}
