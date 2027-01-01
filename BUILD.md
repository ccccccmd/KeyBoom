# Building KeyBoom · 本地构建

Windows x64, stable Rust with rustfmt and Clippy, PowerShell 7. The runtime requires a D3D11 feature level 11.0 GPU and desktop composition. Node.js 22 runs the binary import check and the site checks.

在项目根目录使用 PowerShell 7。首次构建需要下载锁定依赖，缓存齐全后可加 `--offline`。项目脚本只在当前会话使用本地 Rust 工具链，未找到时使用已安装的 Cargo。

```powershell
. .\scripts\env.ps1
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
.\scripts\build-preview.ps1
.\dist\KeyBoom-M2.6-Peak\KeyBoom.exe
```

The preview script embeds the icon in a copy of the Release binary. Close any previous instance before starting the preview. Global triggering is off by default. F3 previews the first 16 hits of Rift Peak. F6 cycles through the corners, F7 plays the full 64-hit sequence and F8 toggles sound. F9 opens the size, impact, opacity and volume controls. The script keeps the existing exclusion file in the preview directory.

预览脚本把图标写入 Release 副本，保留已有的本地排除配置。启动前先在托盘右键退出其他实例，以免热键冲突。全局模式默认关闭。`cargo run` 默认启动桌面版 `keyboom-desktop`。`-Peak` 会把新版放在独立目录中。

The default desktop build excludes automated benchmarks and measurement writers. Keep diagnostic builds in a separate target directory. To check the normal executable, run the import check below. This static check covers known imports and diagnostic markers. It cannot prove every runtime behavior.

日常版不含自动基准和测量文件写入功能。请分目录构建诊断版。首条命令检查日常版的直接导入、延迟导入和诊断标记，无法覆盖所有运行时行为。最后一条命令单独编译早期 M1 窗口版。

```powershell
node scripts/check-offline.mjs dist/KeyBoom-M2.6-Peak/KeyBoom.exe
cargo build --locked --release --features diagnostics --target-dir target/diagnostics --bin keyboom-desktop
cargo build --locked --release --features diagnostics --bin keyboom
```

The compressed [peak atlas](assets/peak.dds) is included. The atlas and desktop cover are generated separately from the website art. Building the app needs no browser. To regenerate the artwork after changing the web mesh or shaders, use Node.js with Playwright and Chromium and run `node scripts/bake-peak.cjs` for the desktop and `node scripts/site-art.cjs` for the homepage and share image. Set `KEYBOOM_CHROMIUM` to select an existing Chromium executable.

源码含[裂峰纹理](assets/peak.dds)，正常构建无需安装浏览器。桌面和官网共用山体模型，分别生成渲染素材。修改网页三维模型或着色器后，如需重新生成素材，可在有 Playwright 和 Chromium 的 Node.js 环境运行 `node scripts/bake-peak.cjs` 生成桌面图集和面板封面，运行 `node scripts/site-art.cjs` 生成官网首屏和分享图。可用 `KEYBOOM_CHROMIUM` 指定已有浏览器路径。

## Idle and wake tests · 静置和恢复测试

Run on a local Windows desktop with a hardware GPU. The quick run uses short timeouts. The full run takes roughly seven minutes. Results are written to `measurements/`. See [M2.1](docs/performance.md) for timing boundaries.

短测可先确认恢复逻辑，完整复测约需七分钟。两者均排除真实输入源，显卡采样器独立于被测进程。全设备释放仅供对照，预期可能出现首击超时。

```powershell
.\scripts\bench-idle.ps1 -Quick
.\scripts\bench-idle.ps1
cargo test --locked --lib gpu::preview::restored_canvas_matches_warm_pixels -- --ignored
```

## Electronic rhythm · 电子律动

The diagnostic run needs a Windows playback device. It mutes its own stream and measures synthetic hits against the WASAPI clock. The two ignored tests export a WAV and matching offscreen frames without using a microphone or capturing the screen.

用上面的诊断版运行约三分钟，输出三份 `measurements/music-*.csv`。日常版没有这些开关。短测可改用 `--music-quick`，会跳过变速段和完整的画布回收等待，另测 F7 的 64 个音头、64 次画面提交和 4 次爆裂。详见[测试口径](docs/performance.md)。

```powershell
.\target\diagnostics\release\keyboom-desktop.exe --music-bench
cargo test --locked --lib music::score::tests::audition -- --ignored --exact
cargo test --locked --lib gpu::preview::peak_clip -- --ignored --exact
```

The 64-hit WAV is in `target/music/KeyBoom-M2.6.1.wav`. The matching frames are in `target/peak-preview/peak-music.bgra` (240 × 180 BGRA at 60 fps).

## Website · 官网

```powershell
node --check site/assets/site.js
node --test scripts/site.test.mjs
node scripts/site.mjs
```

The site output appears under a fresh `target/pages-*` directory. See [Pages](docs/website.md) for deployment details. No release binary is included.

静态网站输出到新的 `target/pages-*` 目录。详见 [Pages 说明](docs/website.md)。站点不会附带客户端二进制文件。
