![KeyBoom logo and Rift Peak](site/assets/share.png)

# KeyBoom

[简体中文](README.zh-CN.md) · [Build instructions](BUILD.md) · [Contributing](CONTRIBUTING.md) · [Report a security or privacy issue](SECURITY.md)

KeyBoom adds typing effects to your Windows desktop and runs offline. Rift Peak appears in one corner as you type. Each hit extends a crack up the slope. The faster you type, the faster the ring spins. Hit 16 cuts through the sun, 32 releases lava, 48 strikes the peak with lightning, and 64 pulls the eclipse into its core. Keep typing as it closes to charge the next burst. Charge starts fading after two seconds. Pause for 4.5 seconds to return to the first round.

[16 · Sun cut](site/assets/peak.gif) · [32 · Lava](site/assets/peak-32.gif) · [48 · Lightning](site/assets/peak-48.gif) · [64 · Awakening](site/assets/peak-64.gif)

## Run from source

This preview supports English and Simplified Chinese. No public release is available yet. We tested it on Windows 11 x64. You need desktop composition and a GPU that supports D3D11 feature level 11.0.

Install stable Rust and PowerShell 7. Exit any running copy of KeyBoom to free its shortcuts. Run these commands in the project root.

```powershell
.\scripts\build-preview.ps1
.\dist\KeyBoom-M2.6-Peak\KeyBoom.exe
```

![Rift Peak panel with global effects off](docs/images/panel-en.webp)

KeyBoom follows the Windows display language on first launch. Click **中文** or **EN** beside the logo, or right-click the tray icon to switch. A manual choice saves just `en` or `zh` in `KeyBoom-Language.txt` beside the app. In a read-only folder the choice lasts until you quit.

## Try it

Press a letter, number, Space or Enter in the panel to try a single hit. Press **F3** to preview 16 hits or **F7** to see all four rounds.

**Global effects are off at startup.** Select **Enable global effects** at the bottom right to use it across apps. WeChat, Notepad++ and IDEs need no individual setup.

| Control | Action |
| --- | --- |
| Ctrl + Alt + G | Pause or resume global effects. Use the panel switch if the shortcut is busy. |
| F9 in the panel | Adjust size, impact, opacity and volume. The four values are saved in `KeyBoom-Peak.txt` beside the app. Resizing clears the animation. |
| F6 in the panel | Move Rift Peak to another corner of the screen. |
| F7 in the panel | Play all 64 hits of Rift Peak in about eight seconds. |
| F8 in the panel | Toggle electronic sound for Rift Peak. Sound starts off. Press F3 to hear 16 hits or F7 for 64. |
| Esc in the panel | Stop playback and turn off global effects. |
| F4 in the panel | Make F3 global or limit it to KeyBoom. |
| Close or minimize | Keep KeyBoom in the tray without changing your settings. |
| Tray icon | Click to reopen the panel. Right-click and choose **Quit KeyBoom** to quit. |

To try global effects without a text field, open `输入框测试.cmd` beside the executable and press Space or Enter.

## Input and privacy

**Typing a password can trigger effects.** KeyBoom doesn't detect password fields. People nearby can see or hear the rhythm of your typing. Pause global effects before entering passwords or sharing your screen.

Global effects use Windows keyboard activity notifications. KeyBoom doesn't request raw input packets or read key codes, text, window titles or the clipboard. It keeps temporary animation, audio and foreground app state in memory. It never saves a typing history or uploads data.

These notifications don't distinguish presses from releases. KeyBoom estimates one hit per pair, even outside text fields. Held keys, shortcuts and overlapping keystrokes can change the count.

### Exclude apps

Edit [KeyBoom-Exclude.txt](scripts/package/KeyBoom-Exclude.txt) beside `KeyBoom.exe`. Enter one `.exe` filename per line without paths or wildcards. Save as UTF-8, then turn global effects off and back on. An invalid entry prevents global effects from starting.

KeyBoom checks the foreground executable name locally. It skips excluded apps and processes it can't identify. Built-in exclusions include several password managers, Windows Terminal, console hosts and Remote Desktop.

## Resource use

Ten seconds after the effect clears, KeyBoom releases the drawing surface and keeps the graphics device ready. Use `--keep-canvas` to keep the surface allocated for comparison.

| M2.6.1 preview | Result on an i7-1360P with Iris Xe |
| --- | --- |
| Tray, sound off, global effects off | 16.50–16.55 MiB private working set |
| Tray, sound on, global effects off | 16.75–16.81 MiB private working set |
| CPU at 5 or 10 hits per second with sound | 0.073%–0.085% across 16 logical processors |
| Audio latency at varied typing speeds, 95th percentile | 29.78 ms |
| First sound after idle, four trials | 13.62–19.95 ms |

The [diagnostic tests](docs/performance.md) measure synthetic hits against the Windows playback clock. They exclude physical keyboard and speaker latency.

## Website and development

To build the [website](site), run `node scripts/site.mjs` with Node.js 22. Open the generated `index.html` for English or `zh-CN/index.html` for Simplified Chinese. The homepage loops a pre-rendered animation and does not listen for keystrokes.

[Desktop architecture](docs/architecture.md) · [Website and GitHub Pages](docs/website.md) · [M1 preview in Chinese](docs/m1-preview.zh-CN.md) · [Changelog](CHANGELOG.md)

The project license and artwork distribution rights are still under review.
