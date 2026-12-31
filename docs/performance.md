# Idle memory and first-hit latency · 静置内存与首击延迟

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
