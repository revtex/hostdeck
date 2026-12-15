//! The settings the RDP connector sends: the login, the desktop size, the keyboard, and what
//! Hostdeck handles itself (the pointer's picture, no audio).

use hostdeck_core::naming;
use hostdeck_core::rdp_plan::RdpPlan;
use ironrdp::connector::{Config, Credentials, DesktopSize};
use ironrdp::pdu::gcc::{ConnectionType, KeyboardType, RdpVersion};
use ironrdp::pdu::rdp::capability_sets::{MajorPlatformType, RailSupportLevel};
use ironrdp::pdu::rdp::client_info::{OptionalSystemTime, PerformanceFlags, TimezoneInfo};

/// A login.
pub struct Login {
    pub domain: Option<String>,
    pub user: String,
    pub password: String,
}

/// The connector's settings for `plan`, with the user it has (if any) and no password yet:
/// the login is added after the certificate check, with `sign_in`.
pub fn config(plan: &RdpPlan) -> Config {
    let (width, height) = plan.size;
    let username = plan.user.clone().unwrap_or_default();
    Config {
        credentials: Credentials::UsernamePassword { username, password: String::new() },
        domain: plan.domain.clone(),
        desktop_size: DesktopSize { width, height },
        client_name: naming::DISPLAY_NAME.to_owned(),
        ..BASE
    }
}

/// Puts `login` into the settings.
pub fn sign_in(config: &mut Config, login: Login) {
    config.credentials = Credentials::UsernamePassword { username: login.user, password: login.password };
    config.domain = login.domain;
}

/// What every session asks for. `enable_audio_playback` is deprecated in favour of
/// `audio_playback_mode`, but `Config` has no constructor, so the literal has to name it.
#[expect(deprecated, reason = "Config has no constructor, and a literal must name every field")]
const BASE: Config = Config {
    credentials: Credentials::UsernamePassword { username: String::new(), password: String::new() },
    domain: None,
    enable_tls: true,
    enable_credssp: true,
    enable_standard_rdp_security: false,
    keyboard_type: KeyboardType::IBM_ENHANCED,
    keyboard_subtype: 0,
    keyboard_layout: 0,
    keyboard_functional_keys_count: 12,
    connection_type: ConnectionType::Lan,
    ime_file_name: String::new(),
    dig_product_id: String::new(),
    desktop_size: DesktopSize { width: 1280, height: 800 },
    monitor_layout: None,
    bitmap: None,
    client_build: 0,
    client_name: String::new(),
    client_dir: String::new(),
    platform: MajorPlatformType::UNIX,
    enable_server_pointer: true,
    request_data: None,
    autologon: true,
    enable_audio_playback: false,
    enable_audio_capture: false,
    audio_playback_mode: None,
    compression_type: None,
    pointer_software_rendering: false,
    multitransport_flags: None,
    support_dyn_vc_gfx_protocol: false,
    rdp_version: RdpVersion::V5_PLUS,
    performance_flags: PerformanceFlags::DISABLE_FULLWINDOWDRAG
        .union(PerformanceFlags::DISABLE_MENUANIMATIONS)
        .union(PerformanceFlags::ENABLE_FONT_SMOOTHING),
    desktop_scale_factor: 0,
    desktop_physical_size: None,
    desktop_orientation: None,
    device_scale_factor: None,
    monitor_extended_layout: None,
    relative_mouse_input: false,
    hardware_id: None,
    license_cache: None,
    timezone_info: TimezoneInfo {
        bias: 0,
        standard_name: String::new(),
        standard_date: OptionalSystemTime(None),
        standard_bias: 0,
        daylight_name: String::new(),
        daylight_date: OptionalSystemTime(None),
        daylight_bias: 0,
    },
    alternate_shell: String::new(),
    work_dir: String::new(),
    remote_application_mode: false,
    rail_support_level: RailSupportLevel::empty(),
};
