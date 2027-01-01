# Contributing · 参与开发

Start with [BUILD.md](BUILD.md) and the [desktop architecture](docs/architecture.md). Keep changes focused. Describe keyboard, focus, privacy or resource changes in the pull request. Use synthetic examples. Leave out user data, machine-specific paths, dumps, local executables and credentials.

先看[构建方法](BUILD.md)和[桌面架构](docs/architecture.md)。每次改动尽量聚焦一个问题，说明快捷键、焦点、隐私与资源影响。复现只用合成样例，避免提交输入内容、个人路径、转储、二进制产物和凭据。

- For rendering work include the machine, display, policy, sample size, duration, private working set, shared GPU memory, latency boundaries and failures. Keep long idle and accelerated cycles separate.
- 渲染改动请注明硬件、屏幕、策略、样本数、时长、私有工作集、共享显存、延迟起止点和漏击。完整静置与加速循环分开报告。
- Global mode must stay opt-in and offline. It can trigger in password fields. Keep text, key codes and keystroke histories out of the activity pipeline. Use [private reporting](SECURITY.md) for privacy issues.
- 全局模式默认关闭，只感知敲击，密码框也可能触发。请勿读取输入内容、解析全局键码或记录敲击历史。敏感问题按[安全反馈说明](SECURITY.md)处理。
- Follow the [website guide](docs/website.md) for both languages and the shared effects. Review the staged diff before committing. Follow the [community guidelines](CODE_OF_CONDUCT.md).
- 按[官网说明](docs/website.md)同步中英页面和共用动效，提交前检查暂存差异。参与讨论请遵循[行为准则](CODE_OF_CONDUCT.md)。

The public contribution license has not been selected yet. The scope and terms for external contributions will be confirmed before opening the repository.
公开许可待定，开放外部贡献前会明确适用范围和条款。
