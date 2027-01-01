# Changelog · 变更记录

## Unreleased · 桌面预览

- **×** and minimize keep the panel in the tray without changing the theme or global switch. Click the tray icon to restore it. Right-click and choose **退出 KeyBoom** to quit.
- 点 **×** 或最小化收进托盘，保留当前主题和全局开关。左键单击托盘图标恢复，右键选择 **退出 KeyBoom** 结束程序。
- Global effects now use keyboard activity notifications across apps. KeyBoom never reads the raw packets. Password fields can trigger effects. Pause before entering secrets.
- 全局特效统一按敲击触发，移除 F7 模式切换和输入框检测。日常版离线运行，不读取按键数据包。密码框也可能触发，输入敏感信息前请先暂停。
- Each strike advances the eclipse and lights the fault. The 16th hit splits the peak. Hits during the burst charge the next round. **F6** changes corners. Try it on the [bilingual homepage](docs/website.md).
- 「裂峰觉醒」每击迸出火星，红日渐蚀，第 16 击山体爆裂。爆裂时继续敲击会为下一轮蓄力。**F6** 切换位置。[双语首页](docs/website.md)支持键盘和触屏直接试打。

- The [corner renderer](docs/performance.md) now uses a 64-frame BC3 atlas and a smaller D3D11 working set on the test machine.
- 裂峰图集从 96 帧缩减到 64 帧，保留每秒 60 帧的爆裂和回弹。新增[静置和唤醒长测](docs/performance.md)。

## M2.1 WIP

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
