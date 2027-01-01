# M1 窗口内预览

M1 是早期的试打窗口，只有雷霆熔金和次元剑气。特效画在窗口内 960 × 540 像素的预览区。要在桌面一角看到裂峰，或在其他应用里触发特效，请按[桌面版说明](../README.zh-CN.md)运行 KeyBoom。

## 直接试打

[构建](#从源码构建)后，在项目目录运行 `target\release\keyboom.exe`。也可以在文件管理器中双击。窗口上方切换主题，下方是原生单行输入框。点预览区会把焦点还给输入框。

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

同一位置不连线。换位间隔不超过 370 ms 才连线，间隔为 371 至 960 ms 时仍算连击。只映射主键区的数字、字母、空格、主回车和退格，不映射小键盘。长按只计第一次，修饰键和 Ctrl、Alt、Win 组合不产生特效。

试打文字保留在系统编辑控件内，最长 2048 个字符。请勿输入敏感内容。特效逻辑不读取文本，不记录按键、落点、逐键时间或窗口标题。默认模式不生成基准文件。演示和基准均通过程序内部的合成事件运行，不向系统发送按键。

## 从源码构建

在 Windows PowerShell 或 PowerShell 7 中进入本目录。需要支持 2021 edition 和 `is_multiple_of` 的 Rust 工具链，Windows 构建机需要系统自带的 D3DCompiler_47。项目没有改系统 PATH。`scripts/env.ps1` 只为当前会话加载项目内的 Rust GNU 工具链，已有可用的 Rust 环境时可直接用 Cargo。

```powershell
. .\scripts\env.ps1
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release --features diagnostics --bin keyboom
.\target\release\keyboom.exe
```

首次构建会下载 Cargo.lock 中的依赖，已缓存后可加 `--offline`。构建脚本预编译着色器，字节码随程序内嵌。运行时无需原画、演示动图或 Rust 工具链。

## 复测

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

M1 采用双缓冲和发光线段着色器。桌面版使用独立的叠加窗口。详见[桌面版架构](architecture.md)和[性能与复测](performance.md)。
