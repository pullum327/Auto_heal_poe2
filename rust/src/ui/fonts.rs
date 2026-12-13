//! 載入 Windows 系統繁體中文字型（微軟正黑體 + Segoe UI Symbol），避免打包內嵌大字型檔。

use egui::{Context, FontData, FontDefinitions, FontFamily};
use std::fs;
use std::sync::Arc;

pub fn configure_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    let candidates: &[(&str, &str)] = &[
        ("msjh", r"C:\Windows\Fonts\msjh.ttc"),
        ("msjh_ttf", r"C:\Windows\Fonts\msjh.ttf"),
        ("segoe_sym", r"C:\Windows\Fonts\seguisym.ttf"),
        ("noto_cjk", "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
    ];

    let mut loaded_names: Vec<String> = Vec::new();
    for &(name, path) in candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert(name.to_string(), Arc::new(FontData::from_owned(bytes)));
            loaded_names.push(name.to_string());
            if name == "msjh" || name == "msjh_ttf" {
                // 已載入微軟正黑體後僅再補符號字型
                continue;
            }
        }
    }

    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
        // 優先插入中文字型，其次符號字型
        for name in loaded_names.iter().rev() {
            prop.insert(0, name.clone());
        }
    }
    if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
        for name in &loaded_names {
            mono.push(name.clone());
        }
    }

    ctx.set_fonts(fonts);
}
