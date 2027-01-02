//! 1.0 碑牌／地圖倉庫搜尋正則預設（對應 DevilCat 碑牌正則頁的可複製字串）。

/// 單一可複製正則預設。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabletRegexPreset {
    pub id: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub short_label: &'static str,
    pub regex: &'static str,
}

pub const DEFAULT_TABLET_REGEX_PRESET: &str = "overseer";

/// 與 https://devilcatpoe.com/leagues/tablet-regex-1-0 各「複製」按鈕內容一致。
pub const TABLET_REGEX_PRESETS: &[TabletRegexPreset] = &[
    TabletRegexPreset {
        id: "map_invoice",
        group: "洗地圖對發票",
        label: "有價地圖（先貼這串）",
        short_label: "洗圖·有價",
        regex: r#""^(物品稀有度|怪物稀有度)[^\d\n-]*[+]?([6-9]\d|\d{3,})%$|^(怪物效能|怪群大小)[^\d\n-]*[+]?([5-9]\d|\d{3,})%$|^換界石掉落機率[^\d\n-]*[+]?(1[5-9]\d|[2-9]\d\d)%$""#,
    },
    TabletRegexPreset {
        id: "map_triple",
        group: "洗地圖對發票",
        label: "三詞組合",
        short_label: "洗圖·三詞",
        regex: r#""^物品稀有度[^\d\n-]*[+]?([4-9]\d|\d{3,})%$" "^怪物稀有度[^\d\n-]*[+]?([4-9]\d|\d{3,})%$" "^怪物效能[^\d\n-]*[+]?([2-9]\d|\d{3,})%$""#,
    },
    TabletRegexPreset {
        id: "overseer",
        group: "總督碑牌",
        label: "總督碑牌",
        short_label: "總督",
        regex: "效用|變動詞|奇額|外盜|物品數量",
    },
    TabletRegexPreset {
        id: "irradiated",
        group: "輻照碑牌",
        label: "輻照碑牌",
        short_label: "輻照",
        regex: "效用|變動詞|奇額|外盜",
    },
    TabletRegexPreset {
        id: "expedition",
        group: "探險碑牌",
        label: "探險碑牌",
        short_label: "探險",
        regex: r#""效用|變動詞|遺物擁有|個維里""#,
    },
    TabletRegexPreset {
        id: "expedition_verisium",
        group: "探險碑牌",
        label: "維里西姆（沒亮就點金）",
        short_label: "探險·維里",
        regex: r#""個維里""#,
    },
    TabletRegexPreset {
        id: "temple",
        group: "神廟碑牌",
        label: "神廟碑牌",
        short_label: "神廟",
        regex: "水晶|機率|效用|變動詞|奇額|外盜",
    },
    TabletRegexPreset {
        id: "abyss",
        group: "深淵碑牌",
        label: "深淵碑牌",
        short_label: "深淵",
        regex: "效用|變動詞|奇額|外盜|無盡深淵|褻瀆通貨|已關閉|深淵詞|道深淵|額外稀有怪",
    },
    TabletRegexPreset {
        id: "breach",
        group: "裂痕碑牌",
        label: "裂痕碑牌",
        short_label: "裂痕",
        regex: "效用|變動詞|奇額|外盜|穩定|胎贈|之血|金幣",
    },
    TabletRegexPreset {
        id: "ritual",
        group: "祭祀碑牌",
        label: "祭祀碑牌",
        short_label: "祭祀",
        regex: "額外變動|傳奇怪物|額外重骰|預兆",
    },
    TabletRegexPreset {
        id: "delirium",
        group: "譫妄碑牌",
        label: "譫妄碑牌",
        short_label: "譫妄",
        regex: "效用|變動詞|奇額|生成傳奇|破碎|斷片|召喚|程度",
    },
    TabletRegexPreset {
        id: "map_t14",
        group: "地圖通用正則",
        label: "階級 14",
        short_label: "T14",
        regex: r#""階級 14""#,
    },
    TabletRegexPreset {
        id: "map_iir",
        group: "地圖通用正則",
        label: "物品稀有度",
        short_label: "物品稀有",
        regex: "物品稀有度.*([4-9][0-9]|[1-9][0-9]{2})",
    },
    TabletRegexPreset {
        id: "map_pack",
        group: "地圖通用正則",
        label: "怪物效能",
        short_label: "怪物效能",
        regex: "怪物效能.*([3-9][0-9]|[1-9][0-9]{2})",
    },
    TabletRegexPreset {
        id: "map_waystone",
        group: "地圖通用正則",
        label: "換界石掉落",
        short_label: "換界石",
        regex: "換界石掉落.*(1[2-9][0-9])",
    },
];

pub fn tablet_regex_preset(id: &str) -> Option<&'static TabletRegexPreset> {
    TABLET_REGEX_PRESETS.iter().find(|p| p.id == id)
}

pub fn resolve_tablet_regex_preset(id: &str) -> &'static TabletRegexPreset {
    tablet_regex_preset(id).unwrap_or_else(|| {
        tablet_regex_preset(DEFAULT_TABLET_REGEX_PRESET).expect("default tablet regex preset")
    })
}

pub fn sanitize_tablet_regex_preset(id: &str) -> String {
    resolve_tablet_regex_preset(id).id.to_string()
}

/// Mini HUD 晶片格分組：洗圖／碑牌／地圖。
pub fn tablet_regex_picker_section(preset: &TabletRegexPreset) -> &'static str {
    match preset.id {
        "map_invoice" | "map_triple" => "洗圖",
        "map_t14" | "map_iir" | "map_pack" | "map_waystone" => "地圖",
        _ => "碑牌",
    }
}

/// Mini HUD 晶片上的最短標籤。
pub fn tablet_regex_chip_label(preset: &TabletRegexPreset) -> &'static str {
    match preset.id {
        "map_invoice" => "有價",
        "map_triple" => "三詞",
        "expedition_verisium" => "維里",
        "map_iir" => "物稀",
        "map_pack" => "效能",
        "map_waystone" => "換界",
        _ => preset.short_label,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_has_unique_ids_and_non_empty_regex() {
        assert_eq!(TABLET_REGEX_PRESETS.len(), 15);
        let mut ids = HashSet::new();
        for preset in TABLET_REGEX_PRESETS {
            assert!(ids.insert(preset.id), "duplicate id {}", preset.id);
            assert!(!preset.regex.is_empty());
            assert!(!preset.label.is_empty());
            assert!(!preset.short_label.is_empty());
        }
        assert!(tablet_regex_preset(DEFAULT_TABLET_REGEX_PRESET).is_some());
    }

    #[test]
    fn picker_sections_and_chip_labels_are_compact() {
        let mut chips = HashSet::new();
        for preset in TABLET_REGEX_PRESETS {
            let section = tablet_regex_picker_section(preset);
            assert!(matches!(section, "洗圖" | "碑牌" | "地圖"));
            let chip = tablet_regex_chip_label(preset);
            assert!(!chip.is_empty());
            assert!(chip.chars().count() <= 3, "chip too long: {chip}");
            assert!(chips.insert(chip), "duplicate chip {chip}");
        }
        assert_eq!(tablet_regex_picker_section(resolve_tablet_regex_preset("overseer")), "碑牌");
        assert_eq!(tablet_regex_chip_label(resolve_tablet_regex_preset("map_pack")), "效能");
    }

    #[test]
    fn resolve_and_sanitize_are_total_and_idempotent() {
        for preset in TABLET_REGEX_PRESETS {
            assert_eq!(resolve_tablet_regex_preset(preset.id).id, preset.id);
            assert_eq!(sanitize_tablet_regex_preset(preset.id), preset.id);
            assert_eq!(
                sanitize_tablet_regex_preset(&sanitize_tablet_regex_preset(preset.id)),
                preset.id
            );
            assert_eq!(
                resolve_tablet_regex_preset(preset.id).regex,
                preset.regex
            );
        }
        for junk in ["", " ", "OVERSEER", "missing", "map_pack ", "\n"] {
            let resolved = resolve_tablet_regex_preset(junk);
            assert!(TABLET_REGEX_PRESETS.iter().any(|p| p.id == resolved.id));
            assert_eq!(sanitize_tablet_regex_preset(junk), DEFAULT_TABLET_REGEX_PRESET);
        }
    }

    #[test]
    fn unknown_preset_falls_back_to_default() {
        assert_eq!(
            sanitize_tablet_regex_preset("not-a-real-id"),
            DEFAULT_TABLET_REGEX_PRESET
        );
        assert_eq!(
            resolve_tablet_regex_preset("breach").regex,
            "效用|變動詞|奇額|外盜|穩定|胎贈|之血|金幣"
        );
        assert_eq!(
            resolve_tablet_regex_preset("map_invoice").regex,
            r#""^(物品稀有度|怪物稀有度)[^\d\n-]*[+]?([6-9]\d|\d{3,})%$|^(怪物效能|怪群大小)[^\d\n-]*[+]?([5-9]\d|\d{3,})%$|^換界石掉落機率[^\d\n-]*[+]?(1[5-9]\d|[2-9]\d\d)%$""#
        );
    }
}
