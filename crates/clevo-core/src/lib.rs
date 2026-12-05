pub mod auto_mode;
pub mod autostart;
pub mod capabilities;
pub mod constants;
pub mod diag;
pub mod display;
pub mod hw;
pub mod models;
pub mod native;
pub mod oem_service;
pub mod rgb;
pub mod telemetry;
pub mod wmi_fallback;

pub use auto_mode::{AutoModeController, AutoModeOptions};
pub use diag::{HardwareDiagnostics, TransportKind, collect_system_board_info};
pub use display::{query_refresh_rates, set_blue_light_filter, set_refresh_rate};
pub use hw::{ClevoHwService, HwService, MockHwService, create_hw_service, create_hw_service_with_diag};
pub use models::{
    BatteryChargeLimit, FanMode, GpuMuxMode, GpuMuxState, HardwareCapabilities, HwError,
    KeyboardHwSettings, KeyboardLightingState, KeyboardZone, PowerMode, RgbColor, RgbEffectMode,
    TelemetryData,
};
pub use native::{DchuNative, DchuTransport};
pub use telemetry::{
    CpuLoadSampler, PowerStatusSnapshot, SystemMetrics, parse_package_12, query_system_metrics,
    query_system_power_state,
};
