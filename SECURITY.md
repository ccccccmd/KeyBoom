# Security and privacy · 安全与隐私反馈

KeyBoom runs offline. Global activity starts off. While enabled, the app uses Windows keyboard activity notifications without fetching raw input packets. It does not read typed text, global key codes, window titles or clipboard contents. It checks the foreground process name locally against exclusions. There is no keystroke history or telemetry.

**Password fields can trigger effects.** Animations reveal timing to anyone who can see the screen. Pause active effects with **Ctrl + Alt + G**, the panel switch or the tray menu before entering secrets. Closing the panel with **×** keeps the current switch state. Never use real credentials in a test.

桌面版离线运行，全局特效默认关闭。开启后只接收 Windows 键盘活动通知，不读取原始按键数据包、输入文字、具体键码、窗口标题或剪贴板。排除名单在本机按前台应用名称匹配。不保存按键历史，不上传使用数据。

**密码框也可能触发特效。** 旁人可以看到敲击节奏。输入敏感信息前，请通过 **Ctrl + Alt + G**、面板或托盘菜单暂停特效。点 **×** 只收起面板，开关状态保持不变。请勿用真实密码测试。

If the repository has private vulnerability reporting enabled, contact the maintainers there. Otherwise ask for a private channel without disclosing details. Use the product version, Windows build, control type and a minimal synthetic reproduction. Do not post passwords, input text, application lists, dumps, screen recordings or personal paths in public issues.

仓库开启私密漏洞报告后可通过该入口联系维护者。尚未启用时，请先请求私下沟通渠道，避免公开细节。建议提供版本、系统构建号、控件类型和最小合成复现。请勿在公开 Issue 中上传密码、输入文字、应用列表、转储、屏幕录像或个人路径。
