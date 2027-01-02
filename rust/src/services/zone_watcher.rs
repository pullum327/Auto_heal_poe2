//! 透過追蹤 POE2 `logs\Client.txt` 即時判斷：
//! 1. 角色所在區域（藏身處／城鎮／選角畫面／戰鬥地圖）
//! 2. `[LOADING SCREEN]` 精準讀圖狀態（避免換圖黑屏誤觸發）
//! 3. 本張圖累計刷圖計時（同張圖回城暫停、重進續計，不含讀圖與藏身處時間）與今日刷圖數（依 `(area_id, seed)` 去重）。
//!
//! 不讀取任何遊戲記憶體；啟動時僅從尾端反讀最後 8 MB，之後以 byte offset 增量讀取。

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::core::window_focus::find_game_exe_path;

/// 啟動時從檔案尾端往前讀取的最大位元組數（涵蓋當日大量刷圖紀錄且 SSD 耗時 < 10ms）。
const INITIAL_TAIL_BYTES: u64 = 8 * 1024 * 1024;
/// 尚未找到 `Client.txt` 時的重新探索間隔。
const REDISCOVER_INTERVAL: Duration = Duration::from_secs(2);
/// 若某個特殊區域未輸出 `[LOADING SCREEN]`，超過此秒數自動解除載入鎖定，避免永久停擺。
const LOADING_FAILSAFE_TIMEOUT: Duration = Duration::from_secs(15);

pub type LocalDate = [u16; 3]; // [year, month, day]

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ZoneKind {
    #[default]
    Unknown,
    Combat,
    Hideout,
    Town,
    Menu,
}

impl ZoneKind {
    pub const fn is_combat(self) -> bool {
        matches!(self, ZoneKind::Combat)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ZoneState {
    pub kind: ZoneKind,
    pub area_id: Option<String>,
    pub display_name: Option<String>,
    pub log_path: Option<PathBuf>,
    /// 正在過場讀圖中（收到 `Generating level` 直到收到 `[LOADING SCREEN]`）。
    pub is_loading: bool,
    /// 本張（或上一張）戰鬥地圖的累計刷圖秒數。
    pub current_map_elapsed_secs: Option<u64>,
    /// 今日進入的不重複戰鬥地圖張數（以 `(area_id, seed)` 去重）。
    pub today_map_count: u32,
}

impl ZoneState {
    /// 取得最適合顯示於 UI 提示的區域名稱。
    pub fn friendly_name(&self) -> String {
        if let Some(name) = &self.display_name {
            if !name.is_empty() {
                return name.clone();
            }
        }
        if let Some(id) = &self.area_id {
            if !id.is_empty() {
                return id.clone();
            }
        }
        match self.kind {
            ZoneKind::Combat => "戰鬥地圖".to_string(),
            ZoneKind::Hideout => "藏身處".to_string(),
            ZoneKind::Town => "城鎮".to_string(),
            ZoneKind::Menu => "選角／登入畫面".to_string(),
            ZoneKind::Unknown => "未知區域".to_string(),
        }
    }
}

/// 將秒數格式化為 `MM:SS`（超過一小時則 `H:MM:SS`）。
pub fn format_duration_mmss(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

#[cfg(windows)]
fn current_local_date_and_secs() -> (LocalDate, u32) {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(lp_system_time: *mut SystemTime);
    }

    let mut st = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe {
        GetLocalTime(&mut st);
    }
    let secs = (st.hour as u32) * 3600 + (st.minute as u32) * 60 + (st.second as u32);
    ([st.year, st.month, st.day], secs)
}

#[cfg(not(windows))]
fn current_local_date_and_secs() -> (LocalDate, u32) {
    ([1970, 1, 1], 0)
}

/// 解析日誌行開頭的 `YYYY/MM/DD HH:MM:SS`，回傳 `(日期, 當日秒數)`。
pub fn parse_log_timestamp(line: &str) -> Option<(LocalDate, u32)> {
    let bytes = line.as_bytes();
    if bytes.len() < 19 || bytes[4] != b'/' || bytes[7] != b'/' || bytes[10] != b' ' {
        return None;
    }
    if bytes[13] != b':' || bytes[16] != b':' {
        return None;
    }
    let year: u16 = line[0..4].parse().ok()?;
    let month: u16 = line[5..7].parse().ok()?;
    let day: u16 = line[8..10].parse().ok()?;
    let hour: u32 = line[11..13].parse().ok()?;
    let min: u32 = line[14..16].parse().ok()?;
    let sec: u32 = line[17..19].parse().ok()?;
    if month == 0 || month > 12 || day == 0 || day > 31 || hour > 23 || min > 59 || sec > 59 {
        return None;
    }
    Some(([year, month, day], hour * 3600 + min * 60 + sec))
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ZoneEvent {
    AreaGenerated {
        area_id: String,
        seed: String,
        timestamp: Option<(LocalDate, u32)>,
    },
    LoadingFinished {
        scene_name: Option<String>,
        timestamp: Option<(LocalDate, u32)>,
    },
    SceneSource(String),
    EnteredLocalizedHideout(String),
}

/// 依 POE2 內部 Area ID 判斷區域類型（跨語系通用）：
/// - `Hideout*` / `GuildHideout*` -> `Hideout`（注意 `MapHideout*` 為可攻佔戰鬥地圖，屬於 `Combat`）
/// - `*_town` / `*_hub` -> `Town`（注意 `Delirium_Act1Town` 為戰鬥場景，不以 `_town` 結尾，屬於 `Combat`）
/// - 其餘非空 Area ID -> `Combat`（涵蓋 `Map*`、劇情野外、`Abyss_Boss*`、`Expedition*`、`Conquerors_*`、`Ritual*` 等）
pub fn classify_area_id(area_id: &str) -> ZoneKind {
    let lower = area_id.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return ZoneKind::Unknown;
    }
    if lower.starts_with("hideout") || lower.starts_with("guildhideout") {
        return ZoneKind::Hideout;
    }
    if lower.ends_with("_town") || lower.ends_with("_hub") {
        return ZoneKind::Town;
    }
    ZoneKind::Combat
}

fn parse_client_log_line(line: &str) -> Option<ZoneEvent> {
    let timestamp = parse_log_timestamp(line);

    // 1. 最可靠且跨語系的引擎區域生成行：
    //    `... [DEBUG Client 21696] Generating level 80 area "MapIceCave" with seed 3111487056`
    if let Some(pos) = line.find("Generating level ") {
        let rest = &line[pos..];
        if let Some(area_pos) = rest.find(" area \"") {
            let after_quote = &rest[area_pos + 7..];
            if let Some(end_quote) = after_quote.find('"') {
                let area_id = after_quote[..end_quote].trim();
                if !area_id.is_empty() {
                    let seed = after_quote[end_quote + 1..]
                        .find("with seed ")
                        .map(|sp| {
                            after_quote[end_quote + 1 + sp + "with seed ".len()..]
                                .split_whitespace()
                                .next()
                                .unwrap_or("")
                                .trim()
                                .to_string()
                        })
                        .unwrap_or_default();
                    return Some(ZoneEvent::AreaGenerated {
                        area_id: area_id.to_string(),
                        seed,
                        timestamp,
                    });
                }
            }
        }
    }

    // 2. 過場載入完成行：
    //    `... [INFO Client 9616] [LOADING SCREEN] (寒冰洞穴) Duration = 1.42718 seconds`
    if let Some(pos) = line.find("[LOADING SCREEN]") {
        let after = &line[pos + "[LOADING SCREEN]".len()..];
        if after.contains("Duration") {
            let scene_name = after.find('(').and_then(|l| {
                let tail = &after[l + 1..];
                tail.find(')').map(|r| tail[..r].trim().to_string())
            }).filter(|s| !s.is_empty());
            return Some(ZoneEvent::LoadingFinished {
                scene_name,
                timestamp,
            });
        }
    }

    // 3. 場景切換與本地化區域名稱行：
    //    `... [INFO Client 5760] [SCENE] Set Source [寒冰洞穴]`
    //    `... [INFO Client 5760] [SCENE] Set Source [(unknown)]`
    if let Some(pos) = line.find("[SCENE] Set Source [") {
        let after = &line[pos + "[SCENE] Set Source [".len()..];
        if let Some(end) = after.rfind(']') {
            let scene = after[..end].trim();
            if !scene.is_empty() {
                return Some(ZoneEvent::SceneSource(scene.to_string()));
            }
        }
    }

    // 4. 本地化進入藏身處提示（嚴格比對前綴，排除其他玩家加入的 `: Player 進入了此區域。`）
    if let Some(pos) = line.find("] : ") {
        let msg = line[pos + 4..].trim();
        if let Some(rest) = msg.strip_prefix("你已進入") {
            let cleaned = rest.trim().trim_end_matches(['。', '.']);
            if cleaned.contains("藏身處") {
                return Some(ZoneEvent::EnteredLocalizedHideout(cleaned.to_string()));
            }
        } else if let Some(rest) = msg.strip_prefix("You have entered ") {
            let cleaned = rest.trim().trim_end_matches('.');
            if cleaned.to_ascii_lowercase().contains("hideout") {
                return Some(ZoneEvent::EnteredLocalizedHideout(cleaned.to_string()));
            }
        }
    }

    None
}

/// 嘗試將使用者輸入或候選路徑解析成實際存在的 `Client.txt`。
fn resolve_candidate_log(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    if path.is_dir() {
        for sub in ["logs\\Client.txt", "logs/Client.txt", "Client.txt"] {
            let p = path.join(sub);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// 自動尋找本機 POE2 的 `logs\Client.txt`（優先使用者設定 -> 執行中 POE2 程序目錄 -> 常見安裝與 Steam 路徑）。
pub fn discover_client_log_path(custom_path: &str) -> Option<PathBuf> {
    let trimmed = custom_path.trim();
    if !trimmed.is_empty() {
        if let Some(found) = resolve_candidate_log(Path::new(trimmed)) {
            return Some(found);
        }
    }

    // 1. 優先由執行中的 POE2 視窗程序反推 `logs\Client.txt`（自動支援任何自訂資料夾如 `Path of Exile 2 - poe2_production`）
    if let Some(exe_path) = find_game_exe_path() {
        if let Some(parent) = exe_path.parent() {
            if let Some(found) = resolve_candidate_log(parent) {
                return Some(found);
            }
        }
    }

    // 2. 掃描常見磁碟機安裝目錄與 Steam 程式庫
    let mut roots: Vec<PathBuf> = Vec::new();
    for drive in ['C', 'D', 'E', 'F', 'G'] {
        let root = PathBuf::from(format!("{drive}:\\"));
        if !root.exists() {
            continue;
        }
        // GGG 獨立版常見目錄（含 `Path of Exile 2 - poe2_production` 等變體）
        for ggg_dir in [
            root.join("Program Files (x86)\\Grinding Gear Games"),
            root.join("Program Files\\Grinding Gear Games"),
            root.join("Grinding Gear Games"),
        ] {
            if let Ok(entries) = fs::read_dir(&ggg_dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    if name.starts_with("path of exile 2") {
                        roots.push(entry.path());
                    }
                }
            }
        }

        // Steam 常見路徑
        for rel in [
            "Program Files (x86)\\Steam\\steamapps\\common\\Path of Exile 2",
            "SteamLibrary\\steamapps\\common\\Path of Exile 2",
            "Steam\\steamapps\\common\\Path of Exile 2",
            "Games\\Path of Exile 2",
            "Path of Exile 2",
        ] {
            roots.push(root.join(rel));
        }
    }

    // 解析 Steam libraryfolders.vdf 尋找自訂磁碟機的 SteamLibrary
    let vdf_path = Path::new(r"C:\Program Files (x86)\Steam\steamapps\libraryfolders.vdf");
    if let Ok(vdf_text) = fs::read_to_string(vdf_path) {
        for line in vdf_text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("\"path\"") {
                let parts: Vec<&str> = trimmed.split('"').collect();
                if parts.len() >= 4 {
                    let lib = parts[3].replace("\\\\", "\\");
                    roots.push(
                        PathBuf::from(lib)
                            .join("steamapps")
                            .join("common")
                            .join("Path of Exile 2"),
                    );
                }
            }
        }
    }

    // 若有多個候選檔，挑最近修改的一份
    let mut best: Option<(PathBuf, std::time::SystemTime)> = None;
    for dir in roots {
        if let Some(p) = resolve_candidate_log(&dir) {
            let mtime = fs::metadata(&p)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            if best.as_ref().map_or(true, |(_, bt)| mtime > *bt) {
                best = Some((p, mtime));
            }
        }
    }
    best.map(|(p, _)| p)
}

pub struct ZoneWatcher {
    state: ZoneState,
    offset: u64,
    initialized: bool,
    awaiting_scene_name: bool,
    last_custom_path: String,
    last_discover_attempt: Option<Instant>,
    loading_started_at: Option<Instant>,
    today_date: LocalDate,
    today_seen_maps: HashSet<(String, String)>,
    map_accumulated: HashMap<(String, String), Duration>,
    active_map_key: Option<(String, String)>,
    active_map_segment_start: Option<Instant>,
    replay_segment_start_ts: Option<(LocalDate, u32)>,
    last_map_elapsed_secs: Option<u64>,
    read_buf: Vec<u8>,
}

impl ZoneWatcher {
    pub fn new() -> Self {
        let (today_date, _) = current_local_date_and_secs();
        Self {
            state: ZoneState::default(),
            offset: 0,
            initialized: false,
            awaiting_scene_name: false,
            last_custom_path: String::new(),
            last_discover_attempt: None,
            loading_started_at: None,
            today_date,
            today_seen_maps: HashSet::new(),
            map_accumulated: HashMap::new(),
            active_map_key: None,
            active_map_segment_start: None,
            replay_segment_start_ts: None,
            last_map_elapsed_secs: None,
            read_buf: Vec::new(),
        }
    }

    #[cfg(test)]
    pub fn with_log_path_and_date(path: PathBuf, date: LocalDate) -> Self {
        let mut w = Self::new();
        w.state.log_path = Some(path);
        w.today_date = date;
        w
    }

    #[cfg(test)]
    pub fn set_today_date_for_test(&mut self, date: LocalDate) {
        self.today_date = date;
    }

    #[cfg(test)]
    pub fn state(&self) -> &ZoneState {
        &self.state
    }

    fn flush_active_live_segment(&mut self) {
        if let (Some(key), Some(start)) = (
            self.active_map_key.as_ref(),
            self.active_map_segment_start.take(),
        ) {
            let entry = self
                .map_accumulated
                .entry(key.clone())
                .or_insert(Duration::ZERO);
            *entry += start.elapsed();
            self.last_map_elapsed_secs = Some(entry.as_secs());
        }
    }

    fn flush_replay_segment(&mut self, end_ts: Option<(LocalDate, u32)>) {
        if let (Some(key), Some((sd, ss)), Some((ed, es))) = (
            self.active_map_key.as_ref(),
            self.replay_segment_start_ts.take(),
            end_ts,
        ) {
            if sd == ed && es >= ss {
                let delta = (es - ss) as u64;
                // 避免異常跨長時段（例如掛機斷線）污染單張圖時間
                if delta <= 7200 {
                    let entry = self
                        .map_accumulated
                        .entry(key.clone())
                        .or_insert(Duration::ZERO);
                    *entry += Duration::from_secs(delta);
                    self.last_map_elapsed_secs = Some(entry.as_secs());
                }
            }
        }
    }

    fn sync_stats_to_state(&mut self) {
        self.state.today_map_count = self.today_seen_maps.len() as u32;
        if let Some(key) = &self.active_map_key {
            let base = self
                .map_accumulated
                .get(key)
                .copied()
                .unwrap_or(Duration::ZERO);
            let live = self
                .active_map_segment_start
                .map(|s| s.elapsed())
                .unwrap_or(Duration::ZERO);
            let total = (base + live).as_secs();
            self.last_map_elapsed_secs = Some(total);
            self.state.current_map_elapsed_secs = Some(total);
        } else {
            self.state.current_map_elapsed_secs = self.last_map_elapsed_secs;
        }
    }

    fn apply_line(&mut self, line: &str, is_replay: bool) {
        let Some(ev) = parse_client_log_line(line) else {
            return;
        };
        match ev {
            ZoneEvent::AreaGenerated {
                area_id,
                seed,
                timestamp,
            } => {
                // 先結算前一張戰鬥圖的這一段時間
                if is_replay {
                    self.flush_replay_segment(timestamp);
                } else {
                    self.flush_active_live_segment();
                }

                let kind = classify_area_id(&area_id);
                self.state.kind = kind;
                self.state.area_id = Some(area_id.clone());
                self.state.display_name = None;
                self.awaiting_scene_name = true;

                // 收到 Generating level -> 立刻進入讀圖防呆狀態
                self.state.is_loading = true;
                self.loading_started_at = if is_replay {
                    None
                } else {
                    Some(Instant::now())
                };

                if kind.is_combat() {
                    let key = (area_id, seed);
                    let is_today = timestamp
                        .map(|(d, _)| d == self.today_date)
                        .unwrap_or(!is_replay);
                    if is_today {
                        self.today_seen_maps.insert(key.clone());
                    }
                    self.active_map_key = Some(key.clone());
                    self.active_map_segment_start = None;
                    // 若歷史記錄中尚未收到 LOADING SCREEN，暫以生成時間作為回放起點
                    self.replay_segment_start_ts = if is_replay { timestamp } else { None };
                    let acc = self
                        .map_accumulated
                        .get(&key)
                        .copied()
                        .unwrap_or(Duration::ZERO)
                        .as_secs();
                    self.last_map_elapsed_secs = Some(acc);
                } else {
                    self.active_map_key = None;
                    self.active_map_segment_start = None;
                    self.replay_segment_start_ts = None;
                }
            }
            ZoneEvent::LoadingFinished {
                scene_name,
                timestamp,
            } => {
                self.state.is_loading = false;
                self.loading_started_at = None;
                if self.state.display_name.is_none() {
                    if let Some(name) = scene_name {
                        self.state.display_name = Some(name);
                        self.awaiting_scene_name = false;
                    }
                }
                if self.active_map_key.is_some() {
                    if is_replay {
                        // 以讀圖真正完成那一刻作為該段刷圖起點
                        self.replay_segment_start_ts = timestamp;
                    } else if self.active_map_segment_start.is_none() {
                        self.active_map_segment_start = Some(Instant::now());
                    }
                }
            }
            ZoneEvent::SceneSource(scene) => {
                if scene == "(unknown)" {
                    if is_replay {
                        self.flush_replay_segment(None);
                    } else {
                        self.flush_active_live_segment();
                    }
                    self.state.kind = ZoneKind::Menu;
                    self.state.area_id = None;
                    self.state.display_name = Some("選角／登入畫面".to_string());
                    self.state.is_loading = false;
                    self.loading_started_at = None;
                    self.awaiting_scene_name = false;
                    self.active_map_key = None;
                    self.active_map_segment_start = None;
                    self.replay_segment_start_ts = None;
                } else if scene != "(null)" && self.awaiting_scene_name {
                    self.state.display_name = Some(scene);
                    self.awaiting_scene_name = false;
                }
            }
            ZoneEvent::EnteredLocalizedHideout(name) => {
                if is_replay {
                    self.flush_replay_segment(None);
                } else {
                    self.flush_active_live_segment();
                }
                self.state.kind = ZoneKind::Hideout;
                if self.state.display_name.is_none() {
                    self.state.display_name = Some(name);
                }
                self.state.is_loading = false;
                self.loading_started_at = None;
                self.awaiting_scene_name = false;
                self.active_map_key = None;
                self.active_map_segment_start = None;
                self.replay_segment_start_ts = None;
            }
        }
        self.sync_stats_to_state();
    }

    fn read_from_tail(&mut self, path: &Path) {
        let Ok(mut file) = File::open(path) else {
            return;
        };
        let Ok(meta) = file.metadata() else {
            return;
        };
        let len = meta.len();
        let start = len.saturating_sub(INITIAL_TAIL_BYTES);
        if file.seek(SeekFrom::Start(start)).is_err() {
            return;
        }
        let mut buf = Vec::with_capacity((len - start) as usize);
        if file.read_to_end(&mut buf).is_err() {
            return;
        }

        // 若從檔案中間起讀，略過第一行不完整的殘片
        let slice = if start > 0 {
            match buf.iter().position(|&b| b == b'\n') {
                Some(idx) => &buf[idx + 1..],
                None => &[][..],
            }
        } else {
            &buf[..]
        };

        // 僅消耗到最後一個換行符，避免截斷正在寫入的最後一行
        let consumed_len = match slice.iter().rposition(|&b| b == b'\n') {
            Some(last_nl) => {
                let text = String::from_utf8_lossy(&slice[..=last_nl]);
                for line in text.lines() {
                    self.apply_line(line, true);
                }
                let skipped = buf.len() - slice.len();
                (skipped + last_nl + 1) as u64
            }
            None => 0,
        };

        // 啟動回放結束：不讓舊日誌殘留卡在載入中，若當下正位於戰鬥圖則接續即時跳秒
        self.state.is_loading = false;
        self.loading_started_at = None;
        if self.active_map_key.is_some() {
            let (now_date, now_secs) = current_local_date_and_secs();
            self.flush_replay_segment(Some((now_date, now_secs)));
            self.active_map_segment_start = Some(Instant::now());
        }
        self.sync_stats_to_state();

        self.offset = start + consumed_len;
        self.initialized = true;
    }

    fn read_incremental(&mut self, path: &Path) {
        let Ok(meta) = fs::metadata(path) else {
            return;
        };
        let len = meta.len();
        if len < self.offset {
            // 日誌被輪替或清空，重新從尾端讀取
            self.offset = 0;
            self.initialized = false;
            self.read_from_tail(path);
            return;
        }
        if len == self.offset {
            return;
        }

        let Ok(mut file) = File::open(path) else {
            return;
        };
        if file.seek(SeekFrom::Start(self.offset)).is_err() {
            return;
        }
        let to_read = (len - self.offset).min(INITIAL_TAIL_BYTES) as usize;
        self.read_buf.resize(to_read, 0);
        let Ok(n) = file.read(&mut self.read_buf) else {
            return;
        };
        self.read_buf.truncate(n);

        if let Some(last_nl) = self.read_buf.iter().rposition(|&b| b == b'\n') {
            let text = String::from_utf8_lossy(&self.read_buf[..=last_nl]);
            let owned = text.into_owned();
            for line in owned.lines() {
                self.apply_line(line, false);
            }
            self.offset += (last_nl + 1) as u64;
        }
    }

    /// 輪詢一次日誌並回傳最新區域與刷圖統計狀態。
    pub fn poll(&mut self, custom_path: &str) -> &ZoneState {
        // 跨午夜時自動重置今日刷圖計數（保留當前地圖）
        #[cfg(not(test))]
        {
            let (now_date, _) = current_local_date_and_secs();
            if now_date != self.today_date {
                self.today_date = now_date;
                self.today_seen_maps.clear();
                if let Some(key) = &self.active_map_key {
                    self.today_seen_maps.insert(key.clone());
                }
            }
        }

        let custom_trimmed = custom_path.trim();
        if custom_trimmed != self.last_custom_path {
            self.last_custom_path = custom_trimmed.to_string();
            self.state.log_path = None;
            self.offset = 0;
            self.initialized = false;
            self.last_discover_attempt = None;
        }

        if self.state.log_path.is_none() {
            let should_try = self
                .last_discover_attempt
                .map_or(true, |t| t.elapsed() >= REDISCOVER_INTERVAL);
            if should_try {
                self.last_discover_attempt = Some(Instant::now());
                if let Some(found) = discover_client_log_path(custom_trimmed) {
                    self.state.log_path = Some(found);
                    self.offset = 0;
                    self.initialized = false;
                }
            }
        }

        if let Some(path) = self.state.log_path.clone() {
            if !self.initialized {
                self.read_from_tail(&path);
            } else {
                self.read_incremental(&path);
            }
        }

        // 讀圖保護超時保險：超過 15 秒未收到 `[LOADING SCREEN]` 自動解鎖並恢復計時
        if self.state.is_loading {
            if let Some(t) = self.loading_started_at {
                if t.elapsed() >= LOADING_FAILSAFE_TIMEOUT {
                    self.state.is_loading = false;
                    self.loading_started_at = None;
                    if self.active_map_key.is_some() && self.active_map_segment_start.is_none() {
                        self.active_map_segment_start = Some(Instant::now());
                    }
                }
            }
        }

        self.sync_stats_to_state();
        &self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_classify_real_poe2_area_ids() {
        assert_eq!(classify_area_id("HideoutBeaconOfSalvation"), ZoneKind::Hideout);
        assert_eq!(classify_area_id("HideoutDreadnought"), ZoneKind::Hideout);
        assert_eq!(classify_area_id("GuildHideoutDivine"), ZoneKind::Hideout);

        assert_eq!(classify_area_id("G1_town"), ZoneKind::Town);
        assert_eq!(classify_area_id("G2_town"), ZoneKind::Town);
        assert_eq!(classify_area_id("G_Endgame_Town"), ZoneKind::Town);
        assert_eq!(classify_area_id("Abyss_Hub"), ZoneKind::Town);

        assert_eq!(classify_area_id("MapIceCave"), ZoneKind::Combat);
        assert_eq!(classify_area_id("MapHideoutCanal_Claimable"), ZoneKind::Combat);
        assert_eq!(classify_area_id("MapSanctuary"), ZoneKind::Combat);
        assert_eq!(classify_area_id("Delirium_Act1Town"), ZoneKind::Combat);
        assert_eq!(classify_area_id("Abyss_Boss1"), ZoneKind::Combat);
        assert_eq!(classify_area_id("ExpeditionLogBook_Atoll"), ZoneKind::Combat);
        assert_eq!(classify_area_id("Conquerors_Castle_Karui"), ZoneKind::Combat);
        assert_eq!(classify_area_id("RitualLeagueBoss"), ZoneKind::Combat);
        assert_eq!(classify_area_id("G2_5_1"), ZoneKind::Combat);
    }

    #[test]
    fn test_zone_watcher_loading_screen_guard_and_scene_sequence() {
        let mut w = ZoneWatcher::new();
        w.set_today_date_for_test([2026, 12, 30]);

        // 進入藏身處 -> Generating level 先設 is_loading = true，收到 LOADING SCREEN 後解除
        w.apply_line(
            r#"2026/12/30 20:51:23 328923796 2caa061b [DEBUG Client 21696] Generating level 65 area "HideoutBeaconOfSalvation" with seed 1"#,
            false,
        );
        assert_eq!(w.state().kind, ZoneKind::Hideout);
        assert!(w.state().is_loading);
        w.apply_line(
            "2026/12/30 20:51:24 328924062 775ae813 [INFO Client 21696] [SCENE] Set Source [藏身處：救贖烽塔]",
            false,
        );
        w.apply_line(
            "2026/12/30 20:51:25 328925000 4cba6a99 [INFO Client 21696] [LOADING SCREEN] (藏身處：救贖烽塔) Duration = 1.62 seconds",
            false,
        );
        assert!(!w.state().is_loading);
        assert_eq!(w.state().display_name.as_deref(), Some("藏身處：救贖烽塔"));

        // 開啟輿圖介面、其他玩家進入 -> 不覆蓋目前區域
        w.apply_line(
            "2026/12/30 20:55:00 329140359 3ef23181 [INFO Client 21696] : HorloSquire 進入了此區域。",
            false,
        );
        w.apply_line(
            "2026/12/30 20:58:46 329366296 775ae813 [INFO Client 21696] [SCENE] Set Source [輿圖]",
            false,
        );
        assert_eq!(w.state().kind, ZoneKind::Hideout);
        assert_eq!(w.state().display_name.as_deref(), Some("藏身處：救贖烽塔"));

        // 進入異界刷圖（寒冰洞穴）-> 載入期間 is_loading=true，完成後解除並 +1 今日刷圖數
        w.apply_line(
            r#"2026/12/30 21:05:12 329753875 2caa061b [DEBUG Client 5760] Generating level 80 area "MapIceCave" with seed 3111487056"#,
            false,
        );
        assert_eq!(w.state().kind, ZoneKind::Combat);
        assert!(w.state().is_loading);
        assert_eq!(w.state().today_map_count, 1);
        w.apply_line(
            "2026/12/30 21:05:13 329754390 775ae813 [INFO Client 5760] [SCENE] Set Source [寒冰洞穴]",
            false,
        );
        w.apply_line(
            "2026/12/30 21:05:14 329755390 4cba6a99 [INFO Client 5760] [LOADING SCREEN] (寒冰洞穴) Duration = 1.42 seconds",
            false,
        );
        assert!(!w.state().is_loading);
        assert_eq!(w.state().display_name.as_deref(), Some("寒冰洞穴"));

        // 退回登入／選角畫面
        w.apply_line(
            "2026/12/30 21:04:26 329707734 775ae813 [INFO Client 5760] [SCENE] Set Source [(unknown)]",
            false,
        );
        assert_eq!(w.state().kind, ZoneKind::Menu);
        assert!(!w.state().is_loading);
    }

    #[test]
    fn test_today_map_count_dedups_same_seed_and_accumulates_map_timer() {
        let mut w = ZoneWatcher::new();
        w.set_today_date_for_test([2026, 12, 30]);

        // 昨天的圖不計入今日刷圖數
        w.apply_line(
            r#"2026/12/29 23:50:00 1 [DEBUG Client 1] Generating level 80 area "MapCrypt" with seed 111"#,
            true,
        );
        assert_eq!(w.state().today_map_count, 0);

        // 今日第 1 張圖（MapIceCave, seed 3111）刷了 120 秒後回藏身處
        w.apply_line(
            r#"2026/12/30 20:00:00 2 [DEBUG Client 1] Generating level 80 area "MapIceCave" with seed 3111"#,
            true,
        );
        w.apply_line(
            "2026/12/30 20:00:02 3 [INFO Client 1] [LOADING SCREEN] (寒冰洞穴) Duration = 2.0 seconds",
            true,
        );
        w.apply_line(
            r#"2026/12/30 20:02:02 4 [DEBUG Client 1] Generating level 65 area "HideoutBeaconOfSalvation" with seed 1"#,
            true,
        );
        assert_eq!(w.state().today_map_count, 1);
        assert_eq!(w.state().current_map_elapsed_secs, Some(120));

        // 重進同一張圖（同 area + 同 seed 3111）再刷 65 秒 -> 不重複計張數，時間續計成 185 秒
        w.apply_line(
            r#"2026/12/30 20:05:00 5 [DEBUG Client 1] Generating level 80 area "MapIceCave" with seed 3111"#,
            true,
        );
        w.apply_line(
            "2026/12/30 20:05:01 6 [INFO Client 1] [LOADING SCREEN] (寒冰洞穴) Duration = 1.0 seconds",
            true,
        );
        w.apply_line(
            r#"2026/12/30 20:06:06 7 [DEBUG Client 1] Generating level 65 area "HideoutBeaconOfSalvation" with seed 1"#,
            true,
        );
        assert_eq!(w.state().today_map_count, 1);
        assert_eq!(w.state().current_map_elapsed_secs, Some(185));

        // 開啟今日第 2 張圖（新 seed 9999）-> 計數變 2，新圖計時從 0 開始
        w.apply_line(
            r#"2026/12/30 20:10:00 8 [DEBUG Client 1] Generating level 80 area "MapIceCave" with seed 9999"#,
            true,
        );
        assert_eq!(w.state().today_map_count, 2);
        assert_eq!(w.state().current_map_elapsed_secs, Some(0));
        assert_eq!(format_duration_mmss(185), "03:05");
        assert_eq!(format_duration_mmss(3665), "1:01:05");
    }

    #[test]
    fn test_zone_watcher_incremental_tail_and_partial_lines() {
        let path = std::env::temp_dir().join(format!(
            "poe2_zone_watcher_test_{}.txt",
            std::process::id()
        ));
        let _ = fs::remove_file(&path);

        fs::write(
            &path,
            concat!(
                "2026/12/30 21:04:51 1 [DEBUG Client 1] Generating level 65 area \"HideoutBeaconOfSalvation\" with seed 1\n",
                "2026/12/30 21:04:52 2 [INFO Client 1] [SCENE] Set Source [藏身處：救贖烽塔]\n",
                "2026/12/30 21:04:53 3 [INFO Client 1] [LOADING SCREEN] (藏身處：救贖烽塔) Duration = 1.5 seconds\n"
            ),
        )
        .unwrap();

        let mut w = ZoneWatcher::with_log_path_and_date(path.clone(), [2026, 12, 30]);
        let st1 = w.poll("").clone();
        assert_eq!(st1.kind, ZoneKind::Hideout);
        assert!(!st1.is_loading);
        assert_eq!(st1.display_name.as_deref(), Some("藏身處：救贖烽塔"));

        // 先寫入半行（無換行符）-> 應保持原狀態不遺失資料
        {
            let mut f = fs::OpenOptions::new().append(true).open(&path).unwrap();
            f.write_all(b"2026/12/30 21:05:12 4 [DEBUG Client 1] Generating level 80 area ")
                .unwrap();
        }
        assert_eq!(w.poll("").kind, ZoneKind::Hideout);

        // 補齊後半行（尚未收到 LOADING SCREEN -> is_loading=true）
        {
            let mut f = fs::OpenOptions::new().append(true).open(&path).unwrap();
            f.write_all(
                "\"MapIceCave\" with seed 3111487056\n2026/12/30 21:05:13 5 [INFO Client 1] [SCENE] Set Source [寒冰洞穴]\n"
                    .as_bytes(),
            )
            .unwrap();
        }
        let st2 = w.poll("").clone();
        assert_eq!(st2.kind, ZoneKind::Combat);
        assert!(st2.is_loading);
        assert_eq!(st2.today_map_count, 1);

        // 寫入 LOADING SCREEN -> is_loading=false
        {
            let mut f = fs::OpenOptions::new().append(true).open(&path).unwrap();
            f.write_all(
                "2026/12/30 21:05:14 6 [INFO Client 1] [LOADING SCREEN] (寒冰洞穴) Duration = 1.4 seconds\n"
                    .as_bytes(),
            )
            .unwrap();
        }
        let st3 = w.poll("").clone();
        assert_eq!(st3.kind, ZoneKind::Combat);
        assert!(!st3.is_loading);
        assert_eq!(st3.display_name.as_deref(), Some("寒冰洞穴"));

        let _ = fs::remove_file(&path);
    }
}
