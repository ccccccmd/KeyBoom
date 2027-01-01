//! Instrumentation for --music-bench only. No loopback, microphone or other
//! process data. The diagnostic stream alone is muted before Start().
use super::Pulse;
use std::{
    sync::{Arc, Mutex},
    time::Instant,
};
use windows::{
    core::Result,
    Win32::{
        Media::Audio::{IAudioClient, IAudioClock, IAudioStreamVolume},
        System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
    },
};

#[derive(Default)]
pub(crate) struct Data {
    pub rate: u32,
    pub frames: u32,
    pub driver_us: i64,
    pub starts: u32,
    pub parks: u32,
    pub writes: u64,
    pub errors: u32,
    pub records: Vec<Reading>,
    pub fill: u32,
    pub period: u32,
    pub empty: u32,
}
#[derive(Clone, Default)]
pub(crate) struct Probe(pub Arc<Mutex<Data>>);

#[derive(Clone, Copy)]
pub(crate) struct Reading {
    pub charge: u8,
    pub write_us: f64,
    pub play_us: f64,
    pub split_delta_us: Option<f64>,
}
struct Pending {
    note: Pulse,
    frame: u64,
    delay: u32,
    write_us: f64,
}
pub(super) struct Meter {
    probe: Probe,
    clock: IAudioClock,
    hz: f64,
    qpc_hz: f64,
    rate: f64,
    cursor: u64,
    pending: Vec<Pending>,
}
impl Meter {
    pub(super) unsafe fn open(
        probe: Probe,
        client: &IAudioClient,
        rate: u32,
        frames: u32,
        fill: u32,
        period: u32,
    ) -> Result<Self> {
        let vol: IAudioStreamVolume = client.GetService()?;
        for i in 0..vol.GetChannelCount()? {
            vol.SetChannelVolume(i, 0.)?;
        }
        let clock: IAudioClock = client.GetService()?;
        let hz = clock.GetFrequency()? as f64;
        let mut frequency = 0;
        QueryPerformanceFrequency(&mut frequency)?;
        let mut data = probe.0.lock().unwrap();
        data.rate = rate;
        data.frames = frames;
        data.fill = fill;
        data.period = period;
        data.driver_us = client.GetStreamLatency()? / 10;
        data.records.reserve(512);
        drop(data);
        Ok(Self {
            probe,
            clock,
            hz,
            qpc_hz: frequency as f64,
            rate: rate as f64,
            cursor: 0,
            pending: Vec::with_capacity(64),
        })
    }
    pub(super) fn empty_callback(&self) {
        self.probe.0.lock().unwrap().empty += 1;
    }
    pub(super) fn mark(&mut self, note: Pulse, delay: u32) {
        // The attack starts at offset 0 with zero amplitude. Count the
        // following sample as the first possible nonzero contribution.
        self.pending.push(Pending {
            note,
            frame: self.cursor + 1,
            delay,
            write_us: -1.,
        });
    }
    pub(super) fn write(&mut self, n: u32) {
        let now = Instant::now();
        for p in self
            .pending
            .iter_mut()
            .rev()
            .take_while(|p| p.write_us < 0.)
        {
            p.write_us = now.saturating_duration_since(p.note.at).as_secs_f64() * 1e6;
        }
        let mut data = self.probe.0.lock().unwrap();
        if self.cursor == 0 {
            data.starts += 1;
        }
        data.writes += 1;
        self.cursor += n as u64;
    }
    pub(super) fn park(&mut self) {
        self.cursor = 0;
        let mut data = self.probe.0.lock().unwrap();
        data.errors += self.pending.len() as u32;
        self.pending.clear();
        data.parks += 1;
    }
    pub(super) unsafe fn update(&mut self) -> Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let mut pos = 0;
        let mut stamp = 0;
        self.clock.GetPosition(&mut pos, Some(&mut stamp))?;
        if pos == 0 || stamp == 0 {
            return Ok(());
        }
        let mut ticks = 0;
        QueryPerformanceCounter(&mut ticks)?;
        let now = Instant::now();
        // WASAPI reports the QPC timestamp in 100-ns units. Interpolate
        // back from the observed device position, not from buffer capacity.
        let lag = ticks as f64 / self.qpc_hz - stamp as f64 * 1e-7;
        let played = pos as f64 / self.hz;
        let mut data = self.probe.0.lock().unwrap();
        self.pending.retain(|p| {
            let mark = p.frame as f64 / self.rate;
            let delay = p.delay as f64 / self.rate;
            if played < mark + delay {
                return true;
            }
            let play_us =
                (now.saturating_duration_since(p.note.at).as_secs_f64() - lag - (played - mark))
                    * 1e6;
            if play_us + 100. < p.write_us {
                data.errors += 1;
            }
            let split_delta_us = p.note.split.map(|instant| {
                play_us + delay * 1e6
                    - instant.saturating_duration_since(p.note.at).as_secs_f64() * 1e6
            });
            data.records.push(Reading {
                charge: p.note.charge,
                write_us: p.write_us,
                play_us,
                split_delta_us,
            });
            false
        });
        Ok(())
    }
}
