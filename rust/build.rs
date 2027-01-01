//! 將 `assets/app.ico` 轉為 Windows `.res` 資源並連結進 exe（不依賴 rc.exe / windres，離線可建置）。

use std::env;
use std::fs;
use std::path::PathBuf;

fn push_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn align4(buf: &mut Vec<u8>) {
    while buf.len() % 4 != 0 {
        buf.push(0);
    }
}

/// 寫入一筆以數字 ID 命名的資源（RESOURCEHEADER + 資料，DWORD 對齊）。
fn push_resource(buf: &mut Vec<u8>, res_type: u16, name_id: u16, flags: u16, data: &[u8]) {
    push_u32(buf, data.len() as u32); // DataSize
    push_u32(buf, 32); // HeaderSize
    push_u16(buf, 0xFFFF);
    push_u16(buf, res_type);
    push_u16(buf, 0xFFFF);
    push_u16(buf, name_id);
    push_u32(buf, 0); // DataVersion
    push_u16(buf, flags); // MemoryFlags
    push_u16(buf, 0x0409); // LanguageId (en-US)
    push_u32(buf, 0); // Version
    push_u32(buf, 0); // Characteristics
    buf.extend_from_slice(data);
    align4(buf);
}

fn build_res_from_ico(ico: &[u8]) -> Option<Vec<u8>> {
    let rd16 = |o: usize| -> Option<u16> { Some(u16::from_le_bytes(ico.get(o..o + 2)?.try_into().ok()?)) };
    let rd32 = |o: usize| -> Option<u32> { Some(u32::from_le_bytes(ico.get(o..o + 4)?.try_into().ok()?)) };

    if rd16(0)? != 0 || rd16(2)? != 1 {
        return None;
    }
    let count = rd16(4)? as usize;

    let mut res = Vec::new();
    // 空白起始資源（.res 檔格式必要）
    push_resource(&mut res, 0, 0, 0, &[]);

    let mut group = Vec::new();
    push_u16(&mut group, 0);
    push_u16(&mut group, 1);
    push_u16(&mut group, count as u16);

    for i in 0..count {
        let e = 6 + i * 16;
        let entry = ico.get(e..e + 16)?;
        let size = rd32(e + 8)? as usize;
        let offset = rd32(e + 12)? as usize;
        let data = ico.get(offset..offset + size)?;
        let icon_id = (i + 1) as u16;

        // RT_ICON = 3，MOVEABLE | DISCARDABLE
        push_resource(&mut res, 3, icon_id, 0x1010, data);

        group.extend_from_slice(&entry[0..12]); // width, height, colors, reserved, planes, bitcount, bytes
        push_u16(&mut group, icon_id);
    }

    // RT_GROUP_ICON = 14，ID 1（程式內以 MAKEINTRESOURCE(1) 載入系統列圖示）
    push_resource(&mut res, 14, 1, 0x1030, &group);
    Some(res)
}

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico_path = manifest_dir.join("assets").join("app.ico");
    let Ok(ico) = fs::read(&ico_path) else {
        println!("cargo:warning=找不到 assets/app.ico，略過 exe 圖示嵌入");
        return;
    };
    let Some(res) = build_res_from_ico(&ico) else {
        println!("cargo:warning=assets/app.ico 格式無效，略過 exe 圖示嵌入");
        return;
    };

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let res_path = out_dir.join("app_icon.res");
    fs::write(&res_path, res).expect("寫入 app_icon.res 失敗");

    // lld（COFF / MinGW 驅動）與 MSVC link.exe 皆可直接將 .res 當輸入檔連結
    println!("cargo:rustc-link-arg-bins={}", res_path.display());
}
