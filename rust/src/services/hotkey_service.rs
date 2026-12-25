//! 原生 Win32 RegisterHotKey 全域熱鍵服務（免鍵盤 Hook、0% 閒置 CPU、支援修飾組合鍵）。

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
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

/// 解析熱鍵字串（例如 "f6", "ctrl+f7", "alt+shift+1", "+", "ctrl++"）。
pub fn parse_hotkey(spec: &str) -> Option<ParsedHotkey> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut tokens: Vec<String> = Vec::new();
    if trimmed == "+" {
        tokens.push("+".to_string());
    } else if let Some(prefix) = trimmed.strip_suffix("++") {
        if prefix.trim().is_empty() {
            return None;
        }
        for part in prefix.split('+') {
            let p = part.trim().to_ascii_lowercase();
            if p.is_empty() {
                return None;
            }
            tokens.push(p);
        }
        tokens.push("+".to_string());
    } else {
        for part in trimmed.split('+') {
            let p = part.trim().to_ascii_lowercase();
            if p.is_empty() {
                return None;
            }
            tokens.push(p);
        }
    }

    let mut modifiers = MOD_NOREPEAT_BIT;
    let mut vk: Option<u32> = None;

    for tok in tokens {
        match tok.as_str() {
            "ctrl" | "control" => modifiers |= MOD_CTRL_BIT,
            "alt" => modifiers |= MOD_ALT_BIT,
            "shift" => modifiers |= MOD_SHIFT_BIT,
            other => {
                if vk.is_some() {
                    return None;
                }
                let code = key_name_to_vk(other)?;
                vk = Some(code as u32);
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

#[cfg(windows)]
#[derive(Default)]
struct HotkeyThreadSlot {
    tid: Option<u32>,
    stop_requested: bool,
    exited: bool,
}

pub struct HotkeyService {
    current: HotkeyBindings,
    shared_bindings: Arc<Mutex<HotkeyBindings>>,
    #[cfg(windows)]
    thread_slot: Arc<(Mutex<HotkeyThreadSlot>, Condvar)>,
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
        let thread_slot = Arc::new((Mutex::new(HotkeyThreadSlot::default()), Condvar::new()));

        #[cfg(windows)]
        let handle = {
            let shared_b = Arc::clone(&shared_bindings);
            let slot_arc = Arc::clone(&thread_slot);
            Some(thread::spawn(move || {
                win_hotkey_loop(shared_b, slot_arc, tx, repaint_cb);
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
            thread_slot,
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
        {
            let (lock, _) = &*self.thread_slot;
            if let Ok(guard) = lock.lock() {
                if let Some(tid) = guard.tid {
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
        {
            let (lock, cvar) = &*self.thread_slot;
            let tid_to_quit = if let Ok(mut guard) = lock.lock() {
                guard.stop_requested = true;
                while guard.tid.is_none() && !guard.exited {
                    guard = match cvar.wait(guard) {
                        Ok(g) => g,
                        Err(_) => return,
                    };
                }
                guard.tid
            } else {
                None
            };
            if let Some(tid) = tid_to_quit {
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
    thread_slot: Arc<(Mutex<HotkeyThreadSlot>, Condvar)>,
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
        let (lock, cvar) = &*thread_slot;
        let should_run = if let Ok(mut slot) = lock.lock() {
            if slot.stop_requested {
                slot.exited = true;
                cvar.notify_all();
                false
            } else {
                slot.tid = Some(tid);
                cvar.notify_all();
                true
            }
        } else {
            false
        };

        if should_run {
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

        if let Ok(mut slot) = lock.lock() {
            slot.tid = None;
            slot.exited = true;
            cvar.notify_all();
        }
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

    #[test]
    fn test_parse_hotkey_supports_plus_and_rejects_malformed() {
        let plus = parse_hotkey("+").expect("'+' should parse to VK_OEM_PLUS");
        assert_eq!(plus.vk, 0xBB);
        assert_eq!(plus.modifiers, MOD_NOREPEAT_BIT);

        let ctrl_plus = parse_hotkey("ctrl++").expect("'ctrl++' should parse to Ctrl+VK_OEM_PLUS");
        assert_eq!(ctrl_plus.vk, 0xBB);
        assert_eq!(ctrl_plus.modifiers, MOD_NOREPEAT_BIT | MOD_CTRL_BIT);

        assert_eq!(parse_hotkey("win+f6"), None);
        assert_eq!(parse_hotkey("ctrl+bogus+f6"), None);
        assert_eq!(parse_hotkey("ctrl+f6+f7"), None);
        assert_eq!(parse_hotkey("ctrl+"), None);
    }

    #[test]
    fn test_hotkey_service_immediate_stop_does_not_deadlock() {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let noop: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
            for _ in 0..5 {
                let mut svc = HotkeyService::start(
                    HotkeyBindings {
                        heal: "f6".to_string(),
                        mana: "f7".to_string(),
                        master: "f8".to_string(),
                    },
                    Arc::clone(&noop),
                );
                svc.stop();
            }
            let _ = tx.send(());
        });
        assert!(
            rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok(),
            "HotkeyService::stop deadlocked on immediate start/stop"
        );
    }
}
