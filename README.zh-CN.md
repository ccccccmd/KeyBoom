![KeyBoom · 让每次落键，都有回响。](site/assets/share.png)

# KeyBoom

[English](README.md) · [本地构建](BUILD.md) · [参与开发](CONTRIBUTING.md) · [隐私反馈](SECURITY.md)

Windows 桌面打字特效。雷霆熔金和次元剑气会跟随编辑节奏出现在桌面上。全局模式默认关闭，开启后可以最小化到托盘，切换受支持的输入框无需逐个授权。

[雷霆熔金演示](site/assets/storm.mp4) · [次元剑气演示](site/assets/blade.mp4) · [M2.1 实测](docs/performance.md) · [GitHub 与 Pages 配置](docs/website.md)

![裂峰主题桌面面板](site/assets/panel-storm.webp)

开发预览阶段。客户端使用 Rust、Win32、D3D11 和 DirectComposition。在 Windows 11 x64 上测试，需要支持 D3D11 功能级别 11.0 的显卡和桌面合成。当前从源码运行。

## 运行全局版

在 Windows 上准备 Rust 稳定工具链和 PowerShell 7。在项目根目录运行以下命令。脚本使用本地工具链或已安装的 Cargo，编译程序并嵌入裂峰图标，仅在本机生成预览目录。

```powershell
.\scripts\build-preview.ps1
.\dist\KeyBoom-M2.1\KeyBoom.exe
```

1. 先退出其他 KeyBoom 实例以免抢占快捷键。在面板里按 **F1 / F2** 或点击箭头选主题。**F3** 播放一次八连击，**F4** 切换 F3 的全局和面板范围。
2. 点 **开启全局特效**，切到支持的普通编辑框中打字。连续 30 击可以触发边缘爆发，两次爆发至少间隔 15 秒。**Ctrl + Alt + G** 暂停或恢复。快捷键冲突时可使用面板或右键托盘菜单。
3. 左键托盘图标恢复面板。点击 × 或选择托盘里的退出即可结束进程。重启后默认关闭，无开机自启。

**试打**　双击同目录中的 `输入框测试.cmd`。F6、F8 切到普通框，F7 切到模拟密码框，F9 切到 RichEdit。请只使用无意义的样例，不输入真实密码。

## 输入范围和限制

全局模式按编辑通知和控件状态触发，不读取输入文字、剪贴板或全局键码。落点按预设路径移动。粘贴和删除也可能触发，中文输入法可能合并多次按键。识别到密码、只读或无法确认控件身份和密码属性时会跳过。第三方软件可能缺少通知或错误标注控件，处理敏感内容前建议先暂停或使用[排除名单](scripts/package/KeyBoom-Exclude.txt)。

在可执行文件同目录的 UTF-8 文件 `KeyBoom-Exclude.txt` 中每行写一个应用的 exe 文件名，不含路径或通配符。关闭全局特效再开启就会重新加载，名称格式无效时会显示启动失败。

## M2.1 画布回收与实测

特效消失后静置 10 秒，桌面版会释放画布和绘制目标，保留显卡设备。下一击自动恢复。要对照原来的常驻策略，可在启动时附加 `--keep-canvas`。两种模式都保留焦点检查和事件时限。

[M2.1 静置与恢复实测](docs/performance.md)区分共享显存、进程私有工作集和首击提交耗时。测试使用隐藏画布和合成事件。可见桌面、真实前台控件和物理按键到屏幕点亮的延迟需要另外验证。

- 在 PowerShell 7 执行 `.\scripts\bench-idle.ps1` 复测四种策略。加 `-Quick` 只做短测，短测不包含完整的静置 60 秒。
- `--fields` 打开手动测试窗口。`--field-quick` 和 `--field-bench` 使用两个独立测试进程，写入固定样例，需保持测试窗口在前台。
- `--global-load` 运行约 5 分 15 秒的离屏合成负载，排除实际应用。基准模式结果写入当前工作目录的 `measurements`。
- 官网源文件在 [site](site)，本地可直接打开 [index.html](site/index.html)。网站使用静态资源，开发预览阶段没有软件下载入口。

---

## M1 窗口内预览

### 直接试打

在项目目录运行 `target\release\keyboom.exe`。也可以在文件管理器中双击。窗口上方切换主题，下方是原生单行输入框。点预览区会把焦点还给输入框。

第一次打开可直接按 **F3**。试打需要键盘提供物理扫描码。自动化输入可能只显示文字，无落点反馈。

| 操作 | 结果 |
|---|---|
| F1 或点「雷霆熔金」 | 冰蓝火花，第 4 击开始橙金，近邻击键之间有电弧。主回车落雷 |
| F2 或点「次元剑气」 | 青色与玫红斜斩，左右倾角交替，暴击与主回车出现交叉斩 |
| F3 或点「演示八击」 | 自动播放一次合成序列，不写入文本。按键、切换主题或失焦会取消演示 |
| 在下方试打 | 每隔约 150 ms 敲 `A S D F J K L Enter`。第 5 击从左跨到右，第 8 击出现断环与边缘波纹 |
| 空格、退格 | 空格扩散并计数。退格回吸，不计数、不延长连击 |
| 停顿或切出 | 超过 960 ms 后重新计数。失焦立即使旧事件失效并清空画面 |
| 关闭窗口 | 退出进程，无托盘、服务或自启动 |

同一位置不连线。换位间隔不超过 370 ms 才连线，371–960 ms 仍续连击。只映射主键区的数字、字母、空格、主回车和退格，不映射小键盘。长按只计第一次，修饰键和 Ctrl、Alt、Win 组合不产生特效。

试打文字保留在系统编辑控件内，最长 2048 个字符。请勿输入敏感内容。特效逻辑不读取文本，不记录按键、落点、逐键时间或窗口标题。默认模式不生成基准文件。演示和基准均通过程序内部的合成事件运行，不向系统发送按键。

### 从源码构建 M1

在 Windows PowerShell 或 PowerShell 7 中进入本目录。需要支持 2021 edition 和 `is_multiple_of` 的 Rust 工具链，Windows 构建机需要系统自带的 D3DCompiler_47。项目没有改系统 PATH。`scripts/env.ps1` 只为当前会话加载项目内的 Rust GNU 工具链，已有可用的 Rust 环境时可直接用 Cargo。

```powershell
. .\scripts\env.ps1
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
.\target\release\keyboom.exe
```

首次构建会下载 Cargo.lock 中的依赖，已缓存后可加 `--offline`。构建脚本预编译着色器，字节码随程序内嵌。原画、演示视频和 Rust 工具链无需随可执行文件分发。

### 复测 M1

先关闭其他 KeyBoom 实例。以下命令任选一条，保持窗口可见、不要最小化。基准结束自动退出。

```powershell
.\target\release\keyboom.exe --quick
.\target\release\keyboom.exe --bench
.\target\release\keyboom.exe --recheck
```

- `--quick` 为约半分钟的功能短测，结果写入 `measurements/quick-进程号.csv`。
- `--bench` 为约 6 分半钟的单轮本机测试，结果写入 `measurements/bench-进程号.csv`。先测空载、仅处理输入，再为两套主题各测 60 秒普通打字与 60 秒分组爆发，之后静置 60 秒、唤醒，补测单点、慢速、长弧、压力、回收与重建。
- `--recheck` 先预热 10 秒，复测雷霆普通打字、剑气分组爆发、静置、唤醒、压力、释放和重建设备，写入 `measurements/recheck-进程号.csv`。
- 运行期间可在另一个 PowerShell 7 窗口执行 `.\scripts\gpu.ps1`。该脚本按进程读取 Windows 3D 引擎、DWM、GPU 内存及进程私有工作集计数器，写入同目录下 `gpu-进程号.csv`。采样器与被测进程分开，计数器不可用时不影响应用运行。
- 进程内的活跃场景每约 100 ms 采一次私有工作集与私有提交量。空闲场景只在起止取样，不用定时采集唤醒被测程序。Windows 不支持 EX2 计数器时留空。分位数取最近秩。

`submit_*_us` 统计从合成事件实际送达到首次包含该击的帧调用 Present **之前**的微秒数。它没有测量实体键、屏幕点亮或真实 WM_INPUT 路径。`presents` 包括清屏帧。`reduced_hit_frames` 是老落点只画核心的次数，同一击可跨帧重复计入。

### M1 范围

M1 试打窗口使用固定的 960 × 540 预览区，采用双缓冲和同一套发光线段着色器。桌面叠加层与跨应用特效请使用上面的 M2 版本。

[桌面版架构](docs/architecture.md) · [性能与复测](docs/performance.md)
