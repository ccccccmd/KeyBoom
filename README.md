![KeyBoom logo and Rift Peak](site/assets/share.png)

# KeyBoom

[简体中文](README.zh-CN.md) · [Build instructions](BUILD.md) · [Contributing](CONTRIBUTING.md) · [Report a security or privacy issue](SECURITY.md)

KeyBoom adds typing effects to your Windows desktop and runs offline. With the default Rift Peak effect, a mountain appears in one corner as you type. Each hit extends a crack up the slope. The 16th hit splits the peak. Keep typing as it closes to charge the next burst.

| Effect preview | Where it appears | Shortcut |
| --- | --- | --- |
| [Rift Peak](site/assets/peak.gif) | One corner of the screen. Press F6 to move it. | F5 |
| [Thunderstrike](site/assets/storm.gif) | Lightning across the desktop | F1 |
| [Twin Blades](site/assets/blade.gif) | Two blades sweep across the desktop | F2 |

## Run from source

This development preview has a Chinese interface. No public release is available yet. We tested it on Windows 11 x64. You need desktop composition and a GPU that supports D3D11 feature level 11.0.

Install stable Rust and PowerShell 7. Exit any running copy of KeyBoom to free its shortcuts. Run these commands in the project root.

```powershell
.\scripts\build-preview.ps1 -Peak
.\dist\KeyBoom-M2.4\KeyBoom.exe
```

![Rift Peak panel with global effects off](site/assets/panel-peak.webp)

## Try it

With Rift Peak selected, press a letter, number, Space or Enter in the panel. Press **F3** for a full preview of any effect. Each full-screen demo plays eight hits. In other apps, the 30th consecutive hit triggers a burst along the screen edges. Bursts occur at least 15 seconds apart.

**Global effects are off at startup.** Turn on 开启全局特效 at the bottom right to use it across apps. WeChat, Notepad++ and IDEs need no individual setup.

| Control | Action |
| --- | --- |
| Ctrl + Alt + G | Pause or resume global effects. Use the panel switch if the shortcut is busy. |
| Esc in the panel | Stop the animation and turn off global effects. |
| F4 in the panel | Make F3 global or limit it to KeyBoom. |
| Close or minimize | Keep KeyBoom in the tray with the same effect and switch setting. |
| Tray icon | Click to reopen the panel. Right-click and choose 退出 KeyBoom to quit. |

To try global effects without a text field, open `输入框测试.cmd` beside the executable and press Space or Enter.

## Input and privacy

**Typing a password can trigger effects.** KeyBoom doesn't detect password fields. People nearby can see when you type. Pause global effects before entering passwords or sharing your screen.

Global effects use Windows keyboard activity notifications. KeyBoom doesn't request raw input packets or read key codes, text, window titles or the clipboard. It keeps temporary animation and foreground app state in memory. It never saves a typing history or uploads data.

These notifications don't distinguish presses from releases. KeyBoom estimates one hit per pair, even outside text fields. Held keys, shortcuts and overlapping keystrokes can change the count.

### Exclude apps

Edit [KeyBoom-Exclude.txt](scripts/package/KeyBoom-Exclude.txt) beside `KeyBoom.exe`. Enter one `.exe` filename per line without paths or wildcards. Save as UTF-8, then turn global effects off and back on. An invalid entry prevents global effects from starting.

KeyBoom checks the foreground executable name locally. It skips excluded apps and processes it can't identify. Built-in exclusions include several password managers, Windows Terminal, console hosts and Remote Desktop.

## Resource use

Ten seconds after the effect clears, KeyBoom releases the drawing surface and keeps the graphics device ready. Use `--keep-canvas` to keep the surface allocated for comparison.

| M2.4 measurement | Result on an i7-1360P with Iris Xe |
| --- | --- |
| Private working set in the tray, global effects off | 16.11 to 16.29 MiB |
| Process CPU time during two 60-second idle runs | No measurable increase |
| Slowest first hit after 15 seconds idle, four runs | 1.539 ms |
| Slowest first hit in a new process, four runs | 41.863 ms |

The diagnostic build measures the time between receiving a synthetic hit and calling `Present`. This excludes the physical keyboard and display refresh. See the [test method and results](docs/performance.md).

## Website and development

To build the [website](site), run `node scripts/site.mjs` with Node.js 22. Open the generated `index.html` for English or `zh-CN/index.html` for Simplified Chinese. The preview responds only on the page and displays preset text.

[Desktop architecture](docs/architecture.md) · [Website and GitHub Pages](docs/website.md) · [M1 preview in Chinese](docs/m1-preview.zh-CN.md) · [Changelog](CHANGELOG.md)

The project license and artwork distribution rights are still under review.
