![KeyBoom · Windows typing effects](site/assets/share.png)

# KeyBoom

[简体中文](README.zh-CN.md) · [Build](BUILD.md) · [Contributing](CONTRIBUTING.md) · [Privacy reports](SECURITY.md)

KeyBoom adds short lightning strikes and blade trails to your Windows desktop as you type in supported text fields. It runs locally with a Win32 control panel, a transparent DirectComposition overlay and a D3D11 renderer.

**Development preview for Windows x64.** The current interface is in Chinese. Tested on Windows 11 with hardware D3D feature level 11.0. No public release is available yet.

[Lightning demo](site/assets/storm.mp4) · [Blade demo](site/assets/blade.mp4) · [Idle and first-hit measurements](docs/performance.md)

![KeyBoom panel with global effects turned off](site/assets/panel-storm.webp)

## Run from source

Use PowerShell 7 with a stable Rust toolchain. Close other KeyBoom instances before launching so the shortcuts are available.

```powershell
.\scripts\build-preview.ps1
.\dist\KeyBoom-M2.1\KeyBoom.exe
```

1. Press **F3** to preview eight synthetic hits. With the panel focused, **F1** and **F2** select a theme. **F4** changes the scope of the F3 shortcut.
2. Turn on **开启全局特效** to trigger effects in eligible fields across apps. Minimize to the tray. **Ctrl + Alt + G** pauses or resumes effects.
3. Click the tray icon to reopen the panel. Close the window to exit. Global mode starts off on every launch.

## Input and privacy

Global mode reacts to edit notifications and checks focus and field eligibility. It does not read typed text, clipboard data or a stream of global key codes. Effects follow a preset path. Paste, deletion and input methods can produce a different number of notifications than physical keystrokes.

Identified password fields and controls with unknown password status are skipped. Third-party controls can be mislabelled or omit events. Pause for sensitive work or add applications to the [exclusion file](scripts/package/KeyBoom-Exclude.txt) next to the executable. Use one executable name per line and toggle global effects off and back on to reload it.

## Idle behavior

After the last effect clears, the desktop renderer waits ten seconds, then releases its drawing surface while keeping the device ready. Use `--keep-canvas` to retain the surface for comparison. The [M2.1 report](docs/performance.md) separates shared GPU memory, private working set and first-hit submission latency. A synthetic run cannot establish physical key-to-display latency.

See the [architecture](docs/architecture.md), [change history](CHANGELOG.md) and [website workflow](docs/website.md). The project license and distribution rights for artwork are pending review before public release.
