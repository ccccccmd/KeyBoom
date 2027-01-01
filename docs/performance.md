# Idle memory and first-hit latency · 静置内存与首击延迟

## M2.6.1 · 雷霆贯峰与帧间等待

Windows x64 · Core i7-1360P · 16 logical processors · Iris Xe · 60 Hz · D3D11 Release · WASAPI 48 kHz。使用默认大小、标准力度、100% 不透明度和默认音量。

| 指标 | M2.6 | M2.6.1 |
| --- | --- | --- |
| 日常版静音托盘，私有工作集 | 16.84–16.89 MiB | 16.50–16.55 MiB |
| 日常版开声托盘，私有工作集 | 17.00–17.05 MiB | 16.75–16.81 MiB |
| 每秒 5 击，提交延迟 P95 | 7.74 ms | 0.34 ms |
| 每秒 10 击，提交延迟 P95 | 16.95 ms | 0.27 ms |
| 持续敲击，进程 CPU 占整机比例 | 0.092%–0.171% | 0.073%–0.085% |
| 96 次变速敲击，音频 P95 | 29.52 ms | 29.78 ms |
| 4 次回收后首击，画面提交 | 0.70–2.47 ms | 0.58–1.51 ms |
| 4 次回收后首击，音频播放 | 11.30–18.91 ms | 13.62–19.95 ms |

日常版关闭全局触发，分别将静音和开启律动的面板收进托盘。等待 12 秒后每隔 10 秒读取一次进程私有工作集，各 7 个样本。软件体积为 5,042,176 字节。图集仍为 96 格，BC3 数据为 3.96 MiB。

诊断版使用隐藏画布、合成敲击和独立静音 WASAPI 输出流。连续输入的两段各 16 秒，分别提交 80/80 和 160/160 次敲击，每段均调用 Present 961 次。计时从注入敲击到调用 Present 之前。首次冷启动提交用时 5.25 ms。使用单次高精度计时器和指令事件后，敲击可以唤醒渲染线程。帧数和延迟反映程序提交，不代表显示器实际刷新或出光。

音频以 Windows 播放时钟为准，不含真实键盘、扬声器等硬件延迟。完整测试取得 357/357 个音头，P50 为 26.29 ms，P95 为 29.29 ms，最慢 29.98 ms，播放期间缓冲耗尽 0 次。单独的 F7 短测记录到 64 次提交、64 个音头、4 次爆裂。重拍相对预定起爆时间的最大绝对偏差为 0.624 ms。不同刷新率、驱动、设备和系统负载可能改变结果。

## M2.6 · 裂峰 64 连击

Windows x64 · Core i7-1360P · 16 logical processors · Iris Xe · 60 Hz · D3D11 Release · WASAPI shared mode, 48 kHz

| 场景 | 实测结果 |
| --- | --- |
| 日常版静音收进托盘 | 私有工作集 16.84–16.89 MiB |
| 日常版开启律动收进托盘 | 私有工作集 17.00–17.05 MiB |
| 连续 5 击/秒，16 秒 | 80/80 次提交，进程占整机 CPU 0.171%，画面提交 P95 7.74 ms |
| 连续 10 击/秒，16 秒 | 160/160 次提交，进程占整机 CPU 0.092%，画面提交 P95 16.95 ms |
| 96 次变速敲击 | 音频播放 P95 29.52 ms，最慢 30.04 ms |
| 四次回收画布后恢复 | 首击到画面提交前 0.70–2.47 ms，到音频播放时钟 11.30–18.91 ms |
| F7 完整演示 | 64/64 次提交，64/64 个音头，4 次爆裂，音频播放 P95 28.14 ms |

托盘实测使用带图标的日常版，关闭全局触发。每种状态等待 12 秒后采样 60 秒，每 10 秒一次。两段的累计进程 CPU 时间分别增加 15.62 ms 和 0 ms，折合整机占用均低于 0.002%。这里列出进程私有工作集，不含共享页与显存。图集从 64 格增至 96 格，BC3 纹理数据从 2.64 MiB 增至 3.96 MiB，试用版程序从 3,637,760 增至 5,028,352 字节。

完整测试用 `--music-bench` 在隐藏画布和独立静音输出流中注入 357 次合成敲击。最终版本记录到 357 个音头，播放 P50 23.25 ms、P95 28.56 ms、最慢 30.11 ms。播放中缓冲耗尽 0 次。另用 `--music-quick` 验证 F7。四次重拍与预定起爆时间的最大绝对偏差为 0.295 ms。计时不含实际键盘、扬声器和显示器延迟。画面提交延迟截至调用 Present 之前。

初测时也在编译，播放期间出现过一次缓冲耗尽。这次测试的音频 P95 为 40.69 ms。排查发现，扩大后的缓冲会保留到关闭律动。改动前单独重测的 P95 为 28.21 ms，未再次耗尽。现在只在本段播放中保留扩大的缓冲，音频流停止并重置后恢复初始填充量。未在高负载下强制重现耗尽，不能保证所有环境下都低于 30 ms。

`peak_clip` 对 16、32 和 64 击共 1,200 帧 D3D11 输出检查了透明度、四边覆盖、粒子溢出和末帧清空。回收画布再恢复的像素对照通过。

## M2.5 · 电子律动试用版

Windows x64 · Core i7-1360P · 16 logical processors · Iris Xe · 60 Hz · D3D11 Release · WASAPI shared mode, 48 kHz

### Tray idle · 托盘静置

The normal desktop build used **16.29–16.32 MiB** of private working set with sound off and **16.50–16.58 MiB** with electronic rhythm enabled. Global effects were off throughout.

日常版在屏幕外绘制一次面板，再通过关闭消息收进托盘。先测默认静音，再在同一进程开启电子律动，不播放声音。每次等 12 秒后开始测量，每隔 10 秒取样一次，共 7 个样本。两段进程 CPU 计时均无可测增量。计时有精度限制。

| 模式 | 私有工作集 MiB | 私有提交量 MiB | 总工作集 MiB |
|---|---:|---:|---:|
| 默认静音 | 16.29–16.32 | 28.30–28.36 | 48.43–48.47 |
| 电子律动待机 | 16.50–16.58 | 28.54–28.70 | 49.74–49.80 |

### Audio latency · 音频延迟

The diagnostic build used a private, muted output stream. Latency runs from a synthetic hit to the first attack sample at the WASAPI playback clock. Physical keyboard input, speaker output and Bluetooth latency are outside this measurement.

两次独立运行 `--music-bench`。设备缓冲容量 1,056 帧，共享周期 480 帧，目标填充 492 帧。开启时从请求到检测到设备就绪分别用时 **44.75 和 42.51 ms**。下表从就绪后注入合成敲击开始计时。写入时间截至 `ReleaseBuffer` 返回。播放时间使用 `IAudioClock` 的设备位置和对应的性能计数器时间戳，按首个音头的采样帧位置插值。F3 每击从渲染器生成演示事件时开始计时。分位数按两轮合并样本的最近秩计算。

| 场景 | 样本数 | 写入 P95 ms | 播放 P50 ms | 播放 P95 ms | 最慢 ms |
|---|---:|---:|---:|---:|---:|
| 输出设备就绪后首击 | 2 | 0.63 | — | — | 17.02 |
| 每秒 5 击 | 160 | 7.51 | 20.82 | 25.59 | 25.69 |
| 每秒 10 击 | 320 | 7.41 | 24.50 | 25.62 | 25.69 |
| 间隔 63–193 ms 变速敲击 | 192 | 10.95 | 25.09 | 29.48 | 29.94 |
| F3 预览 | 32 | 10.97 | 28.64 | 29.78 | 29.80 |
| 画布回收后首击 | 8 | 1.90 | 16.92 | 19.82 | 19.82 |

每轮以每秒 5 击和 10 击各持续 16 秒。开启律动并绘制裂峰的进程 CPU 占整机 **0.10%–0.19%**，按 16 个逻辑处理器折算。固定节拍容易与音频周期对齐，另测 96 次变速敲击，再播放一轮 F3。44 次重拍对预定劈山时刻的最大绝对偏差为 0.62 ms，未测显示器实际出光时刻。

两轮合计 **714/714** 个合成音头均取得有效时钟读数，整体 P50 为 24.94 ms，P95 为 28.89 ms，最慢 29.94 ms。测试中未观测到播放中缓冲耗尽。若遇到输出缓冲耗尽，程序会调大填充量，延迟可能增加。该结果只代表这台机器本次运行。

两轮分别经过四次静置和唤醒。每次都验证画布已回收、音频流已停止。各轮第一次回收后再等 60 秒，后续三次各等 2 秒。等待期间音频写入和画面提交均为零，进程 CPU 计时未增加。播放后的诊断进程静置私有工作集为 14.22–14.25 MiB。恢复后，从合成敲击到画面提交前需 0.46–2.78 ms，到音频播放时钟需 12.36–19.82 ms。

诊断进程使用隐藏画布，未注册全局输入。运行时只将测试流各声道音量设为零，不改变系统音量，也不录音。测试不包含真实前台检查、键盘硬件和扬声器的延迟。不同设备、驱动、蓝牙链路和系统负载都可能影响结果。静置内存请以日常版的托盘测试为准。复测步骤见 [BUILD.md](../BUILD.md)。

## M2.4 · 裂峰觉醒

Windows x64 · Core i7-1360P · 16 logical processors · Iris Xe · 60 Hz · D3D11 Release

The normal preview was painted offscreen and minimized to the tray with global effects off. Two 60-second runs measured **16.11–16.29 MiB** of private working set. The process CPU time counter did not advance during either run.

日常版在屏幕外绘制面板，按关闭消息收进托盘，全局特效保持关闭。收起 12 秒后开始采样，两次各测约 60 秒，每次取 7 个样本。私有工作集 **16.11–16.29 MiB**，私有提交量 28.04–28.22 MiB，总工作集 48.22–48.47 MiB。三者口径不同，不能相加。两次进程 CPU 计时都没有增加。

### First hit · 首击

Four fresh diagnostic processes each ran a single initial hit, 60 normal hits, 80 fast hits and a wake after 15 seconds idle. All 568 synthetic hits reached submission. The slowest first hit in a new process took **41.863 ms**. The slowest wake in these four runs took **1.539 ms**. Timing ends immediately before `Present` and excludes physical keyboard, message delivery, foreground checks and display refresh.

短测使用最终代码的独立诊断版，每次重新启动。开始和唤醒各 1 击，中间每秒 5 击测 12 秒、每秒 10 击测 8 秒。四轮共 568 个合成敲击全部提交。首次启动样本从设备初始化完成后的首个合成敲击算起，未计入启动过程。恢复样本在画布回收后采集。所有轮次的 15 秒静置期间均无重绘，进程 CPU 计时没有增加。

| Run · 轮次 | First · 首次提交 ms | Wake · 恢复提交 ms | Return · 恢复返回 ms | Idle private · 静置私有工作集 MiB |
|---|---:|---:|---:|---:|
| 1 | 41.863 | 0.681 | 0.871 | 14.26 |
| 2 | 1.921 | 1.539 | 1.830 | 13.69 |
| 3 | 1.737 | 1.234 | 1.562 | 13.59 |
| 4 | 4.197 | 0.622 | 0.733 | 13.64 |

第一次启动时有一次超过 40 ms，后三轮没有复现。恢复首击的 10 ms 目标只适用于画布回收后的合成敲击至提交前。以上结果不能代表物理按键到屏幕点亮的延迟。

### Repeated idle and wake · 连续 20 轮静置与恢复

One process submitted 2,100 synthetic typing events and 20 wake events over about 10 min 20 s. Each round used 14 seconds of typing, 5 seconds for the last effect to clear and 12 seconds of idle time. All 20 canvas releases and wakes succeeded with zero idle frame submissions. The idle private working set ranged from 14.57–14.65 MiB. Wake submission time was 1.115 ms at P50 and 2.087 ms at P95.

[长测](architecture.md)在同一诊断进程里交替模拟每秒 5 击和 10 击。隐藏画布使用桌面渲染路径，面板绘制一次后释放图像缓存。长测在最后一处极端连击修正前启动，该修正处理 783 毫秒内再次蓄满 16 击的情况。两档测试速度都不会触发这条分支。最终代码另做了上面的四轮短测和每 30 毫秒一击的衔接测试。

| Rate · 每秒击数 | Rounds · 轮次 | CPU 平均 | CPU 最高轮均 | 进程 3D 平均 | 提交帧/秒 | 各轮提交 P95 范围 ms | 单次最长 ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| 5 | 10 | 0.046% | 0.091% | 2.60% | 59.97 | 6.89–17.21 | 53.26 |
| 10 | 10 | 0.046% | 0.140% | 2.69% | 60.00 | 16.35–17.07 | 21.44 |

- 2,100 个持续敲击和 20 个恢复敲击全部提交。无排队丢弃、过期或同帧合并。20 次画布回收均成功，静置约 240 秒内零重绘，进程 CPU 计时增加 0.000 ms。
- 恢复首击提交前 P50 / P95 / 最大为 **1.115 / 2.087 / 3.809 ms**。计入 Present 返回的最长用时为 4.736 ms。连续打字时的延迟另列在表中，包含等待上一次提交的时间。
- 20 轮静置私有工作集为 14.57–14.65 MiB，首尾为 14.65 和 14.61 MiB。私有提交量为 25.53–25.69 MiB，进程句柄首尾为 211 和 208。该时段未观察到持续增长。
- CPU 按整机 16 个逻辑处理器归一。进程 3D 活动使用约每秒一次的 Windows 计数器，取各输入阶段开始 1.25 秒后至当轮输入结束的样本。共享显存中位数在持续输入时约 10.89 MiB，回收画布后约 10.02 MiB。显存与进程工作集不能直接相加。
- 结果仅代表上述机器。测试时有其他本地任务运行。本次长测未覆盖跨应用输入和可见桌面合成。诊断模式不订阅键盘活动。

## Earlier preview · 早期裂峰桌面预览

The standard build stayed in the tray for 66.45 s with global effects off. Six samples showed a private working set of 26.16–26.21 MiB. The process CPU counter did not advance. At the end, total working set was 58.41 MiB and private commit was 47.22 MiB. These memory figures overlap. Six process-specific snapshots found no TCP or UDP endpoints. Snapshot checks cannot rule out transient connections.

日常版关闭全局特效后，分别用两个标题栏按钮和系统关闭消息收起面板。进程仍在运行。托盘静置 66.45 秒，6 次采样的私有工作集为 26.16–26.21 MiB。进程 CPU 计时未增加。结束时总工作集为 58.41 MiB，私有提交量为 47.22 MiB，三种口径不能相加。按该进程采样 6 次，未发现 TCP 或 UDP 端点。快照无法排除采样间隔内的短暂连接。

The separate [diagnostic build](architecture.md) ran four times using paired synthetic activity notifications and a hidden canvas. Each run delivered 60/60 normal and 80/80 fast hits, with zero queue drops, stale events or merged hits. No idle frames were submitted.

另用诊断版进行四轮隐藏画布测试。合成通知每对相隔 40 毫秒，经过与桌面版相同的敲击配对逻辑。每轮普通速度每秒 5 击，快速每秒 10 击。合计 560 击全部提交，无排队丢弃、超时或合并。每轮等尾帧结束后静置 15 秒，期间无帧提交。每轮只采一个恢复首击，样本量不足以估计尾部延迟。

| Run · 轮次 | Private idle · 静置私有工作集 | Idle CPU time · 静置 CPU 用时 | Before Present · 首击提交前 | After Present · 首击返回后 | P95 at 5/s · 普通 | P95 at 10/s · 快速 |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 24.78 MiB | 0 ms | 7.017 ms | 7.470 ms | 8.314 ms | 16.765 ms |
| 2 | 24.84 MiB | 0 ms | 5.506 ms | 6.315 ms | 5.623 ms | 16.991 ms |
| 3 | 24.80 MiB | 0 ms | 1.460 ms | 1.963 ms | 26.387 ms | 17.017 ms |
| 4 | 24.80 MiB | 0 ms | 1.094 ms | 1.479 ms | 15.415 ms | 17.556 ms |

The fourth run followed a panel shortcut alignment fix. The tray measurements and first three runs used the same activity and renderer code before that fix. The two P95 columns measure submission during continuous input. Timing starts at the synthetic event. It excludes keyboard hardware, notification delivery, foreground process checks and display refresh.

第 4 轮在修正面板快捷键表的内存对齐后复测。托盘测量和前 3 轮在修正前完成，敲击和渲染逻辑一致。末两列为连续敲击到提交前的 P95。所有延迟都从合成事件产生时计起，不包含硬件输入、Windows 通知投递、前台应用核对和显示器刷新。测试期间机器上还有其他任务运行。

## M2.1 baseline · 早期画布策略对比

The desktop preview keeps its D3D11 device and releases the drawing surface ten seconds after the last clear. On the test machine, this saved about **16.53 MiB of shared GPU memory**. The private working set stayed near 21 MiB. Use `--keep-canvas` to compare the always-resident surface.

桌面版清屏十秒后回收画布，保留显卡设备。实测主要降低了共享显存，进程私有工作集仍在 21 MiB 左右。使用 `--keep-canvas` 可对照常驻模式。

## Method · 测试条件

Windows 11 x64, Core i7-1360P, Iris Xe, 1920 × 1080 at 60 Hz. The M2.1 Release build used synthetic edit events and a hidden DirectComposition surface. Each policy was measured once after 60 seconds of idle time and 29 more times with a shorter wait. The accelerated runs used a 180 ms release timeout. Times end just before the first Present call containing the hit.

测试使用 M2.1 的 Release 构建、合成编辑事件和隐藏画布。每组先完整静置 60 秒一次，再将回收等待缩短到 180 毫秒，额外测 29 次。私有工作集取长静置结束时的进程读数，共享显存取最后 30 秒的中位数。两种内存指标不能直接相加。延迟从合成事件产生计到首次包含该击的 Present 调用前。

| Policy · 策略 | Private · 私有工作集 | Shared GPU · 共享显存 | First hit after 60 s · 首击 | Accelerated P95 · 短等待 | Submitted · 提交 |
|---|---:|---:|---:|---:|---:|
| Keep canvas · 常驻 | 21.43 MiB | 24.08 MiB | 0.371 ms | 0.448 ms | 30/30 |
| **Release canvas · 回收画布** | **21.42 MiB** | **7.55 MiB** | **1.393 ms** | **2.481 ms** | **30/30** |
| Release and trim · 额外清理缓存 | 21.44 MiB | 7.58 MiB | 0.944 ms | 3.785 ms | 30/30 |
| Release device · 释放设备 | 3.33 MiB | — | timed out | — | 0/30 |

All four policies made zero idle frame submissions. Recreating the device took 236.747 ms after the long hold, exceeding the 120 ms event lifetime. Missing GPU counters and dropped hits have no latency or memory value in the table. These measurements exclude panel repainting, foreground app checks, visible desktop composition and physical key-to-display latency.

四组在长静置期间均为零提交。完整释放设备后，长静置恢复需要 236.747 毫秒，超过事件的 120 毫秒时限。缺测和超时项留空。此实验不覆盖面板重绘、真实前台应用的审核、可见桌面合成或物理按键到屏幕发光的时间。

## Reproduce · 复测

Follow the [build and test instructions](../BUILD.md). The full run writes local CSV files under `measurements/`. When comparing results, report the policy, GPU, display settings, timing boundaries and failed submissions.

参见[构建与测试说明](../BUILD.md)。完整复测会在本地 `measurements/` 下生成 CSV。比较结果时请注明使用的策略、显卡、显示设置、计时范围和漏击数。
