# -*- mode: python ; coding: utf-8 -*-
# PyInstaller 打包設定：執行 build.bat 產生 dist\POE2_AutoFlask\

from PyInstaller.utils.hooks import collect_all

block_cipher = None

mss_datas, mss_binaries, mss_hidden = collect_all("mss")

a = Analysis(
    ["main.py"],
    pathex=[],
    binaries=mss_binaries,
    datas=mss_datas,
    hiddenimports=[
        "pynput.keyboard._win32",
        "pynput.mouse._win32",
        "pydirectinput",
        "numpy",
    ]
    + mss_hidden,
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[
        "PIL",
        "PyQt6.QtWebEngineCore",
        "PyQt6.QtWebEngineWidgets",
        "PyQt6.QtMultimedia",
        "PyQt6.QtMultimediaWidgets",
        "PyQt6.Qt3DCore",
        "PyQt6.QtQuick",
        "PyQt6.QtQml",
        "PyQt6.QtSql",
        "PyQt6.QtNetwork",
        "PyQt6.QtBluetooth",
        "PyQt6.QtPositioning",
        "PyQt6.QtSensors",
    ],
    cipher=block_cipher,
    noarchive=False,
)

pyz = PYZ(a.pure, a.zipped_data, cipher=block_cipher)

exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="POE2_AutoFlask",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=True,
    console=False,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
)

coll = COLLECT(
    exe,
    a.binaries,
    a.zipfiles,
    a.datas,
    strip=False,
    upx=True,
    upx_exclude=[],
    name="POE2_AutoFlask",
)
