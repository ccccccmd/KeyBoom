# Changelog · 变更记录

## Unreleased · M2.1 WIP

- The global switch and shortcut outlines now use anti-aliased edges at the display's pixel density.
- 全局开关和快捷键边框按实际显示尺寸绘制，改善圆边锯齿和细线缺边。

- The desktop renderer releases the idle canvas after 10 seconds and reuses the D3D11 device on the next hit. Use `--keep-canvas` for the previous behavior.
- 桌面特效清空 10 秒后回收画布，保留 D3D11 设备。可用 `--keep-canvas` 对照原有策略。
- Added isolated wake benchmarks and a GPU pixel comparison for both themes. See the [report](docs/performance.md).
- 增加独立唤醒测试和两套主题的首帧像素比对。详见[实测报告](docs/performance.md)。
- Separated the website from engineering notes and split checks from manual Pages deployment.
- 官网源码和工程文档分开管理，自动检查与手动 Pages 部署使用独立工作流。

## Earlier local previews · 早期本地预览

- Peak · 裂峰 introduced a native panel, app and tray icons, and two revised themes.
- M2 introduced opt-in cross-application effects based on editing notifications.
- M1 introduced a dedicated test window and GPU benchmarks.
