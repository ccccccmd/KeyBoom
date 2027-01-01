//! The input queue passes only a Rift Peak charge and animation timing.
//! COM, the mix buffer and the score belong exclusively to the output thread.
mod score;
#[cfg(feature = "diagnostics")]
pub(crate) mod timing;

use score::Score;
use std::{
    sync::{
        atomic::{AtomicU64, AtomicU8, Ordering},
        mpsc::{self, Receiver, SyncSender},
        Arc,
    },
    time::{Duration, Instant},
};
use windows::{
    core::{Error, Interface, Result, GUID},
    Win32::{
        Foundation::{CloseHandle, E_FAIL, HANDLE, WAIT_OBJECT_0},
        Media::Audio::*,
        System::{
            Com::*,
            Threading::{CreateEventW, WaitForSingleObject},
        },
    },
};

#[derive(Clone, Copy)]
pub(crate) struct Pulse {
    pub at: Instant,
    pub charge: u8,
    pub finale: crate::fx::Finale,
    pub split: Option<Instant>,
}

pub(crate) struct Player {
    tx: SyncSender<(u64, Pulse)>,
    generation: Arc<AtomicU64>,
    volume: Arc<AtomicU8>,
}

impl Player {
    pub(crate) fn new(
        failed: impl FnOnce() + Send + 'static,
        #[cfg(feature = "diagnostics")] probe: Option<timing::Probe>,
    ) -> Option<Self> {
        let (tx, rx) = mpsc::sync_channel(32);
        let generation = Arc::new(AtomicU64::new(0));
        let token = generation.clone();
        let volume = Arc::new(AtomicU8::new(100));
        let level = volume.clone();
        std::thread::Builder::new()
            .name("KeyBoom audio".into())
            .spawn(move || {
                let result = unsafe {
                    CoInitializeEx(None, COINIT_MULTITHREADED)
                        .ok()
                        .and_then(|_| {
                            let result = output(
                                &level,
                                rx,
                                &token,
                                #[cfg(feature = "diagnostics")]
                                probe,
                            );
                            CoUninitialize();
                            result
                        })
                };
                if let Err(err) = result {
                    #[cfg(feature = "diagnostics")]
                    eprintln!("Audio output failed: {err}");
                    #[cfg(not(feature = "diagnostics"))]
                    let _ = err;
                    if token.load(Ordering::Acquire) != u64::MAX {
                        failed();
                    }
                }
            })
            .ok()?;
        Some(Self {
            tx,
            generation,
            volume,
        })
    }
    pub(crate) fn volume(&self, percent: u8) {
        self.volume.store(percent.min(100), Ordering::Relaxed);
    }
    pub(crate) fn push(&self, note: Pulse) {
        let _ = self
            .tx
            .try_send((self.generation.load(Ordering::Acquire), note));
    }
    pub(crate) fn reset(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.generation.store(u64::MAX, Ordering::Release);
    }
}

struct Signal(HANDLE);
impl Drop for Signal {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

unsafe fn output(
    volume: &AtomicU8,
    rx: Receiver<(u64, Pulse)>,
    token: &AtomicU64,
    #[cfg(feature = "diagnostics")] probe: Option<timing::Probe>,
) -> Result<()> {
    // Drop the client before closing its borrowed event.
    let signal = Signal(CreateEventW(None, false, false, None)?);
    let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
    let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
    let mix = client.GetMixFormat()?;
    let format = *mix;
    let channels = usize::from(format.nChannels);
    let rate = format.nSamplesPerSec;
    let is_float = format.wFormatTag == 3
        || (format.wFormatTag == 0xfffe && format.cbSize >= 22 && {
            let sub = (*mix.cast::<WAVEFORMATEXTENSIBLE>()).SubFormat;
            sub == GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71)
        });
    let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_NOPERSIST;
    let mut period = 0i64;
    client.GetDevicePeriod(Some(&mut period), None).ok();
    let mut period_frames = (period.max(0) as u64 * rate as u64).div_ceil(10_000_000) as u32;
    let init = if is_float
        && format.wBitsPerSample == 32
        && (1..=32).contains(&channels)
        && format.nBlockAlign as usize == channels * 4
        && (8000..=192000).contains(&rate)
    {
        // Ask for a short shared quantum when available. Drivers can keep a
        // longer system period or lock it to another application's stream.
        let short = client.cast::<IAudioClient3>().and_then(|v3| {
            let (mut default, mut unit, mut min, mut max) = (0, 0, 0, 0);
            v3.GetSharedModeEnginePeriod(mix, &mut default, &mut unit, &mut min, &mut max)?;
            if unit == 0 || min > max || max == 0 {
                return Err(Error::from_hresult(E_FAIL));
            }
            let size = (rate.div_ceil(250).div_ceil(unit) * unit).clamp(min, max);
            v3.InitializeSharedAudioStream(flags, size, mix, None)?;
            period_frames = size;
            Ok(())
        });
        short.or_else(|_| client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 0, 0, mix, None))
    } else {
        Err(Error::from_hresult(E_FAIL))
    };
    CoTaskMemFree(Some(mix.cast()));
    init?;
    client.SetEventHandle(signal.0)?;
    let render: IAudioRenderClient = client.GetService()?;
    let capacity = client.GetBufferSize()?;
    // Shared rendering consumes a whole period per callback. Keep a small
    // remainder to detect a missed callback. On shorter periods allow more
    // slack for jitter. If the queue empties, use the full endpoint buffer.
    let initial_fill = if period_frames == 0 {
        capacity
    } else {
        let reserve = if period_frames >= rate / 125 {
            rate / 4000
        } else {
            rate / 500
        };
        capacity.min(period_frames + reserve)
    };
    let mut fill = initial_fill;
    let mut score = Score::new(rate);
    #[cfg(feature = "diagnostics")]
    let mut meter = probe
        .map(|p| timing::Meter::open(p, &client, rate, capacity, fill, period_frames))
        .transpose()?;
    let mut running = false;
    let mut gain = 1.;
    let mut generation = 0;
    let mut queued = None;
    loop {
        if running {
            if WaitForSingleObject(signal.0, 500) != WAIT_OBJECT_0 {
                return Err(Error::from_hresult(E_FAIL));
            }
            #[cfg(feature = "diagnostics")]
            if let Some(m) = &mut meter {
                m.update()?;
            }
        } else if queued.is_none() {
            // The stream is stopped: no device callbacks, polling or timer.
            let Ok(msg) = rx.recv() else { break };
            queued = Some(msg);
        }
        let current = token.load(Ordering::Acquire);
        if current == u64::MAX {
            break;
        }
        if generation != current || score.quiet() {
            if running {
                client.Stop()?;
                client.Reset()?;
                // Extra buffering protects this uninterrupted performance.
                // A fresh stream can start at low latency again without
                // dropping audio or draining a live queue.
                fill = initial_fill;
                running = false;
                #[cfg(feature = "diagnostics")]
                if let Some(m) = &mut meter {
                    m.park();
                }
            }
            score.reset();
            generation = current;
        }
        let padding = client.GetCurrentPadding()?;
        if running && padding == 0 {
            fill = capacity;
            #[cfg(feature = "diagnostics")]
            if let Some(m) = &mut meter {
                m.empty_callback();
            }
        }
        let frames = fill.saturating_sub(padding);
        if frames == 0 {
            continue;
        }
        for _ in 0..32 {
            let Some((id, note)) = queued.take().or_else(|| rx.try_recv().ok()) else {
                break;
            };
            // A reset may race this drain. Keep the first pulse of the new
            // generation for the next callback instead of dropping it.
            if id > generation {
                queued = Some((id, note));
                break;
            }
            if id != generation || note.at.elapsed() > Duration::from_millis(120) {
                continue;
            }
            // Leave a short lead for the shared device buffer. Never quantize input.
            let delay = note.split.map_or(0, |time| {
                let lead =
                    Duration::from_secs_f64((fill as f64 + period_frames as f64) / rate as f64);
                let left = time
                    .saturating_duration_since(Instant::now())
                    .saturating_sub(lead);
                (left.as_secs_f32() * rate as f32) as u32
            });
            score.hit(note.charge, note.split.map(|_| delay), note.finale);
            #[cfg(feature = "diagnostics")]
            if let Some(m) = &mut meter {
                m.mark(note, delay);
            }
        }
        if score.quiet() {
            continue;
        }
        let ptr = render.GetBuffer(frames)?;
        // GetMixFormat guarantees interleaved f32 with the stride checked above.
        let data = std::slice::from_raw_parts_mut(ptr.cast::<f32>(), frames as usize * channels);
        let target = volume.load(Ordering::Relaxed) as f32 / 100.;
        if !running {
            gain = target;
        }
        let slope = (target - gain) / frames as f32;
        for frame in data.chunks_exact_mut(channels) {
            gain += slope;
            let [left, right] = score.sample().map(|v| v * gain);
            if channels == 1 {
                frame[0] = (left + right) * 0.5;
            } else {
                frame[0] = left;
                frame[1] = right;
                frame[2..].fill(0.);
            }
        }
        gain = target;
        let cancelled = token.load(Ordering::Acquire) != generation;
        render.ReleaseBuffer(
            frames,
            if cancelled {
                AUDCLNT_BUFFERFLAGS_SILENT.0 as u32
            } else {
                0
            },
        )?;
        #[cfg(feature = "diagnostics")]
        if let Some(m) = &mut meter {
            m.write(frames);
        }
        if !running {
            client.Start()?;
            running = true;
        }
    }
    if running {
        client.Stop()?;
        #[cfg(feature = "diagnostics")]
        if let Some(m) = &mut meter {
            m.park();
        }
    }
    Ok(())
}

// Sample offsets shared by the offline WAV and D3D11 preview, at 48 kHz.
#[cfg(test)]
pub(crate) fn audition_hits() -> [u32; 64] {
    std::array::from_fn(|n| 8_000 + n as u32 * 6_000)
}
