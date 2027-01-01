# Idle memory and first-hit latency · 静置内存与首击延迟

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
