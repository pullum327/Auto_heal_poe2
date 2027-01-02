//! 手把讀取、自訂喝水鍵，以及 ViGEm 虛擬 Xbox 手把輸出。
//!
//! POE2 手把模式通常只吃目前選定的那支控制器。綁定手把鍵時，本模組會建立虛擬
//! Xbox 手把，把實體手把狀態轉送過去，再把喝水鍵疊加在同一支虛擬手把上。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::core::keyboard_sender::press_key;

const PAD_PREFIX: &str = "pad:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadFamily {
    Auto,
    DualShock4,
    DualSense,
    Steam,
    Xbox,
    Switch,
}

impl PadFamily {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "xbox" => PadFamily::Xbox,
            "dualshock4" | "ds4" | "ps4" => PadFamily::DualShock4,
            "dualsense" | "ps5" | "playstation" | "ps" => PadFamily::DualSense,
            "steam" | "steamcontroller" => PadFamily::Steam,
            "switch" | "nintendo" => PadFamily::Switch,
            _ => PadFamily::Auto,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            PadFamily::Auto => "auto",
            PadFamily::DualShock4 => "dualshock4",
            PadFamily::DualSense => "dualsense",
            PadFamily::Steam => "steam",
            PadFamily::Xbox => "xbox",
            PadFamily::Switch => "switch",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            PadFamily::Auto => "自動",
            PadFamily::DualShock4 => "DS4",
            PadFamily::DualSense => "DualSense",
            PadFamily::Steam => "Steam",
            PadFamily::Xbox => "Xbox",
            PadFamily::Switch => "Switch",
        }
    }
}

pub fn sanitize_pad_layout(raw: &str) -> String {
    PadFamily::parse(raw).id().to_string()
}

pub fn resolve_pad_family(layout: &str) -> PadFamily {
    match PadFamily::parse(layout) {
        PadFamily::Auto => detect_pad_family().unwrap_or(PadFamily::Xbox),
        other => other,
    }
}

const TRIGGER_PRESS: u8 = 30;
const FLASK_HOLD: Duration = Duration::from_millis(18);
const BRIDGE_TICK: Duration = Duration::from_millis(8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadButton {
    A,
    B,
    X,
    Y,
    Lb,
    Rb,
    Lt,
    Rt,
    Back,
    Start,
    Ls,
    Rs,
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
}

impl PadButton {
    pub const ALL: [PadButton; 16] = [
        PadButton::A,
        PadButton::B,
        PadButton::X,
        PadButton::Y,
        PadButton::Lb,
        PadButton::Rb,
        PadButton::Lt,
        PadButton::Rt,
        PadButton::Back,
        PadButton::Start,
        PadButton::Ls,
        PadButton::Rs,
        PadButton::DpadUp,
        PadButton::DpadDown,
        PadButton::DpadLeft,
        PadButton::DpadRight,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            PadButton::A => "pad:a",
            PadButton::B => "pad:b",
            PadButton::X => "pad:x",
            PadButton::Y => "pad:y",
            PadButton::Lb => "pad:lb",
            PadButton::Rb => "pad:rb",
            PadButton::Lt => "pad:lt",
            PadButton::Rt => "pad:rt",
            PadButton::Back => "pad:back",
            PadButton::Start => "pad:start",
            PadButton::Ls => "pad:ls",
            PadButton::Rs => "pad:rs",
            PadButton::DpadUp => "pad:up",
            PadButton::DpadDown => "pad:down",
            PadButton::DpadLeft => "pad:left",
            PadButton::DpadRight => "pad:right",
        }
    }

    pub const fn label_for(self, family: PadFamily) -> &'static str {
        match family {
            PadFamily::DualShock4 | PadFamily::DualSense => match self {
                PadButton::A => "×",
                PadButton::B => "○",
                PadButton::X => "□",
                PadButton::Y => "△",
                PadButton::Lb => "L1",
                PadButton::Rb => "R1",
                PadButton::Lt => "L2",
                PadButton::Rt => "R2",
                PadButton::Back if matches!(family, PadFamily::DualSense) => "CREATE",
                PadButton::Back => "SHARE",
                PadButton::Start => "OPT",
                PadButton::Ls => "L3",
                PadButton::Rs => "R3",
                PadButton::DpadUp => "↑",
                PadButton::DpadDown => "↓",
                PadButton::DpadLeft => "←",
                PadButton::DpadRight => "→",
            },
            PadFamily::Switch => match self {
                PadButton::A => "B",
                PadButton::B => "A",
                PadButton::X => "Y",
                PadButton::Y => "X",
                PadButton::Lb => "L",
                PadButton::Rb => "R",
                PadButton::Lt => "ZL",
                PadButton::Rt => "ZR",
                PadButton::Back => "−",
                PadButton::Start => "+",
                PadButton::Ls => "LS",
                PadButton::Rs => "RS",
                PadButton::DpadUp => "↑",
                PadButton::DpadDown => "↓",
                PadButton::DpadLeft => "←",
                PadButton::DpadRight => "→",
            },
            PadFamily::Auto | PadFamily::Xbox | PadFamily::Steam => match self {
                PadButton::A => "A",
                PadButton::B => "B",
                PadButton::X => "X",
                PadButton::Y => "Y",
                PadButton::Lb => "LB",
                PadButton::Rb => "RB",
                PadButton::Lt => "LT",
                PadButton::Rt => "RT",
                PadButton::Back => "BACK",
                PadButton::Start => "START",
                PadButton::Ls => "LS",
                PadButton::Rs => "RS",
                PadButton::DpadUp => "↑",
                PadButton::DpadDown => "↓",
                PadButton::DpadLeft => "←",
                PadButton::DpadRight => "→",
            },
        }
    }

    const fn bit(self) -> u32 {
        1 << (self as u32)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct PadState {
    buttons: u32,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

impl PadState {
    fn merge(&mut self, other: PadState) {
        self.buttons |= other.buttons;
        self.left_trigger = self.left_trigger.max(other.left_trigger);
        self.right_trigger = self.right_trigger.max(other.right_trigger);
        if other.thumb_lx != 0 || other.thumb_ly != 0 {
            self.thumb_lx = other.thumb_lx;
            self.thumb_ly = other.thumb_ly;
        }
        if other.thumb_rx != 0 || other.thumb_ry != 0 {
            self.thumb_rx = other.thumb_rx;
            self.thumb_ry = other.thumb_ry;
        }
    }

    fn press(&mut self, button: PadButton) {
        self.buttons |= button.bit();
        match button {
            PadButton::Lt => self.left_trigger = 255,
            PadButton::Rt => self.right_trigger = 255,
            _ => {}
        }
    }

    pub(crate) fn held_mask(self) -> u32 {
        let mut mask = self.buttons;
        if self.left_trigger >= TRIGGER_PRESS {
            mask |= PadButton::Lt.bit();
        }
        if self.right_trigger >= TRIGGER_PRESS {
            mask |= PadButton::Rt.bit();
        }
        mask
    }
}

pub fn parse_pad_button(raw: &str) -> Option<PadButton> {
    let key = raw.trim().to_ascii_lowercase();
    let name = key.strip_prefix(PAD_PREFIX).unwrap_or(key.as_str());
    Some(match name {
        "a" | "cross" => PadButton::A,
        "b" | "circle" => PadButton::B,
        "x" | "square" => PadButton::X,
        "y" | "triangle" => PadButton::Y,
        "lb" | "l1" | "leftshoulder" => PadButton::Lb,
        "rb" | "r1" | "rightshoulder" => PadButton::Rb,
        "lt" | "l2" | "lefttrigger" => PadButton::Lt,
        "rt" | "r2" | "righttrigger" => PadButton::Rt,
        "back" | "select" | "share" | "view" => PadButton::Back,
        "start" | "options" | "menu" => PadButton::Start,
        "ls" | "l3" | "leftthumb" => PadButton::Ls,
        "rs" | "r3" | "rightthumb" => PadButton::Rs,
        "up" | "dpadup" | "dpad_up" => PadButton::DpadUp,
        "down" | "dpaddown" | "dpad_down" => PadButton::DpadDown,
        "left" | "dpadleft" | "dpad_left" => PadButton::DpadLeft,
        "right" | "dpadright" | "dpad_right" => PadButton::DpadRight,
        _ => return None,
    })
}

pub fn is_pad_binding(raw: &str) -> bool {
    raw.trim().to_ascii_lowercase().starts_with(PAD_PREFIX) && parse_pad_button(raw).is_some()
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn display_binding_label(raw: &str) -> String {
    display_binding_label_for(raw, PadFamily::Xbox)
}

pub fn display_binding_label_for(raw: &str, family: PadFamily) -> String {
    if let Some(btn) = parse_pad_button(raw).filter(|_| is_pad_binding(raw)) {
        btn.label_for(family).to_string()
    } else {
        raw.to_ascii_uppercase()
    }
}

pub fn button_held(mask: u32, button: PadButton) -> bool {
    mask & button.bit() != 0
}

pub fn binding_unit(raw: &str) -> &'static str {
    if is_pad_binding(raw) {
        "PAD"
    } else {
        "KEY"
    }
}

/// 鍵盤鍵或手把鍵都可觸發喝水。
pub fn press_flask_binding(binding: &str) -> bool {
    if is_pad_binding(binding) {
        parse_pad_button(binding).is_some_and(press_pad_button)
    } else {
        press_key(binding)
    }
}

pub fn bindings_need_bridge(heal_key: &str, mana_key: &str) -> bool {
    is_pad_binding(heal_key) || is_pad_binding(mana_key)
}

struct BridgeHandle {
    stop: std::sync::Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

struct Runtime {
    bridge: Option<BridgeHandle>,
    pending: Option<(PadButton, Instant)>,
    capture_baseline: Option<u32>,
    last_error: String,
}

fn runtime() -> &'static Mutex<Runtime> {
    static RUNTIME: OnceLock<Mutex<Runtime>> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        Mutex::new(Runtime {
            bridge: None,
            pending: None,
            capture_baseline: None,
            last_error: String::new(),
        })
    })
}

pub fn sync_bridge(heal_key: &str, mana_key: &str) {
    if bindings_need_bridge(heal_key, mana_key) {
        start_bridge();
    } else {
        stop_bridge();
    }
}

pub fn start_bridge() {
    let Ok(mut rt) = runtime().lock() else {
        return;
    };
    if rt.bridge.is_some() {
        return;
    }
    match spawn_bridge() {
        Ok(handle) => {
            rt.last_error.clear();
            rt.bridge = Some(handle);
        }
        Err(err) => {
            rt.last_error = err;
        }
    }
}

pub fn stop_bridge() {
    let handle = {
        let Ok(mut rt) = runtime().lock() else {
            return;
        };
        rt.pending = None;
        rt.bridge.take()
    };
    if let Some(mut handle) = handle {
        handle.stop.store(true, Ordering::Relaxed);
        if let Some(join) = handle.join.take() {
            let _ = join.join();
        }
    }
}

pub fn begin_capture() {
    if let Ok(mut rt) = runtime().lock() {
        rt.capture_baseline = Some(poll_physical(None).held_mask());
    }
}

pub fn poll_captured_button() -> Option<PadButton> {
    let held = poll_physical(None).held_mask();
    let Ok(mut rt) = runtime().lock() else {
        return None;
    };
    let baseline = rt.capture_baseline.unwrap_or(0);
    let newly = held & !baseline;
    if newly == 0 {
        rt.capture_baseline = Some(held);
        return None;
    }
    PadButton::ALL.into_iter().find(|btn| newly & btn.bit() != 0)
}

pub fn status_text(heal_key: &str, mana_key: &str) -> String {
    let pads = connected_pad_names();
    let pad_txt = if pads.is_empty() {
        "未偵測到手把".to_string()
    } else {
        format!("已連接 {}", pads.join("、"))
    };
    if !bindings_need_bridge(heal_key, mana_key) {
        return format!("{pad_txt}。補血／補魔可改綁手把鍵。");
    }
    let err = runtime()
        .lock()
        .ok()
        .map(|rt| rt.last_error.clone())
        .unwrap_or_default();
    if !err.is_empty() {
        return format!("{pad_txt}。{err}");
    }
    format!("{pad_txt}。手把喝水已啟用，遊戲內請選虛擬 Xbox 手把。")
}

fn press_pad_button(button: PadButton) -> bool {
    start_bridge();
    {
        let Ok(mut rt) = runtime().lock() else {
            return false;
        };
        if rt.bridge.is_none() {
            return false;
        }
        rt.pending = Some((button, Instant::now() + FLASK_HOLD));
    }
    thread::sleep(FLASK_HOLD);
    true
}

pub fn detect_pad_family() -> Option<PadFamily> {
    #[cfg(windows)]
    {
        win_impl::detect_pad_family()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn held_pad_mask() -> u32 {
    poll_physical(None).held_mask()
}

fn connected_pad_names() -> Vec<String> {
    let mut names = Vec::new();
    #[cfg(windows)]
    {
        names.extend(win_impl::connected_pad_names());
    }
    names
}

fn apply_hat(state: &mut PadState, hat: u8) {
    match hat & 0x0F {
        0 => state.buttons |= PadButton::DpadUp.bit(),
        1 => {
            state.buttons |= PadButton::DpadUp.bit();
            state.buttons |= PadButton::DpadRight.bit();
        }
        2 => state.buttons |= PadButton::DpadRight.bit(),
        3 => {
            state.buttons |= PadButton::DpadDown.bit();
            state.buttons |= PadButton::DpadRight.bit();
        }
        4 => state.buttons |= PadButton::DpadDown.bit(),
        5 => {
            state.buttons |= PadButton::DpadDown.bit();
            state.buttons |= PadButton::DpadLeft.bit();
        }
        6 => state.buttons |= PadButton::DpadLeft.bit(),
        7 => {
            state.buttons |= PadButton::DpadUp.bit();
            state.buttons |= PadButton::DpadLeft.bit();
        }
        _ => {}
    }
}

fn apply_sony_face(state: &mut PadState, face: u8, shoulders: u8) {
    apply_hat(state, face);
    if face & 0x10 != 0 {
        state.buttons |= PadButton::X.bit();
    }
    if face & 0x20 != 0 {
        state.buttons |= PadButton::A.bit();
    }
    if face & 0x40 != 0 {
        state.buttons |= PadButton::B.bit();
    }
    if face & 0x80 != 0 {
        state.buttons |= PadButton::Y.bit();
    }
    if shoulders & 0x01 != 0 {
        state.buttons |= PadButton::Lb.bit();
    }
    if shoulders & 0x02 != 0 {
        state.buttons |= PadButton::Rb.bit();
    }
    if shoulders & 0x10 != 0 {
        state.buttons |= PadButton::Back.bit();
    }
    if shoulders & 0x20 != 0 {
        state.buttons |= PadButton::Start.bit();
    }
    if shoulders & 0x40 != 0 {
        state.buttons |= PadButton::Ls.bit();
    }
    if shoulders & 0x80 != 0 {
        state.buttons |= PadButton::Rs.bit();
    }
}

fn stick_i16(raw: u8) -> i16 {
    ((raw as i16) - 128) * 256
}

fn parse_ds4_hid(buf: &[u8]) -> Option<PadState> {
    let (lx, ly, rx, ry, face, shoulders, lt, rt) = match buf.first().copied()? {
        0x01 if buf.len() >= 10 => (buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[8], buf[9]),
        0x11 if buf.len() >= 12 => (buf[3], buf[4], buf[5], buf[6], buf[7], buf[8], buf[10], buf[11]),
        _ => return None,
    };
    let mut state = PadState {
        thumb_lx: stick_i16(lx),
        thumb_ly: stick_i16(ly),
        thumb_rx: stick_i16(rx),
        thumb_ry: stick_i16(ry),
        left_trigger: lt,
        right_trigger: rt,
        ..PadState::default()
    };
    apply_sony_face(&mut state, face, shoulders);
    if shoulders & 0x04 != 0 {
        state.left_trigger = state.left_trigger.max(255);
    }
    if shoulders & 0x08 != 0 {
        state.right_trigger = state.right_trigger.max(255);
    }
    Some(state)
}

fn parse_dualsense_hid(buf: &[u8]) -> Option<PadState> {
    let (lx, ly, rx, ry, lt, rt, face, shoulders) = match buf.first().copied()? {
        0x01 if buf.len() >= 10 => (buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[8], buf[9]),
        0x31 if buf.len() >= 11 => (buf[2], buf[3], buf[4], buf[5], buf[6], buf[7], buf[9], buf[10]),
        _ => return None,
    };
    let mut state = PadState {
        thumb_lx: stick_i16(lx),
        thumb_ly: stick_i16(ly),
        thumb_rx: stick_i16(rx),
        thumb_ry: stick_i16(ry),
        left_trigger: lt,
        right_trigger: rt,
        ..PadState::default()
    };
    apply_sony_face(&mut state, face, shoulders);
    Some(state)
}

fn parse_switch_hid(buf: &[u8]) -> Option<PadState> {
    if buf.first().copied()? != 0x30 || buf.len() < 6 {
        return None;
    }
    let right = buf[3];
    let shared = buf[4];
    let left = buf[5];
    let mut state = PadState::default();
    if right & 0x01 != 0 {
        state.buttons |= PadButton::X.bit(); // Y west
    }
    if right & 0x02 != 0 {
        state.buttons |= PadButton::Y.bit(); // X north
    }
    if right & 0x04 != 0 {
        state.buttons |= PadButton::A.bit(); // B south
    }
    if right & 0x08 != 0 {
        state.buttons |= PadButton::B.bit(); // A east
    }
    if right & 0x40 != 0 {
        state.buttons |= PadButton::Rb.bit();
    }
    if right & 0x80 != 0 {
        state.right_trigger = 255;
        state.buttons |= PadButton::Rt.bit();
    }
    if shared & 0x01 != 0 {
        state.buttons |= PadButton::Back.bit();
    }
    if shared & 0x02 != 0 {
        state.buttons |= PadButton::Start.bit();
    }
    if shared & 0x04 != 0 {
        state.buttons |= PadButton::Rs.bit();
    }
    if shared & 0x08 != 0 {
        state.buttons |= PadButton::Ls.bit();
    }
    if left & 0x01 != 0 {
        state.buttons |= PadButton::DpadDown.bit();
    }
    if left & 0x02 != 0 {
        state.buttons |= PadButton::DpadUp.bit();
    }
    if left & 0x04 != 0 {
        state.buttons |= PadButton::DpadRight.bit();
    }
    if left & 0x08 != 0 {
        state.buttons |= PadButton::DpadLeft.bit();
    }
    if left & 0x40 != 0 {
        state.buttons |= PadButton::Lb.bit();
    }
    if left & 0x80 != 0 {
        state.left_trigger = 255;
        state.buttons |= PadButton::Lt.bit();
    }
    Some(state)
}

fn poll_physical(skip_xinput: Option<u32>) -> PadState {
    #[cfg(windows)]
    {
        win_impl::poll_physical(skip_xinput)
    }
    #[cfg(not(windows))]
    {
        let _ = skip_xinput;
        PadState::default()
    }
}

fn spawn_bridge() -> Result<BridgeHandle, String> {
    #[cfg(windows)]
    {
        win_impl::spawn_bridge()
    }
    #[cfg(not(windows))]
    {
        Err("僅支援 Windows 手把輸出".to_string())
    }
}

#[cfg(windows)]
mod win_impl {
    use super::*;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Media::Multimedia::{
        JOYERR_NOERROR, JOYINFOEX, JOY_RETURNBUTTONS, JOY_RETURNPOV, JOY_RETURNR, JOY_RETURNU,
        JOY_RETURNV, JOY_RETURNX, JOY_RETURNY, JOY_RETURNZ,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_NO_BUFFERING, FILE_FLAG_OVERLAPPED,
        FILE_FLAG_WRITE_THROUGH, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows_sys::Win32::System::Threading::CreateEventW;
    use windows_sys::Win32::System::IO::DeviceIoControl;

    const XINPUT_GAMEPAD_DPAD_UP: u16 = 0x0001;
    const XINPUT_GAMEPAD_DPAD_DOWN: u16 = 0x0002;
    const XINPUT_GAMEPAD_DPAD_LEFT: u16 = 0x0004;
    const XINPUT_GAMEPAD_DPAD_RIGHT: u16 = 0x0008;
    const XINPUT_GAMEPAD_START: u16 = 0x0010;
    const XINPUT_GAMEPAD_BACK: u16 = 0x0020;
    const XINPUT_GAMEPAD_LEFT_THUMB: u16 = 0x0040;
    const XINPUT_GAMEPAD_RIGHT_THUMB: u16 = 0x0080;
    const XINPUT_GAMEPAD_LEFT_SHOULDER: u16 = 0x0100;
    const XINPUT_GAMEPAD_RIGHT_SHOULDER: u16 = 0x0200;
    const XINPUT_GAMEPAD_A: u16 = 0x1000;
    const XINPUT_GAMEPAD_B: u16 = 0x2000;
    const XINPUT_GAMEPAD_X: u16 = 0x4000;
    const XINPUT_GAMEPAD_Y: u16 = 0x8000;

    #[repr(C)]
    #[derive(Clone, Copy)]
    #[allow(non_snake_case)]
    struct XInputGamepad {
        wButtons: u16,
        bLeftTrigger: u8,
        bRightTrigger: u8,
        sThumbLX: i16,
        sThumbLY: i16,
        sThumbRX: i16,
        sThumbRY: i16,
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    struct XInputState {
        dwPacketNumber: u32,
        Gamepad: XInputGamepad,
    }

    type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;

    type JoyGetNumDevsFn = unsafe extern "system" fn() -> u32;
    type JoyGetPosExFn = unsafe extern "system" fn(u32, *mut JOYINFOEX) -> u32;

    fn load_proc<T>(dll: &str, name: &[u8]) -> Option<T> {
        let wide: Vec<u16> = dll.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let module = LoadLibraryW(wide.as_ptr());
            if module.is_null() {
                return None;
            }
            let proc = GetProcAddress(module, name.as_ptr())?;
            Some(std::mem::transmute_copy(&proc))
        }
    }

    fn xinput_get_state_fn() -> Option<XInputGetStateFn> {
        static FN: OnceLock<Option<XInputGetStateFn>> = OnceLock::new();
        *FN.get_or_init(|| {
            load_proc("xinput1_4.dll\0", b"XInputGetState\0")
                .or_else(|| load_proc("xinput1_3.dll\0", b"XInputGetState\0"))
                .or_else(|| load_proc("xinput9_1_0.dll\0", b"XInputGetState\0"))
        })
    }

    fn joy_get_num_devs_fn() -> Option<JoyGetNumDevsFn> {
        static FN: OnceLock<Option<JoyGetNumDevsFn>> = OnceLock::new();
        *FN.get_or_init(|| load_proc("winmm.dll\0", b"joyGetNumDevs\0"))
    }

    fn joy_get_pos_ex_fn() -> Option<JoyGetPosExFn> {
        static FN: OnceLock<Option<JoyGetPosExFn>> = OnceLock::new();
        *FN.get_or_init(|| load_proc("winmm.dll\0", b"joyGetPosEx\0"))
    }

    pub fn connected_pad_names() -> Vec<String> {
        let mut names = hid_pad_names();
        let mut saw_xinput = false;
        for slot in 0..4 {
            if xinput_state(slot).is_some() {
                saw_xinput = true;
                names.push(format!("XInput {}", slot + 1));
            }
        }
        if !saw_xinput && names.is_empty() {
            let joy_count = joy_get_num_devs_fn().map(|f| unsafe { f() }).unwrap_or(0);
            for id in 0..joy_count {
                if winmm_state(id).is_some() {
                    names.push(format!("搖桿 {}", id + 1));
                }
            }
        }
        names
    }

    pub fn detect_pad_family() -> Option<PadFamily> {
        let hid = hid_families();
        if hid.contains(&PadFamily::DualSense) {
            return Some(PadFamily::DualSense);
        }
        if hid.contains(&PadFamily::DualShock4) {
            return Some(PadFamily::DualShock4);
        }
        if hid.contains(&PadFamily::Steam) {
            return Some(PadFamily::Steam);
        }
        if hid.contains(&PadFamily::Switch) {
            return Some(PadFamily::Switch);
        }
        if hid.contains(&PadFamily::Xbox) {
            return Some(PadFamily::Xbox);
        }
        for slot in 0..4 {
            if xinput_state(slot).is_some() {
                return Some(PadFamily::Xbox);
            }
        }
        let joy_count = joy_get_num_devs_fn().map(|f| unsafe { f() }).unwrap_or(0);
        for id in 0..joy_count {
            if winmm_state(id).is_some() {
                return Some(PadFamily::Xbox);
            }
        }
        None
    }

    pub fn poll_physical(skip_xinput: Option<u32>) -> PadState {
        let mut merged = PadState::default();
        let mut saw_xinput = false;
        for slot in 0..4 {
            if skip_xinput == Some(slot) {
                continue;
            }
            if let Some(state) = xinput_state(slot) {
                saw_xinput = true;
                merged.merge(state);
            }
        }
        let (hid_state, saw_hid) = poll_hid();
        merged.merge(hid_state);
        // 已有 XInput 或原生 HID 手把時不再合併 WinMM，避免同一支手把被算兩次。
        if !saw_xinput && !saw_hid {
            let joy_count = joy_get_num_devs_fn().map(|f| unsafe { f() }).unwrap_or(0);
            for id in 0..joy_count {
                if let Some(state) = winmm_state(id) {
                    merged.merge(state);
                }
            }
        }
        merged
    }

    const SONY_VID: u16 = 0x054C;
    const NINTENDO_VID: u16 = 0x057E;
    const XBOX_VID: u16 = 0x045E;
    const VALVE_VID: u16 = 0x28DE;
    const HID_GUID: Guid = Guid {
        data1: 0x4D1E55B2,
        data2: 0xF16F,
        data3: 0x11CF,
        data4: [0x88, 0xCB, 0x00, 0x11, 0x11, 0x00, 0x00, 0x30],
    };
    const DIGCF_PRESENT: u32 = 0x02;
    const DIGCF_DEVICEINTERFACE: u32 = 0x10;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct HidAttributes {
        size: u32,
        vendor_id: u16,
        product_id: u16,
        version: u16,
    }

    #[repr(C)]
    struct SpDeviceInterfaceData {
        cb_size: u32,
        interface_class_guid: Guid,
        flags: u32,
        reserved: usize,
    }

    type HidDGetAttributesFn = unsafe extern "system" fn(HANDLE, *mut HidAttributes) -> u8;
    type HidDGetInputReportFn = unsafe extern "system" fn(HANDLE, *mut u8, u32) -> u8;
    type HidDSetOutputReportFn = unsafe extern "system" fn(HANDLE, *mut u8, u32) -> u8;
    type HidDGetPreparsedDataFn = unsafe extern "system" fn(HANDLE, *mut isize) -> u8;
    type HidDFreePreparsedDataFn = unsafe extern "system" fn(isize) -> u8;
    type HidPGetCapsFn = unsafe extern "system" fn(isize, *mut HidpCaps) -> i32;
    type SetupDiGetClassDevsWFn =
        unsafe extern "system" fn(*const Guid, *const u16, isize, u32) -> isize;
    type SetupDiEnumDeviceInterfacesFn =
        unsafe extern "system" fn(isize, *mut core::ffi::c_void, *const Guid, u32, *mut SpDeviceInterfaceData) -> i32;
    type SetupDiGetDeviceInterfaceDetailWFn = unsafe extern "system" fn(
        isize,
        *const SpDeviceInterfaceData,
        *mut u8,
        u32,
        *mut u32,
        *mut core::ffi::c_void,
    ) -> i32;
    type SetupDiDestroyDeviceInfoListFn = unsafe extern "system" fn(isize) -> i32;

    #[repr(C)]
    struct HidpCaps {
        usage: u16,
        usage_page: u16,
        input_report_byte_length: u16,
        output_report_byte_length: u16,
        feature_report_byte_length: u16,
        reserved: [u16; 17],
        number_link_collection_nodes: u16,
        number_input_button_caps: u16,
        number_input_value_caps: u16,
        number_input_data_indices: u16,
        number_output_button_caps: u16,
        number_output_value_caps: u16,
        number_output_data_indices: u16,
        number_feature_button_caps: u16,
        number_feature_value_caps: u16,
        number_feature_data_indices: u16,
    }

    struct HidFns {
        get_attributes: HidDGetAttributesFn,
        get_input_report: HidDGetInputReportFn,
        set_output_report: HidDSetOutputReportFn,
        get_preparsed: HidDGetPreparsedDataFn,
        free_preparsed: HidDFreePreparsedDataFn,
        get_caps: HidPGetCapsFn,
        get_class_devs: SetupDiGetClassDevsWFn,
        enum_interfaces: SetupDiEnumDeviceInterfacesFn,
        get_detail: SetupDiGetDeviceInterfaceDetailWFn,
        destroy_list: SetupDiDestroyDeviceInfoListFn,
    }

    struct HidDev {
        handle: HANDLE,
        vid: u16,
        pid: u16,
        family: PadFamily,
        name: String,
        switch_ready: bool,
    }

    unsafe impl Send for HidDev {}

    impl Drop for HidDev {
        fn drop(&mut self) {
            if !self.handle.is_null() && self.handle != INVALID_HANDLE_VALUE {
                unsafe {
                    CloseHandle(self.handle);
                }
            }
        }
    }

    struct HidCache {
        devices: Vec<HidDev>,
        scanned_at: Option<Instant>,
    }

    fn hid_cache() -> &'static Mutex<HidCache> {
        static CACHE: OnceLock<Mutex<HidCache>> = OnceLock::new();
        CACHE.get_or_init(|| {
            Mutex::new(HidCache {
                devices: Vec::new(),
                scanned_at: None,
            })
        })
    }

    fn hid_fns() -> Option<&'static HidFns> {
        static FNS: OnceLock<Option<HidFns>> = OnceLock::new();
        FNS.get_or_init(|| {
            Some(HidFns {
                get_attributes: load_proc("hid.dll\0", b"HidD_GetAttributes\0")?,
                get_input_report: load_proc("hid.dll\0", b"HidD_GetInputReport\0")?,
                set_output_report: load_proc("hid.dll\0", b"HidD_SetOutputReport\0")?,
                get_preparsed: load_proc("hid.dll\0", b"HidD_GetPreparsedData\0")?,
                free_preparsed: load_proc("hid.dll\0", b"HidD_FreePreparsedData\0")?,
                get_caps: load_proc("hid.dll\0", b"HidP_GetCaps\0")?,
                get_class_devs: load_proc("setupapi.dll\0", b"SetupDiGetClassDevsW\0")?,
                enum_interfaces: load_proc("setupapi.dll\0", b"SetupDiEnumDeviceInterfaces\0")?,
                get_detail: load_proc("setupapi.dll\0", b"SetupDiGetDeviceInterfaceDetailW\0")?,
                destroy_list: load_proc("setupapi.dll\0", b"SetupDiDestroyDeviceInfoList\0")?,
            })
        })
        .as_ref()
    }

    fn hid_family(vid: u16, pid: u16) -> Option<(PadFamily, &'static str)> {
        match (vid, pid) {
            (SONY_VID, 0x05C4 | 0x09CC | 0x0BA0) => Some((PadFamily::DualShock4, "DualShock 4")),
            (SONY_VID, 0x0CE6) => Some((PadFamily::DualSense, "DualSense")),
            (SONY_VID, 0x0DF2) => Some((PadFamily::DualSense, "DualSense Edge")),
            (NINTENDO_VID, 0x2009) => Some((PadFamily::Switch, "Switch Pro")),
            (NINTENDO_VID, 0x2006) => Some((PadFamily::Switch, "Joy-Con L")),
            (NINTENDO_VID, 0x2007) => Some((PadFamily::Switch, "Joy-Con R")),
            (NINTENDO_VID, 0x200E) => Some((PadFamily::Switch, "Joy-Con")),
            (XBOX_VID, _) => Some((PadFamily::Xbox, "Xbox")),
            (VALVE_VID, _) => Some((PadFamily::Steam, "Steam")),
            _ => None,
        }
    }

    fn open_hid(path: &[u16]) -> HANDLE {
        unsafe {
            let write = CreateFileW(
                path.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                std::ptr::null_mut(),
            );
            if write != INVALID_HANDLE_VALUE {
                return write;
            }
            CreateFileW(
                path.as_ptr(),
                GENERIC_READ,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                std::ptr::null_mut(),
            )
        }
    }

    fn scan_hid_devices() -> Vec<HidDev> {
        let Some(fns) = hid_fns() else {
            return Vec::new();
        };
        let mut devices = Vec::new();
        unsafe {
            let info = (fns.get_class_devs)(
                &HID_GUID,
                std::ptr::null(),
                0,
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            );
            if info == 0 || info == -1 {
                return devices;
            }
            let mut index = 0u32;
            loop {
                let mut iface = SpDeviceInterfaceData {
                    cb_size: std::mem::size_of::<SpDeviceInterfaceData>() as u32,
                    interface_class_guid: HID_GUID,
                    flags: 0,
                    reserved: 0,
                };
                if (fns.enum_interfaces)(info, std::ptr::null_mut(), &HID_GUID, index, &mut iface) == 0
                {
                    break;
                }
                index += 1;
                let mut needed = 0u32;
                (fns.get_detail)(
                    info,
                    &iface,
                    std::ptr::null_mut(),
                    0,
                    &mut needed,
                    std::ptr::null_mut(),
                );
                if needed < 8 {
                    continue;
                }
                let mut buf = vec![0u8; needed as usize];
                buf[..4].copy_from_slice(&8u32.to_le_bytes());
                if (fns.get_detail)(
                    info,
                    &iface,
                    buf.as_mut_ptr(),
                    needed,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                ) == 0
                {
                    continue;
                }
                let mut path = Vec::new();
                for chunk in buf[4..].chunks_exact(2) {
                    let ch = u16::from_le_bytes([chunk[0], chunk[1]]);
                    path.push(ch);
                    if ch == 0 || path.len() > 512 {
                        break;
                    }
                }
                if path.last().copied() != Some(0) {
                    path.push(0);
                }
                let handle = open_hid(&path);
                if handle == INVALID_HANDLE_VALUE {
                    continue;
                }
                let mut attr = HidAttributes {
                    size: std::mem::size_of::<HidAttributes>() as u32,
                    vendor_id: 0,
                    product_id: 0,
                    version: 0,
                };
                if (fns.get_attributes)(handle, &mut attr) == 0 {
                    CloseHandle(handle);
                    continue;
                }
                let Some((family, name)) = hid_family(attr.vendor_id, attr.product_id) else {
                    CloseHandle(handle);
                    continue;
                };
                if !hid_is_gamepad(fns, handle) {
                    CloseHandle(handle);
                    continue;
                };
                devices.push(HidDev {
                    handle,
                    vid: attr.vendor_id,
                    pid: attr.product_id,
                    family,
                    name: name.to_string(),
                    switch_ready: false,
                });
            }
            (fns.destroy_list)(info);
        }
        devices
    }

    fn refresh_hid_cache(cache: &mut HidCache) {
        let stale = cache
            .scanned_at
            .map(|t| t.elapsed() > Duration::from_millis(1000))
            .unwrap_or(true);
        if stale {
            cache.devices = scan_hid_devices();
            cache.scanned_at = Some(Instant::now());
        }
    }

    fn hid_pad_names() -> Vec<String> {
        let Ok(mut cache) = hid_cache().lock() else {
            return Vec::new();
        };
        refresh_hid_cache(&mut cache);
        cache.devices.iter().map(|d| d.name.clone()).collect()
    }

    fn hid_families() -> Vec<PadFamily> {
        let Ok(mut cache) = hid_cache().lock() else {
            return Vec::new();
        };
        refresh_hid_cache(&mut cache);
        cache.devices.iter().map(|d| d.family).collect()
    }

    fn hid_is_gamepad(fns: &HidFns, handle: HANDLE) -> bool {
        unsafe {
            let mut preparsed = 0isize;
            if (fns.get_preparsed)(handle, &mut preparsed) == 0 || preparsed == 0 {
                return false;
            }
            let mut caps = HidpCaps {
                usage: 0,
                usage_page: 0,
                input_report_byte_length: 0,
                output_report_byte_length: 0,
                feature_report_byte_length: 0,
                reserved: [0; 17],
                number_link_collection_nodes: 0,
                number_input_button_caps: 0,
                number_input_value_caps: 0,
                number_input_data_indices: 0,
                number_output_button_caps: 0,
                number_output_value_caps: 0,
                number_output_data_indices: 0,
                number_feature_button_caps: 0,
                number_feature_value_caps: 0,
                number_feature_data_indices: 0,
            };
            let status = (fns.get_caps)(preparsed, &mut caps);
            (fns.free_preparsed)(preparsed);
            status == 0x00110000 && caps.usage_page == 0x01 && matches!(caps.usage, 0x04 | 0x05 | 0x08)
        }
    }

    fn hid_get_report(handle: HANDLE, report_id: u8, len: usize) -> Option<Vec<u8>> {
        let fns = hid_fns()?;
        let mut buf = vec![0u8; len];
        buf[0] = report_id;
        let ok = unsafe { (fns.get_input_report)(handle, buf.as_mut_ptr(), len as u32) };
        if ok != 0 {
            Some(buf)
        } else {
            None
        }
    }

    fn hid_set_report(handle: HANDLE, buf: &mut [u8]) -> bool {
        let Some(fns) = hid_fns() else {
            return false;
        };
        unsafe { (fns.set_output_report)(handle, buf.as_mut_ptr(), buf.len() as u32) != 0 }
    }

    fn switch_usb_init(dev: &mut HidDev) {
        if dev.family != PadFamily::Switch || dev.switch_ready {
            return;
        }
        let mut handshake = [0u8; 64];
        handshake[0] = 0x80;
        handshake[1] = 0x02;
        let _ = hid_set_report(dev.handle, &mut handshake);
        handshake[1] = 0x04;
        let _ = hid_set_report(dev.handle, &mut handshake);

        let mut cmd = [0u8; 64];
        cmd[0] = 0x01;
        cmd[2] = 0x00;
        cmd[3] = 0x01;
        cmd[4] = 0x40;
        cmd[5] = 0x40;
        cmd[6] = 0x00;
        cmd[7] = 0x01;
        cmd[8] = 0x40;
        cmd[9] = 0x40;
        cmd[10] = 0x03;
        cmd[11] = 0x30;
        let _ = hid_set_report(dev.handle, &mut cmd);
        dev.switch_ready = true;
    }

    fn read_hid_dev(dev: &mut HidDev) -> Option<PadState> {
        match (dev.vid, dev.pid) {
            (SONY_VID, 0x05C4 | 0x09CC | 0x0BA0) => hid_get_report(dev.handle, 0x01, 64)
                .and_then(|buf| parse_ds4_hid(&buf))
                .or_else(|| hid_get_report(dev.handle, 0x11, 78).and_then(|buf| parse_ds4_hid(&buf))),
            (SONY_VID, 0x0CE6 | 0x0DF2) => hid_get_report(dev.handle, 0x01, 64)
                .and_then(|buf| parse_dualsense_hid(&buf))
                .or_else(|| {
                    hid_get_report(dev.handle, 0x31, 78).and_then(|buf| parse_dualsense_hid(&buf))
                }),
            (NINTENDO_VID, _) => {
                switch_usb_init(dev);
                hid_get_report(dev.handle, 0x30, 64).and_then(|buf| parse_switch_hid(&buf))
            }
            _ => None,
        }
    }

    fn poll_hid() -> (PadState, bool) {
        let Ok(mut cache) = hid_cache().lock() else {
            return (PadState::default(), false);
        };
        refresh_hid_cache(&mut cache);
        let mut merged = PadState::default();
        let mut saw = false;
        for dev in &mut cache.devices {
            if let Some(state) = read_hid_dev(dev) {
                saw = true;
                merged.merge(state);
            }
        }
        (merged, saw)
    }

    pub fn spawn_bridge() -> Result<BridgeHandle, String> {
        let target = VirtualXboxPad::connect()?;
        let skip_slot = target.user_index();

        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let join = thread::Builder::new()
            .name("gamepad-bridge".into())
            .spawn(move || {
                while !stop_thread.load(Ordering::Relaxed) {
                    let mut state = poll_physical(skip_slot);
                    if let Ok(mut rt) = runtime().lock() {
                        if let Some((button, until)) = rt.pending {
                            if Instant::now() <= until {
                                state.press(button);
                            } else {
                                rt.pending = None;
                            }
                        }
                    }
                    let _ = target.update(to_xgamepad(state));
                    thread::sleep(BRIDGE_TICK);
                }
            })
            .map_err(|e| format!("無法啟動手把轉送執行緒: {e}"))?;

        Ok(BridgeHandle {
            stop,
            join: Some(join),
        })
    }

    fn xinput_state(slot: u32) -> Option<PadState> {
        let get_state = xinput_get_state_fn()?;
        let mut raw = XInputState {
            dwPacketNumber: 0,
            Gamepad: XInputGamepad {
                wButtons: 0,
                bLeftTrigger: 0,
                bRightTrigger: 0,
                sThumbLX: 0,
                sThumbLY: 0,
                sThumbRX: 0,
                sThumbRY: 0,
            },
        };
        let ok = unsafe { get_state(slot, &mut raw) } == 0;
        if !ok {
            return None;
        }
        let pad = raw.Gamepad;
        let mut buttons = 0u32;
        let flags = [
            (XINPUT_GAMEPAD_A, PadButton::A),
            (XINPUT_GAMEPAD_B, PadButton::B),
            (XINPUT_GAMEPAD_X, PadButton::X),
            (XINPUT_GAMEPAD_Y, PadButton::Y),
            (XINPUT_GAMEPAD_LEFT_SHOULDER, PadButton::Lb),
            (XINPUT_GAMEPAD_RIGHT_SHOULDER, PadButton::Rb),
            (XINPUT_GAMEPAD_BACK, PadButton::Back),
            (XINPUT_GAMEPAD_START, PadButton::Start),
            (XINPUT_GAMEPAD_LEFT_THUMB, PadButton::Ls),
            (XINPUT_GAMEPAD_RIGHT_THUMB, PadButton::Rs),
            (XINPUT_GAMEPAD_DPAD_UP, PadButton::DpadUp),
            (XINPUT_GAMEPAD_DPAD_DOWN, PadButton::DpadDown),
            (XINPUT_GAMEPAD_DPAD_LEFT, PadButton::DpadLeft),
            (XINPUT_GAMEPAD_DPAD_RIGHT, PadButton::DpadRight),
        ];
        for (flag, button) in flags {
            if pad.wButtons & flag != 0 {
                buttons |= button.bit();
            }
        }
        Some(PadState {
            buttons,
            left_trigger: pad.bLeftTrigger,
            right_trigger: pad.bRightTrigger,
            thumb_lx: pad.sThumbLX,
            thumb_ly: pad.sThumbLY,
            thumb_rx: pad.sThumbRX,
            thumb_ry: pad.sThumbRY,
        })
    }

    fn winmm_state(id: u32) -> Option<PadState> {
        let get_pos = joy_get_pos_ex_fn()?;
        let mut info = JOYINFOEX {
            dwSize: std::mem::size_of::<JOYINFOEX>() as u32,
            dwFlags: (JOY_RETURNX
                | JOY_RETURNY
                | JOY_RETURNZ
                | JOY_RETURNR
                | JOY_RETURNU
                | JOY_RETURNV
                | JOY_RETURNPOV
                | JOY_RETURNBUTTONS) as u32,
            dwXpos: 0,
            dwYpos: 0,
            dwZpos: 0,
            dwRpos: 0,
            dwUpos: 0,
            dwVpos: 0,
            dwButtons: 0,
            dwButtonNumber: 0,
            dwPOV: 0,
            dwReserved1: 0,
            dwReserved2: 0,
        };
        let ok = unsafe { get_pos(id, &mut info) } == JOYERR_NOERROR;
        if !ok {
            return None;
        }
        let dw_buttons = info.dwButtons;
        let dw_pov = info.dwPOV;
        let dw_x = info.dwXpos;
        let dw_y = info.dwYpos;
        let dw_z = info.dwZpos;
        let dw_r = info.dwRpos;
        let dw_u = info.dwUpos;
        let dw_v = info.dwVpos;
        let mut buttons = 0u32;
        let map = [
            PadButton::A,
            PadButton::B,
            PadButton::X,
            PadButton::Y,
            PadButton::Lb,
            PadButton::Rb,
            PadButton::Back,
            PadButton::Start,
            PadButton::Ls,
            PadButton::Rs,
        ];
        for (idx, button) in map.into_iter().enumerate() {
            if dw_buttons & (1 << idx) != 0 {
                buttons |= button.bit();
            }
        }
        match dw_pov {
            0..=4500 | 31500..=35999 => buttons |= PadButton::DpadUp.bit(),
            4501..=13500 => buttons |= PadButton::DpadRight.bit(),
            13501..=22500 => buttons |= PadButton::DpadDown.bit(),
            22501..=31499 => buttons |= PadButton::DpadLeft.bit(),
            _ => {}
        }
        let axis = |v: u32| -> i16 { ((v as i32 - 32767) * 2).clamp(-32768, 32767) as i16 };
        let trigger = |v: u32| -> u8 { (v / 257).min(255) as u8 };
        Some(PadState {
            buttons,
            left_trigger: trigger(dw_z),
            right_trigger: trigger(dw_r),
            thumb_lx: axis(dw_x),
            thumb_ly: -axis(dw_y),
            thumb_rx: axis(dw_u),
            thumb_ry: -axis(dw_v),
        })
    }

    fn to_xgamepad(state: PadState) -> XInputGamepad {
        let mut raw = 0u16;
        let flags = [
            (PadButton::A, XINPUT_GAMEPAD_A),
            (PadButton::B, XINPUT_GAMEPAD_B),
            (PadButton::X, XINPUT_GAMEPAD_X),
            (PadButton::Y, XINPUT_GAMEPAD_Y),
            (PadButton::Lb, XINPUT_GAMEPAD_LEFT_SHOULDER),
            (PadButton::Rb, XINPUT_GAMEPAD_RIGHT_SHOULDER),
            (PadButton::Back, XINPUT_GAMEPAD_BACK),
            (PadButton::Start, XINPUT_GAMEPAD_START),
            (PadButton::Ls, XINPUT_GAMEPAD_LEFT_THUMB),
            (PadButton::Rs, XINPUT_GAMEPAD_RIGHT_THUMB),
            (PadButton::DpadUp, XINPUT_GAMEPAD_DPAD_UP),
            (PadButton::DpadDown, XINPUT_GAMEPAD_DPAD_DOWN),
            (PadButton::DpadLeft, XINPUT_GAMEPAD_DPAD_LEFT),
            (PadButton::DpadRight, XINPUT_GAMEPAD_DPAD_RIGHT),
        ];
        for (button, flag) in flags {
            if state.buttons & button.bit() != 0 {
                raw |= flag;
            }
        }
        XInputGamepad {
            wButtons: raw,
            bLeftTrigger: state.left_trigger,
            bRightTrigger: state.right_trigger,
            sThumbLX: state.thumb_lx,
            sThumbLY: state.thumb_ly,
            sThumbRX: state.thumb_rx,
            sThumbRY: state.thumb_ry,
        }
    }

    const IOCTL_PLUGIN_TARGET: u32 = 0x2AA004;
    const IOCTL_UNPLUG_TARGET: u32 = 0x2AA008;
    const IOCTL_WAIT_DEVICE_READY: u32 = 0x2AA010;
    const IOCTL_XUSB_SUBMIT_REPORT: u32 = 0x2AA808;
    const IOCTL_XUSB_GET_USER_INDEX: u32 = 0x2AE81C;

    #[repr(C)]
    struct PluginTarget {
        size: u32,
        serial_no: u32,
        target_type: i32,
        vendor_id: u16,
        product_id: u16,
    }

    #[repr(C)]
    struct SerialRequest {
        size: u32,
        serial_no: u32,
    }

    #[repr(C)]
    struct XusbSubmitReport {
        size: u32,
        serial_no: u32,
        report: XInputGamepad,
    }

    #[repr(C)]
    struct XusbGetUserIndex {
        size: u32,
        serial_no: u32,
        user_index: u32,
    }

    struct VirtualXboxPad {
        device: HANDLE,
        event: HANDLE,
        serial_no: u32,
    }

    // HANDLE 只在建立它的橋接執行緒與 Drop 期間使用。
    unsafe impl Send for VirtualXboxPad {}

    impl VirtualXboxPad {
        fn connect() -> Result<Self, String> {
            let path: Vec<u16> = "\\\\.\\ViGEmBus\0".encode_utf16().collect();
            let device = unsafe {
                CreateFileW(
                    path.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL
                        | FILE_FLAG_NO_BUFFERING
                        | FILE_FLAG_WRITE_THROUGH
                        | FILE_FLAG_OVERLAPPED,
                    std::ptr::null_mut(),
                )
            };
            if device == INVALID_HANDLE_VALUE || device.is_null() {
                return Err("手把喝水需要先安裝 ViGEmBus 驅動，安裝後請重開本程式。".to_string());
            }
            let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
            if event.is_null() {
                unsafe { CloseHandle(device) };
                return Err("無法建立虛擬手把同步事件。".to_string());
            }
            let mut pad = Self {
                device,
                event,
                serial_no: 0,
            };
            pad.plugin()?;
            pad.wait_ready();
            Ok(pad)
        }

        fn plugin(&mut self) -> Result<(), String> {
            for serial in 1..u16::MAX as u32 {
                let mut req = PluginTarget {
                    size: std::mem::size_of::<PluginTarget>() as u32,
                    serial_no: serial,
                    target_type: 0,
                    vendor_id: 0x045E,
                    product_id: 0x028E,
                };
                if ioctl(self.device, self.event, IOCTL_PLUGIN_TARGET, &mut req, None).is_ok() {
                    self.serial_no = serial;
                    return Ok(());
                }
            }
            Err("無法建立虛擬 Xbox 手把。".to_string())
        }

        fn wait_ready(&self) {
            let mut req = SerialRequest {
                size: std::mem::size_of::<SerialRequest>() as u32,
                serial_no: self.serial_no,
            };
            let _ = ioctl(
                self.device,
                self.event,
                IOCTL_WAIT_DEVICE_READY,
                &mut req,
                None,
            );
        }

        fn user_index(&self) -> Option<u32> {
            let mut req = XusbGetUserIndex {
                size: std::mem::size_of::<XusbGetUserIndex>() as u32,
                serial_no: self.serial_no,
                user_index: 0,
            };
            let out = &mut req as *mut XusbGetUserIndex as *mut core::ffi::c_void;
            ioctl(
                self.device,
                self.event,
                IOCTL_XUSB_GET_USER_INDEX,
                &mut req,
                Some(out),
            )
            .ok()
            .map(|_| req.user_index)
        }

        fn update(&self, report: XInputGamepad) -> Result<(), String> {
            let mut req = XusbSubmitReport {
                size: std::mem::size_of::<XusbSubmitReport>() as u32,
                serial_no: self.serial_no,
                report,
            };
            ioctl(
                self.device,
                self.event,
                IOCTL_XUSB_SUBMIT_REPORT,
                &mut req,
                None,
            )
        }
    }

    impl Drop for VirtualXboxPad {
        fn drop(&mut self) {
            if self.serial_no != 0 {
                let mut req = SerialRequest {
                    size: std::mem::size_of::<SerialRequest>() as u32,
                    serial_no: self.serial_no,
                };
                let _ = ioctl(
                    self.device,
                    self.event,
                    IOCTL_UNPLUG_TARGET,
                    &mut req,
                    None,
                );
            }
            unsafe {
                if !self.event.is_null() {
                    CloseHandle(self.event);
                }
                if !self.device.is_null() && self.device != INVALID_HANDLE_VALUE {
                    CloseHandle(self.device);
                }
            }
        }
    }

    fn ioctl<T>(
        device: HANDLE,
        event: HANDLE,
        code: u32,
        input: &mut T,
        output: Option<*mut core::ffi::c_void>,
    ) -> Result<(), String> {
        let mut transferred = 0u32;
        let mut overlapped = OVERLAPPED {
            Internal: 0,
            InternalHigh: 0,
            Anonymous: unsafe { std::mem::zeroed() },
            hEvent: event,
        };
        let out_ptr = output.unwrap_or(std::ptr::null_mut());
        let out_len = if output.is_some() {
            std::mem::size_of::<T>() as u32
        } else {
            0
        };
        unsafe {
            DeviceIoControl(
                device,
                code,
                input as *mut T as *const _,
                std::mem::size_of::<T>() as u32,
                out_ptr,
                out_len,
                &mut transferred,
                &mut overlapped,
            );
            if GetOverlappedResult(device, &overlapped, &mut transferred, 1) == 0 {
                return Err("ViGEmBus 呼叫失敗。".to_string());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_bindings_parse_and_display() {
        assert_eq!(parse_pad_button("pad:lb"), Some(PadButton::Lb));
        assert_eq!(parse_pad_button("PAD:L1"), Some(PadButton::Lb));
        assert_eq!(parse_pad_button("pad:cross"), Some(PadButton::A));
        assert!(is_pad_binding("pad:rt"));
        assert!(!is_pad_binding("1"));
        assert_eq!(display_binding_label("pad:left"), "←");
        assert_eq!(display_binding_label("f6"), "F6");
        assert_eq!(PadButton::A.label_for(PadFamily::DualSense), "×");
        assert_eq!(PadButton::A.label_for(PadFamily::DualShock4), "×");
        assert_eq!(PadButton::A.label_for(PadFamily::Switch), "B");
        assert_eq!(PadButton::A.label_for(PadFamily::Steam), "A");
        assert_eq!(PadButton::Lb.label_for(PadFamily::DualShock4), "L1");
        assert_eq!(PadButton::Lt.label_for(PadFamily::Switch), "ZL");
        assert_eq!(sanitize_pad_layout("PS5"), "dualsense");
        assert_eq!(sanitize_pad_layout("PS4"), "dualshock4");
        assert_eq!(sanitize_pad_layout("steam"), "steam");
        assert_eq!(PadFamily::parse("auto"), PadFamily::Auto);
        assert_eq!(binding_unit("pad:a"), "PAD");
        assert!(bindings_need_bridge("pad:lb", "2"));
        assert!(!bindings_need_bridge("1", "2"));
    }

    #[test]
    fn hid_reports_map_to_xbox_positions() {
        let mut ds4 = [0u8; 64];
        ds4[0] = 0x01;
        ds4[5] = 0x20 | 0x08; // Cross + hat neutral
        ds4[6] = 0x01; // L1
        ds4[8] = 200; // L2
        let ds4_state = parse_ds4_hid(&ds4).expect("ds4");
        assert!(button_held(ds4_state.held_mask(), PadButton::A));
        assert!(button_held(ds4_state.held_mask(), PadButton::Lb));
        assert!(button_held(ds4_state.held_mask(), PadButton::Lt));

        let mut dualsense = [0u8; 64];
        dualsense[0] = 0x01;
        dualsense[5] = 180;
        dualsense[8] = 0x40 | 0x08; // Circle
        dualsense[9] = 0x02; // R1
        let ds_state = parse_dualsense_hid(&dualsense).expect("dualsense");
        assert!(button_held(ds_state.held_mask(), PadButton::B));
        assert!(button_held(ds_state.held_mask(), PadButton::Rb));
        assert!(button_held(ds_state.held_mask(), PadButton::Lt));

        let mut switch = [0u8; 64];
        switch[0] = 0x30;
        switch[3] = 0x04; // south B
        switch[5] = 0x40; // L
        let sw_state = parse_switch_hid(&switch).expect("switch");
        assert!(button_held(sw_state.held_mask(), PadButton::A));
        assert!(button_held(sw_state.held_mask(), PadButton::Lb));
        assert!(!button_held(sw_state.held_mask(), PadButton::B));
    }

    #[test]
    fn unknown_binding_is_rejected_without_pressing() {
        assert!(!is_pad_binding("not-a-key"));
        assert!(crate::core::keyboard_sender::key_name_to_vk("not-a-key").is_none());
    }
}
