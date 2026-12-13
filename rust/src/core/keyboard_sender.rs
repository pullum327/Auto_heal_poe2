//! 原生 Win32 SendInput 硬體掃描碼按鍵模擬（相容 POE2 DirectInput）。

pub fn normalize_key_name(key: &str) -> String {
    if key == " " {
        return "space".to_string();
    }
    let k = key.trim().to_ascii_lowercase();
    match k.as_str() {
        "return" => "enter".to_string(),
        "escape" => "esc".to_string(),
        other => other.to_string(),
    }
}

/// 將標準化鍵名對應為 Windows Virtual-Key code。
pub fn key_name_to_vk(key: &str) -> Option<u16> {
    let norm = normalize_key_name(key);
    if norm.len() == 1 {
        let ch = norm.as_bytes()[0];
        if ch.is_ascii_digit() {
            return Some(ch as u16); // '0'..='9' == 0x30..=0x39
        }
        if ch.is_ascii_lowercase() {
            return Some(ch.to_ascii_uppercase() as u16); // 'A'..='Z' == 0x41..=0x5A
        }
    }
    match norm.as_str() {
        "f1" => Some(0x70),
        "f2" => Some(0x71),
        "f3" => Some(0x72),
        "f4" => Some(0x73),
        "f5" => Some(0x74),
        "f6" => Some(0x75),
        "f7" => Some(0x76),
        "f8" => Some(0x77),
        "f9" => Some(0x78),
        "f10" => Some(0x79),
        "f11" => Some(0x7A),
        "f12" => Some(0x7B),
        "space" => Some(0x20),
        "tab" => Some(0x09),
        "enter" => Some(0x0D),
        "esc" => Some(0x1B),
        "`" | "~" => Some(0xC0),
        "-" | "_" => Some(0xBD),
        "=" | "+" => Some(0xBB),
        "[" => Some(0xDB),
        "]" => Some(0xDD),
        ";" => Some(0xBA),
        "'" => Some(0xDE),
        "," => Some(0xBC),
        "." => Some(0xBE),
        "/" => Some(0xBF),
        _ => None,
    }
}

#[cfg(windows)]
pub fn press_key(key: &str) -> bool {
    use std::mem;
    use std::thread;
    use std::time::Duration;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
        KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC,
    };

    let Some(vk) = key_name_to_vk(key) else {
        log::warn!("不支援的按鍵名稱: {:?}", key);
        return false;
    };

    unsafe {
        let scan = MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16;
        let (use_vk, use_scan, base_flags) = if scan != 0 {
            (0u16, scan, KEYEVENTF_SCANCODE)
        } else {
            (vk, 0u16, 0u32)
        };

        let down = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: use_vk,
                    wScan: use_scan,
                    dwFlags: base_flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let up = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: use_vk,
                    wScan: use_scan,
                    dwFlags: base_flags | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };

        let size = mem::size_of::<INPUT>() as i32;
        let sent_down = SendInput(1, &down, size);
        thread::sleep(Duration::from_millis(18));
        let sent_up = SendInput(1, &up, size);
        sent_down == 1 && sent_up == 1
    }
}

#[cfg(not(windows))]
pub fn press_key(key: &str) -> bool {
    key_name_to_vk(key).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_and_vk_mapping() {
        assert_eq!(normalize_key_name(" "), "space");
        assert_eq!(normalize_key_name(" Return "), "enter");
        assert_eq!(normalize_key_name("Escape"), "esc");
        assert_eq!(key_name_to_vk("1"), Some(0x31));
        assert_eq!(key_name_to_vk("q"), Some(0x51));
        assert_eq!(key_name_to_vk("f6"), Some(0x75));
        assert_eq!(key_name_to_vk(" "), Some(0x20));
        assert_eq!(key_name_to_vk(""), None);
    }
}
