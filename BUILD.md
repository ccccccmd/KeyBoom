# Building KeyBoom · 本地构建

Windows x64, stable Rust with rustfmt and Clippy, PowerShell 7. The runtime requires a D3D11 feature level 11.0 GPU and desktop composition. Node.js 22 is only needed for site checks.

在项目根目录使用 PowerShell 7。首次构建需要下载锁定依赖，缓存齐全后可加 `--offline`。项目脚本只在当前会话使用本地 Rust 工具链，未找到时使用已安装的 Cargo。

```powershell
. .\scripts\env.ps1
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
.\scripts\build-preview.ps1
.\dist\KeyBoom-M2.1\KeyBoom.exe
```

The preview script embeds the icon in a copy of the Release binary. Close any previous instance before starting the preview. Global triggering is off by default. With the panel focused, F3 previews an eight-hit sequence.

预览脚本把图标写入 Release 副本，保留已有的本地排除配置。启动前先退出其他实例，以免热键冲突。全局模式默认关闭。桌面版目标是 `keyboom-desktop`。默认的 `cargo run` 打开早期 M1 窗口版。

## Idle and wake tests · 静置和恢复测试

Run on a local Windows desktop with a hardware GPU. The quick run uses short timeouts. The full run takes roughly seven minutes. Results are written to `measurements/`. See [M2.1](docs/performance.md) for timing boundaries.

短测可先确认恢复逻辑，完整复测约需七分钟。两者均排除真实输入源，显卡采样器独立于被测进程。全设备释放仅供对照，预期可能出现首击超时。

```powershell
.\scripts\bench-idle.ps1 -Quick
.\scripts\bench-idle.ps1
cargo test --locked --lib gpu::preview::restored_canvas_matches_warm_pixels -- --ignored
```

## Website · 官网

```powershell
node --check site/assets/site.js
node --test scripts/site.test.mjs
node scripts/site.mjs
```

The site output appears under a fresh `target/pages-*` directory. See [Pages](docs/website.md) for deployment details. No release binary is included.

静态网站输出到新的 `target/pages-*` 目录。详见 [Pages 说明](docs/website.md)。站点不会附带客户端二进制文件。
