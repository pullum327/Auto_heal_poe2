# POE2 自動補血/補魔

<p align="left">
  <img src="rust/assets/icon_256.png" width="96" alt="POE2 Auto Flask 圖示" />
</p>

<p align="left">
  <img src="docs/images/hud_full.png" width="420" alt="POE2 Auto Flask 主浮層（Dark Glassmorphism HUD）" />
</p>

透過螢幕擷取分析生命球與魔力球的填充比例，低於門檻時自動按下你設定的藥水按鍵。附暗黑毛玻璃半透明浮層（Dark Glassmorphism）、精簡膠囊模式（Mini HUD）、系統列最小化與全域熱鍵。

偵測原理：優先在球體垂直窄帶內進行**逐列 RGB 色彩曲線差分偵測**（避開左上高光、外圈護盾、雕像與浮水印），並可搭配 HSV 液體/空槽回退機制；同時紀錄 POE2 遊戲視窗相對比例座標，拖動視窗或更換解析度免重校。建議**滿血/滿魔**時進行一鍵自動定位或手動校正，以記錄基準色彩曲線。

## 介面預覽

| 精簡膠囊模式（Mini HUD） | 偏好設定（Settings） |
| :---: | :---: |
| <img src="docs/images/hud_mini.png" width="300" alt="精簡膠囊模式 Mini HUD" /><br><sub>點擊右上角摺疊按鈕縮小成雙細條懸浮膠囊，支援自由拖曳與一鍵展開</sub> | <img src="docs/images/settings.png" width="320" alt="偏好設定視窗" /><br><sub>一鍵自動定位、手動聚光燈校正、獨立冷卻與發光門檻滑桿</sub> |

## 風險聲明

此工具會**自動模擬鍵盤按鍵**，可能違反 [Grinding Gear Games 使用者條款](https://www.pathofexile.com/legal) 對第三方自動化程式的限制，**帳號有被封禁風險**。本程式僅使用螢幕像素分析，不讀取遊戲記憶體，但無法保證安全。使用風險自負。

## 下載（一般使用者）

到 [GitHub Releases](https://github.com/pullum327/Auto_heal_poe2/releases) 下載：

- **Rust 單檔版（推薦，約 4.8 MB、免安裝、極低記憶體）**：直接下載 `POE2_AutoFlask.exe` 或 `POE2_AutoFlask-Rust-Windows.zip` 即可執行。
  - 暗黑毛玻璃 HUD（Dark Glassmorphism）＋ **精簡膠囊模式（Mini HUD）**＋ **系統列（System Tray）最小化**
  - **一鍵自動定位球體**＋ **POE2 視窗相對比例座標**（拖動視窗或換解析度免重校）
  - **垂直窄帶逐列色彩曲線差分偵測**（避開左上反光、外圈護盾、雕像與浮水印）
  - 支援直接拖曳進度條調整觸發門檻、獨立補血/補魔冷卻、前景視窗保護（防止 Alt+Tab 誤按）與組合熱鍵
  - **自動讀取 POE2 `Client.txt`**：藏身處／城鎮／讀圖中自動暫停，進入戰鬥地圖才啟動（可於設定關閉）
  - **本張圖計時／今日刷圖數**（Full HUD 與 Mini HUD 皆可顯示，可於設定開關）
  - **0% 試喝驗證**：偵測到 0% 時先喝一次，若數值回升則持續補瓶，未回升才判定死亡／空瓶並停止按鍵，避免誤判 0% 而停喝
  - **碑牌／地圖正則**：主浮層與 Mini HUD 可一鍵複製預設搜尋字串
  - **開啟 POE2 時自動啟動**：可在設定開啟，登入後背景待命，偵測到遊戲再開浮層
  - **手把自訂喝水鍵**：設定裡可辨識 DualShock 4、DualSense、Steam、Xbox、Switch 手把，並用手把圖點選補血／補魔鍵；手把模式需安裝 ViGEmBus，並在遊戲內選用虛擬 Xbox 手把
  - **輸入法遮擋保護**：白底候選字窗蓋住生命球或魔力球時暫停喝水，避免打中文時誤判藥劑
- **Python 備用版**：`POE2_AutoFlask-Python-Windows.zip`（解壓執行）

## 環境需求

- Windows 10/11
- POE2 **視窗化**或**無邊框視窗化**（不支援獨占全螢幕）

## 開發者：從原始碼執行

- Python 3.11+

## 安裝（開發用）

```bash
cd Auto_heal_poe2
python -m venv .venv
.venv\Scripts\activate
pip install -r requirements.txt
```

## 啟動

**請使用專案虛擬環境**（勿直接用系統 `python`，否則會出現 `No module named 'PyQt6'`）。

方式一（建議）：雙擊 [`run.bat`](run.bat)

方式二：命令列

```powershell
cd Auto_heal_poe2
.venv\Scripts\activate
python main.py
```

若尚未安裝依賴：

```powershell
python -m venv .venv
.venv\Scripts\pip install -r requirements.txt
```

## 首次使用

1. 啟動 POE2（視窗化或無邊框視窗化），進入遊戲畫面並保持**滿血/滿魔**。
2. 執行本程式，會出現暗黑毛玻璃半透明浮層。
3. **推薦 — 一鍵自動定位**：點擊右上角齒輪（或右鍵浮層）進入「設定」，按 **「一鍵自動定位」** 即可自動搜尋左右下角生命球／魔力球並記錄滿球色彩曲線與視窗相對座標。
4. **或手動校正**：右鍵浮層（或在設定中）選擇「校正生命球」／「校正魔力球」：螢幕出現聚光燈預覽後，**點一下紅/藍球體液體中心**，滾輪微調框大小，按 Enter 確認。
5. 直接在浮層上**拖曳或點擊 HP／MP 進度條**即可即時調整觸發門檻，或在「設定」中調整藥水按鍵、獨立冷卻時間與熱鍵。補血／補魔按鍵可按鍵盤，也可按 DualShock 4、DualSense、Steam、Xbox 或 Switch 手把鍵；設定畫面會畫出對應手把，點按鍵即可綁定。用手把喝水前請先安裝 [ViGEmBus](https://github.com/nefarius/ViGEmBus/releases)，並在遊戲輸入設定中選虛擬 Xbox 手把。
6. 開啟浮層上的 HP／MP 撥動開關（或按 `F6` / `F7`），確認生命/魔力百分比會隨受傷/耗魔即時變化。
7. 戰鬥中可點擊標題列右上角按鈕切換 **精簡膠囊模式（Mini HUD）** 或 **最小化至系統列（System Tray）**。

## 熱鍵（預設，可在設定中修改）

| 熱鍵 | 功能 |
|------|------|
| F6 | 切換補血開關 |
| F7 | 切換補魔開關 |
| F8 | 全域暫停 / 恢復（無浮層按鈕） |

## 建議測試流程

1. 在城鎮將門檻調高（如 90%），確認會自動按鍵。
2. 調回實戰值（約 35–50%）。
3. Alt+Tab 離開遊戲，確認浮層顯示「等待進入 POE2 視窗」（或關閉前景限制時的「偵測異常」）且**不會**連續按鍵。

## 疑難排解

| 問題 | 處理方式 |
|------|----------|
| 百分比不變 | 重新點擊球心校正；確認點在液體圓內、球體未被 UI 遮住 |
| 框太大/太小 | 設定中調整「球體半徑 %」，或校正時用滾輪微調 |
| 百分比跳動大 | 設定中調高「移動平均」或藥水冷卻；確認 Gamma/亮度正常 |
| 遊戲內沒反應 | 確認藥水按鍵與遊戲設定一致；POE2 需為視窗化 |
| 改解析度後失效 | 重新校正生命球與魔力球 |

## 設定檔

執行後會產生 `config.json`，包含球體座標、按鍵、門檻、熱鍵等。

## 打包成 exe（開發者）

雙擊 **`build.bat`**，完成後在 `dist\` 取得：

- `POE2_AutoFlask\POE2_AutoFlask.exe`
- `POE2_AutoFlask-Windows.zip`（可上傳 GitHub）

詳細發佈步驟見 [docs/GITHUB_RELEASE.md](docs/GITHUB_RELEASE.md)。

**GitHub Actions 自動打包**：推送 `v*` 標籤（例如 `v1.0.1`）會觸發 [`.github/workflows/release.yml`](.github/workflows/release.yml) 建置並上傳 ZIP：

```bash
git tag v1.0.1
git push origin v1.0.1
```

亦可依文件手動上傳 `POE2_AutoFlask-Windows.zip`。

## 專案結構

```
rust/                # Rust 原生高效能版本（egui 暗黑毛玻璃 HUD + Win32 Tray/GDI/SendInput）
main.py              # Python 備用版進入點
config.py            # 設定讀寫
build.bat            # Python 版打包腳本
core/                # 擷取、偵測、按鍵邏輯（Python 版）
ui/                  # 浮層、設定、校正（Python 版）
services/            # 背景 worker、熱鍵（Python 版）
tests/               # Python 單元測試
docs/                # 文件與 UI 截圖（docs/images/）
```

開發者執行測試：
- Rust 版：`cargo test --manifest-path rust/Cargo.toml`
- Python 版：`python -m unittest discover -s tests`
