@echo off
chcp 65001 >nul
cd /d "%~dp0"

set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

echo ========================================
echo   POE2 Auto Flask (Rust) - 編譯單檔 EXE
echo ========================================
echo.

set "GNU_TC=%USERPROFILE%\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu"
set "TARGET_FLAG="
set "OUT_BIN=target\release\POE2_AutoFlask.exe"

if exist "%GNU_TC%\bin\rust-lld.exe" (
    echo [偵測到免裝 VS 的 windows-gnullvm + rust-lld 工具鏈]
    set "TARGET_FLAG=--target x86_64-pc-windows-gnullvm"
    set "CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=%GNU_TC%\bin\rust-lld.exe"
    set "RUSTFLAGS=-C linker-flavor=ld.lld -C link-self-contained=yes -C link-arg=-LC:\Windows\System32 -C link-arg=-L%GNU_TC%\lib\self-contained"
    set "OUT_BIN=target\x86_64-pc-windows-gnullvm\release\POE2_AutoFlask.exe"
)

echo [1/2] 執行單元測試...
cargo test %TARGET_FLAG%
if errorlevel 1 (
    echo 單元測試失敗，停止打包。
    pause
    exit /b 1
)

echo [2/2] 編譯 Release 單檔執行檔...
cargo build --release %TARGET_FLAG%
if errorlevel 1 (
    echo 編譯失敗，請檢查上方錯誤訊息。
    pause
    exit /b 1
)

if not exist "dist" mkdir dist
copy /Y "%OUT_BIN%" "dist\POE2_AutoFlask.exe" >nul

echo.
echo ========================================
echo   完成！單一執行檔位於: dist\POE2_AutoFlask.exe
echo ========================================
pause
