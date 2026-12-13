# POE2 自動補血/補魔
<img width="288" height="292" alt="image" src="https://github.com/user-attachments/assets/1e9c6b95-56f8-41dd-91e2-faefde8a8185" />

透過螢幕擷取分析生命球與魔力球的填充比例，低於門檻時自動按下你設定的藥水按鍵。附半透明遊戲浮層與全域熱鍵。

偵測原理：在球體圓形區域內沿多條垂直線取樣，辨識**空槽**（黑圈、灰／半透明區）與**液體**（校正時記錄的參考 HSV、紅/藍主色）；填充比例 = 非空槽比例。建議**滿血/滿魔**時點擊球心校正，讓參考色接近液體，失血後灰透明空槽才會被正確計入。

## 風險聲明

此工具會**自動模擬鍵盤按鍵**，可能違反 [Grinding Gear Games 使用者條款](https://www.pathofexile.com/legal) 對第三方自動化程式的限制，**帳號有被封禁風險**。本程式僅使用螢幕像素分析，不讀取遊戲記憶體，但無法保證安全。使用風險自負。

## 下載（一般使用者）

到 [GitHub Releases](https://github.com/pullum327/Auto_heal_poe2/releases) 下載：

- **Rust 單檔版（推薦，約 4.8 MB、免安裝、極低記憶體）**：直接下載 `POE2_AutoFlask.exe` 或 `POE2_AutoFlask-Rust-Windows.zip` 即可執行。
  - 暗黑毛玻璃 HUD（Dark Glassmorphism）＋ **精簡膠囊模式（Mini HUD）**＋ **系統列（System Tray）最小化**
  - **一鍵自動定位球體**＋ **POE2 視窗相對比例座標**（拖動視窗或換解析度免重校）
  - **垂直窄帶逐列色彩曲線差分偵測**（避開左上反光、外圈護盾、雕像與浮水印）
  - 支援直接拖曳進度條調整觸發門檻、獨立補血/補魔冷卻、前景視窗保護（防止 Alt+Tab 誤按）與組合熱鍵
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

1. 啟動 POE2（視窗化），進入遊戲畫面。
2. 執行本程式，會出現半透明浮層。
3. **右鍵浮層** →「校正生命球」：螢幕變暗後，**點一下左下紅色生命球的液體中心**，滾輪可微調框大小，按 Enter 確認。
4. 同樣方式「校正魔力球」：點右下**藍色魔力球**中心。
5. 請點在**液體圓內**，不要點金屬外框或雕像；建議**滿血/滿魔**時校正。
6. 右鍵 →「設定」：設定補血/補魔按鍵、觸發門檻、藥水冷卻、球體半徑 %。
7. 開啟浮層上的「補血 · ON」/「補魔 · ON」，確認生命/魔力百分比會隨受傷/耗魔變化。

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
main.py              # 進入點
config.py            # 設定讀寫
build.bat            # 一鍵打包
core/                # 擷取、偵測、按鍵邏輯
ui/                  # 浮層、設定、校正
services/            # 背景 worker、熱鍵
tests/               # 單元測試
docs/                # GitHub Releases 教學
```

開發者執行測試：`python -m unittest discover -s tests`
