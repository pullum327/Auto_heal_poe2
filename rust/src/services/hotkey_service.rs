//! 原生 Win32 RegisterHotKey 全域熱鍵服務（免鍵盤 Hook、0% 閒置 CPU、支援修飾組合鍵）。

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::core::keyboard_sender::key_name_to_vk;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyAction {
    ToggleHeal,
    ToggleMana,
    ToggleMaster,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedHotkey {
    pub modifiers: u32,
    pub vk: u32,
}

pub const MOD_ALT_BIT: u32 = 0x0001;
pub const MOD_CTRL_BIT: u32 = 0x0002;
pub const MOD_SHIFT_BIT: u32 = 0x0004;
pub const MOD_NOREPEAT_BIT: u32 = 0x4000;

/// 解析熱鍵字串（例如 "f6", "ctrl+f7", "alt+shift+1"）。
pub fn parse_hotkey(spec: &str) -> Option<ParsedHotkey> {
    let mut modifiers = MOD_NOREPEAT_BIT;
    let mut vk: Option<u32> = None;

    for raw in spec.to_ascii_lowercase().replace('+', " ").split_whitespace() {
        match raw {
            "ctrl" | "control" => modifiers |= MOD_CTRL_BIT,
            "alt" => modifiers |= MOD_ALT_BIT,
            "shift" => modifiers |= MOD_SHIFT_BIT,
            other => {
                if let Some(code) = key_name_to_vk(other) {
                    vk = Some(code as u32);
                }
            }
        }
    }

    vk.map(|vk| ParsedHotkey { modifiers, vk })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyBindings {
    pub heal: String,
    pub mana: String,
    pub master: String,
}

pub struct HotkeyService {
    current: HotkeyBindings,
    shared_bindings: Arc<Mutex<HotkeyBindings>>,
    #[cfg(windows)]
    thread_id: Arc<Mutex<Option<u32>>>,
    handle: Option<JoinHandle<()>>,
    rx: Receiver<HotkeyAction>,
}

#[cfg(windows)]
const WM_APP_REBIND: u32 = 0x8001;

impl HotkeyService {
    pub fn start(
        bindings: HotkeyBindings,
        repaint_cb: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let (tx, rx): (Sender<HotkeyAction>, Receiver<HotkeyAction>) = mpsc::channel();
        let shared_bindings = Arc::new(Mutex::new(bindings.clone()));

        #[cfg(windows)]
        let thread_id = Arc::new(Mutex::new(None));

        #[cfg(windows)]
        let handle = {
            let shared_b = Arc::clone(&shared_bindings);
            let tid_slot = Arc::clone(&thread_id);
            Some(thread::spawn(move || {
                win_hotkey_loop(shared_b, tid_slot, tx, repaint_cb);
            }))
        };

        #[cfg(not(windows))]
        let handle = {
            let _ = (tx, repaint_cb);
            None
        };

        Self {
            current: bindings,
            shared_bindings,
            #[cfg(windows)]
            thread_id,
            handle,
            rx,
        }
    }

    /// 僅在熱鍵設定真的有變動時通知背景執行緒重新註冊。
    pub fn update_if_changed(&mut self, bindings: HotkeyBindings) {
        if bindings == self.current {
            return;
        }
        self.current = bindings.clone();
        if let Ok(mut guard) = self.shared_bindings.lock() {
            *guard = bindings;
        }
        #[cfg(windows)]
        if let Ok(guard) = self.thread_id.lock() {
            if let Some(tid) = *guard {
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                        tid,
                        WM_APP_REBIND,
                        0,
                        0,
                    );
                }
            }
        }
    }

    pub fn poll_actions(&self) -> Vec<HotkeyAction> {
        let mut out = Vec::new();
        while let Ok(action) = self.rx.try_recv() {
            out.push(action);
        }
        out
    }

    pub fn stop(&mut self) {
        #[cfg(windows)]
        if let Ok(guard) = self.thread_id.lock() {
            if let Some(tid) = *guard {
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                        tid,
                        windows_sys::Win32::UI::WindowsAndMessaging::WM_QUIT,
                        0,
                        0,
                    );
                }
            }
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for HotkeyService {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(windows)]
fn win_hotkey_loop(
    shared_bindings: Arc<Mutex<HotkeyBindings>>,
    tid_slot: Arc<Mutex<Option<u32>>>,
    tx: Sender<HotkeyAction>,
    repaint_cb: Arc<dyn Fn() + Send + Sync>,
) {
    use std::mem;
    use std::ptr;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetMessageW, PeekMessageW, MSG, PM_NOREMOVE, WM_HOTKEY,
    };

    const ID_HEAL: i32 = 1;
    const ID_MANA: i32 = 2;
    const ID_MASTER: i32 = 3;

    let register_all = |b: &HotkeyBindings| unsafe {
        UnregisterHotKey(ptr::null_mut(), ID_HEAL);
        UnregisterHotKey(ptr::null_mut(), ID_MANA);
        UnregisterHotKey(ptr::null_mut(), ID_MASTER);

        if let Some(hk) = parse_hotkey(&b.heal) {
            if RegisterHotKey(ptr::null_mut(), ID_HEAL, hk.modifiers, hk.vk) == 0 {
                log::warn!("註冊補血熱鍵失敗: {}", b.heal);
            }
        }
        if let Some(hk) = parse_hotkey(&b.mana) {
            if RegisterHotKey(ptr::null_mut(), ID_MANA, hk.modifiers, hk.vk) == 0 {
                log::warn!("註冊補魔熱鍵失敗: {}", b.mana);
            }
        }
        if let Some(hk) = parse_hotkey(&b.master) {
            if RegisterHotKey(ptr::null_mut(), ID_MASTER, hk.modifiers, hk.vk) == 0 {
                log::warn!("註冊暫停熱鍵失敗: {}", b.master);
            }
        }
    };

    unsafe {
        // 先建立執行緒訊息佇列，避免主執行緒太快 PostThreadMessageW 遺失
        let mut msg: MSG = mem::zeroed();
        PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_NOREMOVE);

        let tid = GetCurrentThreadId();
        if let Ok(mut slot) = tid_slot.lock() {
            *slot = Some(tid);
        }

        if let Ok(b) = shared_bindings.lock() {
            register_all(&b);
        }

        loop {
            let ret = GetMessageW(&mut msg, ptr::null_mut(), 0, 0);
            if ret <= 0 {
                break;
            }
            if msg.message == WM_APP_REBIND {
                if let Ok(b) = shared_bindings.lock() {
                    register_all(&b);
                }
            } else if msg.message == WM_HOTKEY {
                let action = match msg.wParam as i32 {
                    ID_HEAL => Some(HotkeyAction::ToggleHeal),
                    ID_MANA => Some(HotkeyAction::ToggleMana),
                    ID_MASTER => Some(HotkeyAction::ToggleMaster),
                    _ => None,
                };
                if let Some(act) = action {
                    let _ = tx.send(act);
                    (repaint_cb)();
                }
            }
        }

        UnregisterHotKey(ptr::null_mut(), ID_HEAL);
        UnregisterHotKey(ptr::null_mut(), ID_MANA);
        UnregisterHotKey(ptr::null_mut(), ID_MASTER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_single_and_combo_hotkeys() {
        let f6 = parse_hotkey("f6").unwrap();
        assert_eq!(f6.vk, 0x75);
        assert_eq!(f6.modifiers, MOD_NOREPEAT_BIT);

        let combo = parse_hotkey("CTRL+Shift+F8").unwrap();
        assert_eq!(combo.vk, 0x77);
        assert_eq!(
            combo.modifiers,
            MOD_NOREPEAT_BIT | MOD_CTRL_BIT | MOD_SHIFT_BIT
        );
    }
}
