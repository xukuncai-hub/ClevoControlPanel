use crate::state::AppState;
use rune::{AppHandle, Key, KeyEvent};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

/// Legacy hardware virtual-key codes from older config files that don't work via RegisterHotKey.
const LEGACY_VK_LAUNCH_APP1: u32 = 0xB6;
const LEGACY_VK_LAUNCH_APP2: u32 = 0xB7;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeyBinding {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// Windows Virtual-Key code (e.g. 0x51 = 'Q', 0x43 = 'C', 0x7B = F12).
    pub vk: u32,
}

impl Default for HotkeyBinding {
    fn default() -> Self {
        Self::ctrl_q()
    }
}

impl HotkeyBinding {
    pub const fn ctrl_q() -> Self {
        Self {
            ctrl: true,
            alt: false,
            shift: false,
            win: false,
            vk: 0x51, // 'Q'
        }
    }

    pub const fn ctrl_alt_c() -> Self {
        Self {
            ctrl: true,
            alt: true,
            shift: false,
            win: false,
            vk: 0x43, // 'C'
        }
    }

    pub const fn f12() -> Self {
        Self {
            ctrl: false,
            alt: false,
            shift: false,
            win: false,
            vk: 0x7B, // F12
        }
    }

    pub fn display_label(&self) -> String {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        if self.win {
            parts.push("Win".to_string());
        }
        parts.push(vk_name(self.vk));
        parts.join(" + ")
    }

    pub fn is_valid(&self) -> bool {
        self.vk != 0 && !matches!(self.vk, LEGACY_VK_LAUNCH_APP1 | LEGACY_VK_LAUNCH_APP2)
    }
}

const fn default_glass_transparency() -> f32 {
    0.70
}

const fn default_fan_animation() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub hotkey: HotkeyBinding,
    pub dark: bool,
    pub accent_idx: usize,
    pub minimize_to_tray: bool,
    #[serde(default = "default_glass_transparency")]
    pub glass_transparency: f32,
    #[serde(default = "default_fan_animation")]
    pub fan_animation: bool,
    #[serde(default)]
    pub custom_fan_curve: Option<[(u8, u8); 6]>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            hotkey: HotkeyBinding::default(),
            dark: false,
            accent_idx: 4, // 森绿
            minimize_to_tray: true,
            glass_transparency: default_glass_transparency(),
            fan_animation: default_fan_animation(),
            custom_fan_curve: None,
        }
    }
}

fn config_path() -> Option<PathBuf> {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return Some(
            PathBuf::from(appdata)
                .join("ClevoControlPanel")
                .join("config.json"),
        );
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("config.json")))
}

pub fn load_config() -> AppConfig {
    let Some(path) = config_path() else {
        return AppConfig::default();
    };
    let mut cfg: AppConfig = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if !cfg.hotkey.is_valid() {
        cfg.hotkey = HotkeyBinding::default();
    }
    cfg.glass_transparency = cfg.glass_transparency.clamp(0.0, 0.90);
    if let Some(ref mut curve) = cfg.custom_fan_curve {
        let mut min_t = 30u8;
        let mut min_d = 10u8;
        for (i, (temp, duty)) in curve.iter_mut().enumerate() {
            let max_t = 95u8.saturating_sub(((5 - i) as u8) * 3);
            *temp = (*temp).clamp(min_t, max_t);
            min_t = (*temp).saturating_add(3);
            *duty = (*duty).clamp(min_d, 100);
            min_d = *duty;
        }
    }
    cfg
}

pub fn save_config(cfg: &AppConfig) {
    let Some(path) = config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(path, json);
    }
}

pub fn vk_name(vk: u32) -> String {
    match vk {
        0x08 => "Backspace".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x13 => "Pause".into(),
        0x1B => "Esc".into(),
        0x20 => "Space".into(),
        0x21 => "PageUp".into(),
        0x22 => "PageDown".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x2C => "PrtSc".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x91 => "ScrollLock".into(),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        _ => format!("Key(0x{vk:02X})"),
    }
}

fn char_to_vk(ch: char) -> Option<u32> {
    let upper = ch.to_ascii_uppercase();
    match upper {
        'A'..='Z' | '0'..='9' => Some(upper as u32),
        ' ' => Some(0x20),
        ';' | ':' => Some(0xBA),
        '=' | '+' => Some(0xBB),
        ',' | '<' => Some(0xBC),
        '-' | '_' => Some(0xBD),
        '.' | '>' => Some(0xBE),
        '/' | '?' => Some(0xBF),
        '`' | '~' => Some(0xC0),
        '[' | '{' => Some(0xDB),
        '\\' | '|' => Some(0xDC),
        ']' | '}' => Some(0xDD),
        '\'' | '"' => Some(0xDE),
        _ => None,
    }
}

/// Convert a Rune `KeyEvent` captured during recording into a `HotkeyBinding`.
pub fn hotkey_from_key_event(ev: &KeyEvent) -> Result<Option<HotkeyBinding>, &'static str> {
    let ctrl = ev.mods.ctrl || ev.mods.cmd;
    let alt = ev.mods.alt;
    let shift = ev.mods.shift;
    let win = ev.mods.logo;

    let vk = match &ev.key {
        Key::Modifier { .. } => return Ok(None),
        Key::Function(n) if (1..=24).contains(n) => 0x6F + u32::from(*n),
        Key::Command(c) => match char_to_vk(*c) {
            Some(v) => v,
            None => return Ok(None),
        },
        Key::Text(s) => {
            let mut chars = s.chars();
            let Some(c) = chars.next() else {
                return Ok(None);
            };
            if chars.next().is_some() {
                return Ok(None);
            }
            match char_to_vk(c) {
                Some(v) => v,
                None => return Ok(None),
            }
        }
        Key::Backspace => 0x08,
        Key::Tab => 0x09,
        Key::Enter => 0x0D,
        Key::Pause => 0x13,
        Key::Escape => 0x1B,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::End => 0x23,
        Key::Home => 0x24,
        Key::Left => 0x25,
        Key::Up => 0x26,
        Key::Right => 0x27,
        Key::Down => 0x28,
        Key::PrintScreen => 0x2C,
        Key::Insert => 0x2D,
        Key::Delete => 0x2E,
        Key::ScrollLock => 0x91,
        _ => return Ok(None),
    };

    let binding = HotkeyBinding {
        ctrl,
        alt,
        shift,
        win,
        vk,
    };

    if !binding.is_valid() {
        return Err("不支持的按键，请换一个按键");
    }

    Ok(Some(binding))
}

#[derive(Default)]
pub struct HotkeyController;

impl HotkeyController {
    pub fn new(_initial: HotkeyBinding) -> Self {
        Self
    }

    pub fn update_binding(&self, _next: HotkeyBinding) {
        #[cfg(windows)]
        win_ipc::signal_event(win_ipc::REBIND_EVENT);
    }

    pub fn pause(&self) {
        #[cfg(windows)]
        win_ipc::signal_event(win_ipc::PAUSE_EVENT);
    }

    pub fn resume(&self) {
        #[cfg(windows)]
        win_ipc::signal_event(win_ipc::RESUME_EVENT);
    }
}

/// If another main GUI instance is already running, signal it to wake up and return `true`.
/// Otherwise hold the single-instance mutex for the lifetime of the process.
pub fn acquire_main_instance_or_wake() -> bool {
    #[cfg(windows)]
    {
        win_ipc::acquire_main_instance_or_wake()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Run the ultra-lightweight resident hotkey daemon (`--hotkey-daemon`).
/// Holds `RegisterHotKey` even when the main GUI app has exited:
/// - If main app is running -> toggles show/close.
/// - If main app has exited -> launches `clevo-app.exe`.
pub fn trim_working_set() {
    #[cfg(windows)]
    win_ipc::trim_working_set();
}

pub fn stop_hotkey_daemon() {
    #[cfg(windows)]
    win_ipc::stop_daemon();
}

pub fn run_hotkey_daemon() {
    #[cfg(windows)]
    win_ipc::run_daemon();
}

/// Listen for wake-up / toggle and hotkey-registration status events from the daemon.
pub fn spawn_global_hotkey_listener(_ctrl: Arc<HotkeyController>, handle: AppHandle<AppState>) {
    #[cfg(windows)]
    win_ipc::spawn_main_listener(handle);
    #[cfg(not(windows))]
    let _ = handle;
}

#[cfg(windows)]
mod win_ipc {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE,
        INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_NONE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Threading::{
        CREATE_NO_WINDOW, CreateEventW, CreateMutexW, DETACHED_PROCESS, EVENT_MODIFY_STATE,
        INFINITE, OpenEventW, OpenMutexW, ResetEvent, SetEvent, WaitForMultipleObjects,
        WaitForSingleObject,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey, UnregisterHotKey,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
        TranslateMessage, WM_HOTKEY,
    };

    const MAIN_MUTEX: &str = "Local\\ClevoControlPanelMainMutex";
    const DAEMON_MUTEX: &str = "Local\\ClevoControlPanelDaemonMutex_v3";
    const WAKE_EVENT: &str = "Local\\ClevoControlPanelWakeEvent";
    pub const REBIND_EVENT: &str = "Local\\ClevoControlPanelRebindEvent";
    pub const PAUSE_EVENT: &str = "Local\\ClevoControlPanelPauseEvent";
    pub const RESUME_EVENT: &str = "Local\\ClevoControlPanelResumeEvent";
    const REG_OK_EVENT: &str = "Local\\ClevoControlPanelRegOkEvent";
    const REG_FAIL_EVENT: &str = "Local\\ClevoControlPanelRegFailEvent";
    const QUIT_EVENT: &str = "Local\\ClevoControlPanelQuitEvent";

    const SYNCHRONIZE_ACCESS: u32 = 0x0010_0000;
    const HOTKEY_ID: i32 = 1;

    struct SendHandle(#[allow(dead_code)] HANDLE);
    unsafe impl Send for SendHandle {}
    unsafe impl Sync for SendHandle {}

    static MAIN_MUTEX_GUARD: OnceLock<SendHandle> = OnceLock::new();

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn create_auto_event(name: &str) -> HANDLE {
        let w = to_wide(name);
        unsafe { CreateEventW(std::ptr::null(), 0, 0, w.as_ptr()) }
    }

    pub fn trim_working_set() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> HANDLE;
            fn SetProcessWorkingSetSize(
                h_process: HANDLE,
                dw_minimum_working_set_size: usize,
                dw_maximum_working_set_size: usize,
            ) -> i32;
        }
        unsafe {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    pub fn signal_event(name: &str) {
        let w = to_wide(name);
        unsafe {
            let h = OpenEventW(EVENT_MODIFY_STATE, 0, w.as_ptr());
            if !h.is_null() {
                let _ = SetEvent(h);
                let _ = CloseHandle(h);
            }
        }
    }

    pub fn acquire_main_instance_or_wake() -> bool {
        let w = to_wide(MAIN_MUTEX);
        let h = unsafe { CreateMutexW(std::ptr::null(), 0, w.as_ptr()) };
        if h.is_null() {
            return false;
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = CloseHandle(h);
            }
            signal_event(WAKE_EVENT);
            return true;
        }
        let _ = MAIN_MUTEX_GUARD.set(SendHandle(h));
        false
    }

    pub fn ensure_daemon_running() {
        let w = to_wide(DAEMON_MUTEX);
        let existing = unsafe { OpenMutexW(SYNCHRONIZE_ACCESS, 0, w.as_ptr()) };
        if !existing.is_null() {
            unsafe {
                let _ = CloseHandle(existing);
            }
            return;
        }
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe)
                .arg("--hotkey-daemon")
                .creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
                .spawn();
        }
    }

    fn register_binding(b: &HotkeyBinding) -> bool {
        let mut mods = MOD_NOREPEAT;
        if b.ctrl {
            mods |= MOD_CONTROL;
        }
        if b.alt {
            mods |= MOD_ALT;
        }
        if b.shift {
            mods |= MOD_SHIFT;
        }
        if b.win {
            mods |= MOD_WIN;
        }
        unsafe { RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID, mods, b.vk) != 0 }
    }

    fn apply_daemon_register(reg_ok_ev: HANDLE, reg_fail_ev: HANDLE) {
        let cfg = load_config();
        unsafe {
            let _ = UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID);
        }
        if register_binding(&cfg.hotkey) {
            unsafe {
                let _ = SetEvent(reg_ok_ev);
            }
        } else {
            unsafe {
                let _ = SetEvent(reg_fail_ev);
            }
        }
    }

    fn toggle_or_launch_main(wake_ev: HANDLE) {
        let w = to_wide(MAIN_MUTEX);
        let h = unsafe { OpenMutexW(SYNCHRONIZE_ACCESS, 0, w.as_ptr()) };
        if !h.is_null() {
            unsafe {
                let _ = CloseHandle(h);
                let _ = SetEvent(wake_ev);
            }
        } else if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe)
                .creation_flags(DETACHED_PROCESS)
                .spawn();
        }
    }

    fn spawn_acpi_bridge_fn_listener(wake_ev: HANDLE) {
        let wake_raw = wake_ev as usize;
        std::thread::spawn(move || {
            let wake_ev = wake_raw as HANDLE;
            let dev_path =
                to_wide(r"\\?\ACPI#CLV0001#1#{86994c74-ad43-4812-b7e7-0c420b5c5fd7}");
            let dev = unsafe {
                CreateFileW(
                    dev_path.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    FILE_SHARE_NONE,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    0,
                    std::ptr::null_mut(),
                )
            };
            if dev == INVALID_HANDLE_VALUE || dev.is_null() {
                return;
            }

            use clevo_core::DchuTransport;
            let _ = clevo_core::DchuNative::global().try_write_settings(256 + 12, &[1]);

            let hsa_event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
            if hsa_event.is_null() {
                unsafe {
                    let _ = CloseHandle(dev);
                }
                return;
            }

            const IOCTL_ACPIBIOS_WAIT_EVENT: u32 = 3_286_020;
            const IOCTL_ACPIBIOS_GET_NOTIFY_VALUE: u32 = 3_286_024;
            const NOTIFY_FN_ESC: i64 = 149;

            #[repr(C)]
            struct AcpiWaitEvent {
                hsa_event: HANDLE,
            }

            let wait_in = AcpiWaitEvent { hsa_event };
            let mut out_buf = [0u8; 256];
            let mut returned: u32 = 0;
            let ok = unsafe {
                DeviceIoControl(
                    dev,
                    IOCTL_ACPIBIOS_WAIT_EVENT,
                    (&raw const wait_in).cast(),
                    std::mem::size_of::<AcpiWaitEvent>() as u32,
                    out_buf.as_mut_ptr().cast(),
                    out_buf.len() as u32,
                    &raw mut returned,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                unsafe {
                    let _ = CloseHandle(hsa_event);
                    let _ = CloseHandle(dev);
                }
                return;
            }

            loop {
                unsafe {
                    WaitForSingleObject(hsa_event, INFINITE);
                    let _ = ResetEvent(hsa_event);
                }
                let mut notify_val: i64 = 0;
                let mut ret2: u32 = 0;
                let got = unsafe {
                    DeviceIoControl(
                        dev,
                        IOCTL_ACPIBIOS_GET_NOTIFY_VALUE,
                        std::ptr::null(),
                        0,
                        (&raw mut notify_val).cast(),
                        std::mem::size_of::<i64>() as u32,
                        &raw mut ret2,
                        std::ptr::null_mut(),
                    )
                };
                if got != 0 && (notify_val & 0xFF) == NOTIFY_FN_ESC {
                    toggle_or_launch_main(wake_ev);
                }
            }
        });
    }

    pub fn stop_daemon() {
        signal_event(QUIT_EVENT);
    }

    pub fn run_daemon() {
        trim_working_set();
        let dm = to_wide(DAEMON_MUTEX);
        let daemon_mutex = unsafe { CreateMutexW(std::ptr::null(), 0, dm.as_ptr()) };
        if daemon_mutex.is_null() {
            return;
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = CloseHandle(daemon_mutex);
            }
            return;
        }

        let wake_ev = create_auto_event(WAKE_EVENT);
        let rebind_ev = create_auto_event(REBIND_EVENT);
        let pause_ev = create_auto_event(PAUSE_EVENT);
        let resume_ev = create_auto_event(RESUME_EVENT);
        let reg_ok_ev = create_auto_event(REG_OK_EVENT);
        let reg_fail_ev = create_auto_event(REG_FAIL_EVENT);
        let quit_ev = create_auto_event(QUIT_EVENT);

        apply_daemon_register(reg_ok_ev, reg_fail_ev);
        spawn_acpi_bridge_fn_listener(wake_ev);

        let handles = [rebind_ev, pause_ev, resume_ev, quit_ev];
        let mut msg: MSG = unsafe { std::mem::zeroed() };

        loop {
            while unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
                if msg.message == WM_HOTKEY && msg.wParam == HOTKEY_ID as usize {
                    toggle_or_launch_main(wake_ev);
                }
                unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            let wait = unsafe {
                MsgWaitForMultipleObjects(
                    handles.len() as u32,
                    handles.as_ptr(),
                    0,
                    INFINITE,
                    QS_ALLINPUT,
                )
            };

            if wait == WAIT_OBJECT_0 {
                apply_daemon_register(reg_ok_ev, reg_fail_ev);
        spawn_acpi_bridge_fn_listener(wake_ev);
            } else if wait == WAIT_OBJECT_0 + 1 {
                unsafe {
                    let _ = UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID);
                }
            } else if wait == WAIT_OBJECT_0 + 2 {
                apply_daemon_register(reg_ok_ev, reg_fail_ev);
        spawn_acpi_bridge_fn_listener(wake_ev);
            } else if wait == WAIT_OBJECT_0 + 3 {
                unsafe {
                    let _ = UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID);
                }
                break;
            }
        }
    }

    pub fn spawn_main_listener(handle: AppHandle<AppState>) {
        ensure_daemon_running();

        std::thread::spawn(move || {
            let wake_ev = create_auto_event(WAKE_EVENT);
            let reg_ok_ev = create_auto_event(REG_OK_EVENT);
            let reg_fail_ev = create_auto_event(REG_FAIL_EVENT);
            let handles = [wake_ev, reg_ok_ev, reg_fail_ev];

            let mut first_ok = true;
            loop {
                let wait = unsafe {
                    WaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), 0, INFINITE)
                };
                if wait == WAIT_OBJECT_0 {
                    if handle.is_visible() {
                        handle.close();
                    } else {
                        handle.open();
                    }
                } else if wait == WAIT_OBJECT_0 + 1 {
                    let show_msg = !first_ok;
                    first_ok = false;
                    handle.update(move |s, _| {
                        s.hotkey_registered = true;
                        if show_msg {
                            s.set_status_toast(format!(
                                "全局唤起快捷键已生效：{}",
                                s.hotkey.display_label()
                            ));
                        }
                    });
                } else if wait == WAIT_OBJECT_0 + 2 {
                    first_ok = false;
                    handle.update(|s, _| {
                        s.hotkey_registered = false;
                        s.set_status_toast(format!(
                            "快捷键 {} 已被其他程序占用，请更换",
                            s.hotkey.display_label()
                        ));
                    });
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Mods;

    #[test]
    fn default_binding_is_ctrl_q() {
        let b = HotkeyBinding::default();
        assert_eq!(b.display_label(), "Ctrl + Q");
        assert!(b.is_valid());
    }

    #[test]
    fn converts_rune_key_events_to_bindings() {
        let ev = KeyEvent {
            key: Key::Command('q'),
            mods: Mods {
                ctrl: true,
                cmd: true,
                alt: false,
                shift: false,
                logo: false,
            },
        };
        let b = hotkey_from_key_event(&ev).unwrap().unwrap();
        assert_eq!(b, HotkeyBinding::ctrl_q());

        let f12 = KeyEvent {
            key: Key::Function(12),
            mods: Mods::default(),
        };
        let b_f12 = hotkey_from_key_event(&f12).unwrap().unwrap();
        assert_eq!(b_f12, HotkeyBinding::f12());

        let bare_a = KeyEvent {
            key: Key::Text("a".into()),
            mods: Mods::default(),
        };
        let b_a = hotkey_from_key_event(&bare_a).unwrap().unwrap();
        assert_eq!(b_a.vk, b'A' as u32);
    }
}
