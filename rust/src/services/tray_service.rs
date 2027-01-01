//! 原生 Win32 系統列（System Tray）服務 — 零外部套件依賴、自繪紅藍雙色球體圖示、完整右鍵選單。

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleVisibility,
    ShowOverlay,
    ToggleMiniHud,
    ToggleHeal,
    ToggleMana,
    ToggleMaster,
    AutoLocate,
    OpenSettings,
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayState {
    pub overlay_visible: bool,
    pub mini_hud: bool,
    pub heal_enabled: bool,
    pub mana_enabled: bool,
    pub master_enabled: bool,
    pub hotkey_heal: String,
    pub hotkey_mana: String,
    pub hotkey_master: String,
    pub tooltip: String,
}

impl Default for TrayState {
    fn default() -> Self {
        Self {
            overlay_visible: true,
            mini_hud: false,
            heal_enabled: true,
            mana_enabled: true,
            master_enabled: true,
            hotkey_heal: "F6".to_string(),
            hotkey_mana: "F7".to_string(),
            hotkey_master: "F8".to_string(),
            tooltip: "POE2 Auto Flask".to_string(),
        }
    }
}

#[cfg(windows)]
#[derive(Default)]
struct TrayThreadSlot {
    hwnd: isize,
    stop_requested: bool,
    exited: bool,
}

pub struct TrayService {
    state: Arc<Mutex<TrayState>>,
    main_hwnd: Arc<AtomicIsize>,
    #[cfg(windows)]
    tray_slot: Arc<(Mutex<TrayThreadSlot>, Condvar)>,
    handle: Option<JoinHandle<()>>,
    rx: Receiver<TrayAction>,
}

#[cfg(windows)]
const WM_TRAY_ICON: u32 = 0x8002;
#[cfg(windows)]
const WM_TRAY_UPDATE_TIP: u32 = 0x8003;
#[cfg(windows)]
const WM_TRAY_SHUTDOWN: u32 = 0x8004;

impl TrayService {
    pub fn start(
        initial_state: TrayState,
        repaint_cb: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let (tx, rx): (Sender<TrayAction>, Receiver<TrayAction>) = mpsc::channel();
        let state = Arc::new(Mutex::new(initial_state));
        let main_hwnd = Arc::new(AtomicIsize::new(0));

        #[cfg(windows)]
        let tray_slot = Arc::new((Mutex::new(TrayThreadSlot::default()), Condvar::new()));

        #[cfg(windows)]
        let handle = {
            let st = Arc::clone(&state);
            let main_h = Arc::clone(&main_hwnd);
            let slot_arc = Arc::clone(&tray_slot);
            Some(thread::spawn(move || {
                win_tray::run_tray_loop(st, main_h, slot_arc, tx, repaint_cb);
            }))
        };

        #[cfg(not(windows))]
        let handle = {
            let _ = (tx, repaint_cb);
            None
        };

        Self {
            state,
            main_hwnd,
            #[cfg(windows)]
            tray_slot,
            handle,
            rx,
        }
    }

    pub fn set_main_hwnd(&self, hwnd: isize) {
        if hwnd != 0 {
            self.main_hwnd.store(hwnd, Ordering::Release);
        }
    }

    pub fn main_hwnd(&self) -> isize {
        self.main_hwnd.load(Ordering::Acquire)
    }

    pub fn sync_state(&self, new_state: TrayState) {
        let tip_changed = if let Ok(mut guard) = self.state.lock() {
            let changed = guard.tooltip != new_state.tooltip;
            *guard = new_state;
            changed
        } else {
            false
        };

        #[cfg(windows)]
        if tip_changed {
            let (lock, _) = &*self.tray_slot;
            let hwnd = lock.lock().map(|g| g.hwnd).unwrap_or(0);
            if hwnd != 0 {
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                        hwnd as *mut core::ffi::c_void,
                        WM_TRAY_UPDATE_TIP,
                        0,
                        0,
                    );
                }
            }
        }
    }

    pub fn poll_actions(&self) -> Vec<TrayAction> {
        let mut out = Vec::new();
        while let Ok(act) = self.rx.try_recv() {
            out.push(act);
        }
        out
    }

    pub fn stop(&mut self) {
        #[cfg(windows)]
        {
            let (lock, cvar) = &*self.tray_slot;
            let hwnd = if let Ok(mut guard) = lock.lock() {
                guard.stop_requested = true;
                while guard.hwnd == 0 && !guard.exited {
                    guard = match cvar.wait(guard) {
                        Ok(g) => g,
                        Err(_) => return,
                    };
                }
                guard.hwnd
            } else {
                0
            };
            if hwnd != 0 {
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                        hwnd as *mut core::ffi::c_void,
                        WM_TRAY_SHUTDOWN,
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

impl Drop for TrayService {
    fn drop(&mut self) {
        self.stop();
    }
}

/// 尋找目前行程中指定標題的主視窗 HWND（用於系統列快速隱藏/還原）。
#[cfg(windows)]
pub fn find_own_window_hwnd(title_prefix: &str) -> isize {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
    };

    struct SearchCtx {
        pid: u32,
        prefix: String,
        found: isize,
    }

    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam as *mut SearchCtx);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != ctx.pid {
            return 1;
        }
        let len = GetWindowTextLengthW(hwnd);
        if len > 0 {
            let mut buf = vec![0u16; (len + 1) as usize];
            let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
            if title.starts_with(&ctx.prefix) {
                ctx.found = hwnd as isize;
                return 0;
            }
        }
        1
    }

    let mut ctx = SearchCtx {
        pid: unsafe { GetCurrentProcessId() },
        prefix: title_prefix.to_string(),
        found: 0,
    };
    unsafe {
        EnumWindows(Some(cb), (&mut ctx as *mut SearchCtx) as LPARAM);
    }
    ctx.found
}

#[cfg(not(windows))]
pub fn find_own_window_hwnd(_title_prefix: &str) -> isize {
    0
}

#[cfg(windows)]
pub fn set_native_window_visible(hwnd: isize, visible: bool) {
    if hwnd == 0 {
        return;
    }
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetForegroundWindow, ShowWindow, SW_HIDE, SW_SHOW,
    };
    unsafe {
        let h = hwnd as *mut core::ffi::c_void;
        if visible {
            ShowWindow(h, SW_SHOW);
            SetForegroundWindow(h);
        } else {
            ShowWindow(h, SW_HIDE);
        }
    }
}

#[cfg(not(windows))]
pub fn set_native_window_visible(_hwnd: isize, _visible: bool) {}

#[cfg(windows)]
mod win_tray {
    use super::*;
    use std::ffi::c_void;
    use std::mem;
    use std::ptr;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
        GetSystemMetrics, GetWindowLongPtrW, LoadImageW, PostMessageW, IMAGE_ICON, SM_CXSMICON,
        SM_CYSMICON, PostQuitMessage, RegisterClassW, SetForegroundWindow,
        SetWindowLongPtrW, ShowWindow, TrackPopupMenu, TranslateMessage, GWLP_USERDATA, HICON,
        HWND_MESSAGE, ICONINFO, MF_CHECKED, MF_SEPARATOR, MF_STRING, MSG, SW_SHOW,
        TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, WM_CLOSE, WM_LBUTTONDBLCLK,
        WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
    };

    const MENU_TOGGLE_VISIBLE: usize = 1001;
    const MENU_TOGGLE_MINI: usize = 1002;
    const MENU_TOGGLE_HEAL: usize = 1003;
    const MENU_TOGGLE_MANA: usize = 1004;
    const MENU_TOGGLE_MASTER: usize = 1005;
    const MENU_AUTO_LOCATE: usize = 1006;
    const MENU_SETTINGS: usize = 1007;
    const MENU_QUIT: usize = 1008;

    struct TrayContext {
        state: Arc<Mutex<TrayState>>,
        main_hwnd: Arc<AtomicIsize>,
        tx: Sender<TrayAction>,
        repaint_cb: Arc<dyn Fn() + Send + Sync>,
        nid: NOTIFYICONDATAW,
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn write_tip(dst: &mut [u16; 128], text: &str) {
        dst.fill(0);
        for (i, ch) in text.encode_utf16().take(127).enumerate() {
            dst[i] = ch;
        }
    }

    /// 優先載入 exe 內嵌的應用程式圖示（資源 ID 1，依系統列小圖示尺寸挑選最佳解析度）；
    /// 若資源不存在（例如單元測試執行檔）則退回程式自繪的紅藍雙色球體圖示。
    unsafe fn load_app_icon(hinstance: *mut c_void) -> HICON {
        let cx = GetSystemMetrics(SM_CXSMICON).max(16);
        let cy = GetSystemMetrics(SM_CYSMICON).max(16);
        // MAKEINTRESOURCEW(1)
        let icon = LoadImageW(hinstance, 1usize as *const u16, IMAGE_ICON, cx, cy, 0);
        if icon.is_null() {
            create_orb_icon()
        } else {
            icon as HICON
        }
    }

    /// 程式動態繪製 32x32 暗黑毛玻璃紅藍雙色球體系統列圖示。
    unsafe fn create_orb_icon() -> HICON {
        const SIZE: i32 = 32;
        let mut bmi: BITMAPINFO = mem::zeroed();
        bmi.bmiHeader.biSize = mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = SIZE;
        bmi.bmiHeader.biHeight = -SIZE;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut bits: *mut c_void = ptr::null_mut();
        let color_bmp = CreateDIBSection(
            ptr::null_mut(),
            &bmi,
            DIB_RGB_COLORS,
            &mut bits,
            ptr::null_mut(),
            0,
        );
        if color_bmp.is_null() || bits.is_null() {
            return ptr::null_mut();
        }

        let buf = std::slice::from_raw_parts_mut(bits as *mut u8, (SIZE * SIZE * 4) as usize);
        let center = (SIZE as f32 - 1.0) * 0.5;
        let outer_r = 14.5_f32;
        let inner_r = 11.8_f32;

        for y in 0..SIZE {
            for x in 0..SIZE {
                let dx = x as f32 - center;
                let dy = y as f32 - center;
                let dist = (dx * dx + dy * dy).sqrt();
                let idx = ((y * SIZE + x) * 4) as usize;

                let (r, g, b, a) = if dist > outer_r + 0.6 {
                    (0, 0, 0, 0)
                } else if dist > inner_r {
                    // 深色外殼 + 微亮玻璃邊框
                    let rim = if (dist - outer_r).abs() < 1.1 { 72 } else { 24 };
                    (rim, rim + 4, rim + 12, 245)
                } else {
                    // 左半紅血球 #EF4444、右半藍魔球 #3B82F6 + 頂部柔光
                    let shine = ((1.0 - ((dx + 3.0).hypot(dy + 4.0) / 14.0)).clamp(0.0, 1.0)) * 65.0;
                    if dx < -0.5 {
                        (
                            (225.0 + shine * 0.4).min(255.0) as u8,
                            (58.0 + shine * 0.6).min(255.0) as u8,
                            (58.0 + shine * 0.6).min(255.0) as u8,
                            255,
                        )
                    } else if dx > 0.5 {
                        (
                            (52.0 + shine * 0.7).min(255.0) as u8,
                            (126.0 + shine * 0.7).min(255.0) as u8,
                            (242.0 + shine * 0.2).min(255.0) as u8,
                            255,
                        )
                    } else {
                        // 中央細緻暗色分隔線
                        (26, 30, 40, 255)
                    }
                };

                // BGRA premultiplied
                buf[idx] = b;
                buf[idx + 1] = g;
                buf[idx + 2] = r;
                buf[idx + 3] = a;
            }
        }

        let mask_bmp = CreateBitmap(SIZE, SIZE, 1, 1, ptr::null());
        let icon_info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let icon = CreateIconIndirect(&icon_info);
        DeleteObject(color_bmp as HGDIOBJ);
        if !mask_bmp.is_null() {
            DeleteObject(mask_bmp as HGDIOBJ);
        }
        icon
    }

    unsafe fn show_context_menu(hwnd: HWND, ctx: &TrayContext) {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let st = ctx.state.lock().map(|g| g.clone()).unwrap_or_default();

        let vis_label = if st.overlay_visible {
            "隱藏浮層至系統列"
        } else {
            "顯示浮層"
        };
        let vis_w = to_wide(vis_label);
        AppendMenuW(menu, MF_STRING, MENU_TOGGLE_VISIBLE, vis_w.as_ptr());

        let mini_w = to_wide("精簡膠囊模式 (Mini HUD)");
        let mini_flags = MF_STRING | if st.mini_hud { MF_CHECKED } else { 0 };
        AppendMenuW(menu, mini_flags, MENU_TOGGLE_MINI, mini_w.as_ptr());

        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());

        let heal_w = to_wide(&format!("自動補血 ({})", st.hotkey_heal));
        AppendMenuW(
            menu,
            MF_STRING | if st.heal_enabled { MF_CHECKED } else { 0 },
            MENU_TOGGLE_HEAL,
            heal_w.as_ptr(),
        );

        let mana_w = to_wide(&format!("自動補魔 ({})", st.hotkey_mana));
        AppendMenuW(
            menu,
            MF_STRING | if st.mana_enabled { MF_CHECKED } else { 0 },
            MENU_TOGGLE_MANA,
            mana_w.as_ptr(),
        );

        let master_w = to_wide(&format!("全域暫停 ({})", st.hotkey_master));
        AppendMenuW(
            menu,
            MF_STRING | if !st.master_enabled { MF_CHECKED } else { 0 },
            MENU_TOGGLE_MASTER,
            master_w.as_ptr(),
        );

        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());

        let auto_w = to_wide("一鍵自動定位球體");
        AppendMenuW(menu, MF_STRING, MENU_AUTO_LOCATE, auto_w.as_ptr());

        let set_w = to_wide("偏好設定");
        AppendMenuW(menu, MF_STRING, MENU_SETTINGS, set_w.as_ptr());

        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());

        let quit_w = to_wide("結束程式");
        AppendMenuW(menu, MF_STRING, MENU_QUIT, quit_w.as_ptr());

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            hwnd,
            ptr::null(),
        ) as usize;
        DestroyMenu(menu);

        let main_h = ctx.main_hwnd.load(Ordering::Acquire);
        let action = match cmd {
            MENU_TOGGLE_VISIBLE => Some(TrayAction::ToggleVisibility),
            MENU_TOGGLE_MINI => {
                if !st.overlay_visible && main_h != 0 {
                    ShowWindow(main_h as HWND, SW_SHOW);
                    SetForegroundWindow(main_h as HWND);
                }
                Some(TrayAction::ToggleMiniHud)
            }
            MENU_TOGGLE_HEAL => Some(TrayAction::ToggleHeal),
            MENU_TOGGLE_MANA => Some(TrayAction::ToggleMana),
            MENU_TOGGLE_MASTER => Some(TrayAction::ToggleMaster),
            MENU_AUTO_LOCATE => Some(TrayAction::AutoLocate),
            MENU_SETTINGS => {
                if !st.overlay_visible && main_h != 0 {
                    ShowWindow(main_h as HWND, SW_SHOW);
                    SetForegroundWindow(main_h as HWND);
                }
                Some(TrayAction::OpenSettings)
            }
            MENU_QUIT => {
                if main_h != 0 {
                    PostMessageW(main_h as HWND, WM_CLOSE, 0, 0);
                }
                Some(TrayAction::Quit)
            }
            _ => None,
        };

        if let Some(act) = action {
            if matches!(act, TrayAction::ToggleVisibility) && !st.overlay_visible && main_h != 0 {
                ShowWindow(main_h as HWND, SW_SHOW);
                SetForegroundWindow(main_h as HWND);
            }
            let _ = ctx.tx.send(act);
            (ctx.repaint_cb)();
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayContext;
        if !ptr.is_null() {
            let ctx = &mut *ptr;
            match msg {
                WM_TRAY_ICON => {
                    let event = (lparam & 0xFFFF) as u32;
                    match event {
                        WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                            let visible = ctx
                                .state
                                .lock()
                                .map(|g| g.overlay_visible)
                                .unwrap_or(true);
                            let main_h = ctx.main_hwnd.load(Ordering::Acquire);
                            if !visible && main_h != 0 {
                                ShowWindow(main_h as HWND, SW_SHOW);
                                SetForegroundWindow(main_h as HWND);
                                let _ = ctx.tx.send(TrayAction::ShowOverlay);
                            } else {
                                let _ = ctx.tx.send(TrayAction::ToggleVisibility);
                            }
                            (ctx.repaint_cb)();
                            return 0;
                        }
                        WM_RBUTTONUP => {
                            show_context_menu(hwnd, ctx);
                            return 0;
                        }
                        _ => {}
                    }
                }
                WM_TRAY_UPDATE_TIP => {
                    if let Ok(st) = ctx.state.lock() {
                        write_tip(&mut ctx.nid.szTip, &st.tooltip);
                        Shell_NotifyIconW(NIM_MODIFY, &ctx.nid);
                    }
                    return 0;
                }
                WM_TRAY_SHUTDOWN => {
                    DestroyWindow(hwnd);
                    PostQuitMessage(0);
                    return 0;
                }
                _ => {}
            }
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    pub fn run_tray_loop(
        state: Arc<Mutex<TrayState>>,
        main_hwnd: Arc<AtomicIsize>,
        tray_slot: Arc<(Mutex<TrayThreadSlot>, Condvar)>,
        tx: Sender<TrayAction>,
        repaint_cb: Arc<dyn Fn() + Send + Sync>,
    ) {
        let (lock, cvar) = &*tray_slot;
        let mark_exited = || {
            if let Ok(mut g) = lock.lock() {
                g.hwnd = 0;
                g.exited = true;
                cvar.notify_all();
            }
        };

        if lock.lock().map(|g| g.stop_requested).unwrap_or(true) {
            mark_exited();
            return;
        }

        unsafe {
            let hinstance = GetModuleHandleW(ptr::null());
            let class_name = to_wide("POE2AutoFlaskTrayClass");

            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: ptr::null_mut(),
                hCursor: ptr::null_mut(),
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                ptr::null_mut(),
                hinstance,
                ptr::null(),
            );
            if hwnd.is_null() {
                log::warn!("無法建立系統列隱藏訊息視窗");
                mark_exited();
                return;
            }

            let icon = load_app_icon(hinstance as *mut c_void);
            let mut nid: NOTIFYICONDATAW = mem::zeroed();
            nid.cbSize = mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY_ICON;
            nid.hIcon = icon;
            let initial_tip = state
                .lock()
                .map(|g| g.tooltip.clone())
                .unwrap_or_else(|_| "POE2 Auto Flask".to_string());
            write_tip(&mut nid.szTip, &initial_tip);

            Shell_NotifyIconW(NIM_ADD, &nid);

            let mut ctx = Box::new(TrayContext {
                state,
                main_hwnd,
                tx,
                repaint_cb,
                nid,
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *ctx as *mut TrayContext) as isize);

            // 必須在 GWLP_USERDATA 就緒後才發布 hwnd，並同步檢查是否已要求停止
            let should_run = if let Ok(mut g) = lock.lock() {
                if g.stop_requested {
                    false
                } else {
                    g.hwnd = hwnd as isize;
                    cvar.notify_all();
                    true
                }
            } else {
                false
            };

            if should_run {
                let mut msg: MSG = mem::zeroed();
                while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            } else {
                DestroyWindow(hwnd);
            }

            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            Shell_NotifyIconW(NIM_DELETE, &ctx.nid);
            if !icon.is_null() {
                DestroyIcon(icon);
            }
            mark_exited();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tray_service_immediate_stop_does_not_deadlock() {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let noop: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
            for _ in 0..5 {
                let mut svc = TrayService::start(TrayState::default(), Arc::clone(&noop));
                svc.stop();
            }
            let _ = tx.send(());
        });
        assert!(
            rx.recv_timeout(std::time::Duration::from_secs(2)).is_ok(),
            "TrayService::stop deadlocked on immediate start/stop"
        );
    }
}
