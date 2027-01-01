use crate::{
    fx::{Peak, Scene, Theme},
    gpu::Gpu,
    guard::Foreground,
    input::{Hit, Input, DEMO},
};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError},
        Arc,
    },
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{IsWindowVisible, ShowWindowAsync, SW_HIDE, SW_SHOWNOACTIVATE},
};

const INTERVAL: Duration = Duration::from_millis(150);
const MAX_AGE: Duration = Duration::from_millis(120);
pub const CANVAS_IDLE: Duration = Duration::from_secs(10);

// The desktop demo uses a fixed score, independent of the real keyboard.
// Time zero is the first frame so even a cold device keeps all eight hits.
struct Playback {
    start: Instant,
    trigger: Instant,
    theme: Theme,
    next: usize,
    input: Input,
    epoch: u64,
}
impl Playback {
    fn new(theme: Theme, trigger: Instant, epoch: u64) -> Self {
        Self {
            start: Instant::now(),
            trigger,
            theme,
            epoch,
            next: 0,
            input: Input::new(),
        }
    }
    fn len(&self) -> usize {
        if self.theme == Theme::Peak {
            16
        } else {
            DEMO.len()
        }
    }
    fn due(&mut self, now: Instant) -> Option<(Event, Instant)> {
        if self.next >= self.len() {
            return None;
        }
        let key = DEMO[self.next % DEMO.len()];
        let offset = INTERVAL * self.next as u32;
        let due = self.start + offset;
        if now < due {
            return None;
        }
        let at = if self.next == 0 { self.trigger } else { due };
        self.next += 1;
        let mut hit = self.input.tap(key, offset)?;
        if self.theme == Theme::Peak {
            hit.from = None;
            hit.burst = self.next == self.len();
        }
        Some((
            Event {
                hit,
                at: now,
                theme: self.theme,
                epoch: self.epoch,
                foreground: None,
            },
            at,
        ))
    }
}

#[derive(Clone, Copy)]
struct Event {
    hit: Hit,
    at: Instant,
    theme: Theme,
    epoch: u64,
    foreground: Option<Foreground>,
}

impl Event {
    fn valid_at(&self, epoch: u64, now: Instant) -> bool {
        self.epoch == epoch && now.saturating_duration_since(self.at) <= MAX_AGE
    }
}

#[derive(Default, Debug)]
pub struct Stats {
    pub init_us: u128,
    pub frames: u64,
    pub clears: u64,
    pub late: u64,
    pub merged: u64,
    pub reduced: u64,
    pub overflow: u64,
    pub peak: usize,
    // This collection is populated only by the isolated synthetic run.
    pub submit_us: Vec<u32>,
    pub demo_arcs: u32,
    pub demo_bursts: u32,
    pub first_us: Vec<u32>,
    pub parks: u32,
    pub park_us: u128,
    pub resume_us: u128,
    pub returned_us: Vec<u32>,
}

enum Command {
    Hit(Event),
    Play(Theme, Instant, u64),
    Resize(u32, u32),
    Reset,
    Enable,
    Release,
    CanvasIdle(Option<Duration>, bool),
    #[cfg(feature = "diagnostics")]
    PartialUpdates(bool),
    Sample(SyncSender<Stats>),
}

#[derive(Clone)]
pub struct Pipe {
    tx: SyncSender<Command>,
    epoch: Arc<AtomicU64>,
}
impl Pipe {
    pub(crate) fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::Acquire)
    }
    pub(crate) fn guarded(
        &self,
        hit: Hit,
        at: Instant,
        theme: Theme,
        epoch: u64,
        foreground: Foreground,
    ) {
        let _ = self.tx.try_send(Command::Hit(Event {
            hit,
            at,
            theme,
            epoch,
            foreground: Some(foreground),
        }));
    }
    pub fn play(&self, theme: Theme) -> bool {
        self.tx
            .try_send(Command::Play(
                theme,
                Instant::now(),
                self.epoch.load(Ordering::Acquire),
            ))
            .is_ok()
    }
    // A panel tap conveys timing only, independent of the key pressed.
    pub fn tap_peak(&self) -> bool {
        let now = Instant::now();
        self.send(crate::guard::Rhythm::default().next(now), now, Theme::Peak)
    }
    pub fn resize(&self, w: u32, h: u32) -> bool {
        self.tx.try_send(Command::Resize(w, h)).is_ok()
    }
    pub fn send(&self, hit: Hit, at: Instant, theme: Theme) -> bool {
        let epoch = self.epoch.load(Ordering::Acquire);
        self.tx
            .try_send(Command::Hit(Event {
                hit,
                at,
                theme,
                epoch,
                foreground: None,
            }))
            .is_ok()
    }
    pub fn clear(&self) {
        self.epoch.fetch_add(1, Ordering::AcqRel);
        let _ = self.tx.try_send(Command::Reset);
    }
    pub fn enable(&self) -> bool {
        self.tx.send(Command::Enable).is_ok()
    }
    pub fn release(&self) -> bool {
        self.tx.send(Command::Release).is_ok()
    }
    pub fn canvas_idle(&self, delay: Option<Duration>, trim: bool) -> bool {
        self.tx.send(Command::CanvasIdle(delay, trim)).is_ok()
    }
    #[cfg(feature = "diagnostics")]
    pub(crate) fn partial_updates(&self, enabled: bool) -> bool {
        self.tx.send(Command::PartialUpdates(enabled)).is_ok()
    }
    pub fn sample(&self) -> Option<Stats> {
        let (s, r) = mpsc::sync_channel(1);
        self.tx.send(Command::Sample(s)).ok()?;
        r.recv_timeout(Duration::from_secs(10)).ok()
    }
}

pub struct Renderer {
    rx: Receiver<Command>,
    epoch: Arc<AtomicU64>,
}

pub fn channel() -> (Pipe, Renderer) {
    let (tx, rx) = mpsc::sync_channel(64);
    let epoch = Arc::new(AtomicU64::new(0));
    (
        Pipe {
            tx,
            epoch: epoch.clone(),
        },
        Renderer { rx, epoch },
    )
}

impl Renderer {
    pub fn run(self, window: HWND, bench: bool) -> windows::core::Result<()> {
        self.run_on(window, bench, None, false)
    }
    pub fn run_on(
        self,
        window: HWND,
        bench: bool,
        mut desktop: Option<(u32, u32)>,
        show_layer: bool,
    ) -> windows::core::Result<()> {
        let mut gpu: Option<Gpu> = None;
        let mut park_after = None;
        let mut trim = false;
        let mut park_at: Option<Instant> = None;
        let mut playback: Option<Playback> = None;
        let mut visible = false;
        #[cfg(feature = "diagnostics")]
        let mut partial = true;
        #[cfg(not(feature = "diagnostics"))]
        let partial = true;
        let mut scene = Scene::new();
        let mut peak = Peak::default();
        let mut hold_until: Option<Instant> = None;
        let mut stats = Stats::default();
        let mut active = Vec::<Event>::with_capacity(48);
        let mut pending = [None; 48];
        let mut dirty = false;
        let mut report: Option<SyncSender<Stats>> = None;
        loop {
            // A sample is a FIFO fence. Count the last batch before replying,
            // even if the request arrived during the same frame as a hit.
            if let Some(reply) = report.take() {
                let _ = reply.send(std::mem::take(&mut stats));
            }
            // The deadline is set by a transparent clear, never by samples or resets.
            // After one timeout the renderer blocks indefinitely until a command.
            let mut cmd = if let Some(until) = hold_until.take() {
                match self
                    .rx
                    .recv_timeout(until.saturating_duration_since(Instant::now()))
                {
                    Ok(c) => Some(c),
                    Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => None,
                }
            } else if active.is_empty() && !dirty && playback.is_none() {
                if let Some(at) = park_at {
                    match self
                        .rx
                        .recv_timeout(at.saturating_duration_since(Instant::now()))
                    {
                        Ok(c) => Some(c),
                        Err(RecvTimeoutError::Disconnected) => break,
                        Err(RecvTimeoutError::Timeout) => {
                            park_at = None;
                            if visible {
                                unsafe {
                                    let _ = ShowWindowAsync(window, SW_HIDE);
                                }
                                visible = false;
                            }
                            if park_after.is_none() {
                                continue;
                            }
                            if let Some(target) = gpu.as_mut() {
                                let start = Instant::now();
                                if target.park(trim).is_ok() {
                                    stats.park_us = start.elapsed().as_micros();
                                    stats.parks += 1;
                                } else {
                                    // Giving memory back is optional. A failed
                                    // detach must not stop normal interaction.
                                    park_after = None;
                                }
                            }
                            continue;
                        }
                    }
                } else {
                    match self.rx.recv() {
                        Ok(c) => Some(c),
                        Err(_) => break,
                    }
                }
            } else {
                None
            };
            let mut fresh = 0;
            for _ in 0..64 {
                let msg = match cmd.take().map_or_else(|| self.rx.try_recv(), Ok) {
                    Ok(msg) => msg,
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return Ok(()),
                };
                match msg {
                    Command::Play(theme, trigger, epoch) => {
                        if gpu.is_some() && epoch == self.epoch.load(Ordering::Acquire) {
                            active.clear();
                            peak = Peak::default();
                            fresh = 0;
                            playback = Some(Playback::new(theme, trigger, epoch));
                        }
                    }
                    Command::Enable | Command::Resize(..) => {
                        park_at = None;
                        if let Command::Resize(w, h) = msg {
                            desktop = Some((w, h));
                            peak = Peak::default();
                            active.clear();
                            fresh = 0;
                            playback = None;
                            drop(gpu.take());
                        }
                        let init = Instant::now();
                        gpu = Some(match desktop {
                            Some((w, h)) => Gpu::desktop(window, w, h)?,
                            None => Gpu::new(window, 960, 540)?,
                        });
                        stats.init_us = init.elapsed().as_micros();
                        if !partial {
                            gpu.as_mut().unwrap().partial_updates(false);
                        }
                        dirty = true;
                    }
                    Command::Release => {
                        peak = Peak::default();
                        park_at = None;
                        gpu = None;
                        playback = None;
                        active.clear();
                        fresh = 0;
                        dirty = false;
                    }
                    Command::CanvasIdle(delay, release_cache) => {
                        trim = release_cache;
                        park_after = delay.filter(|_| desktop.is_some());
                        park_at = None;
                    }
                    #[cfg(feature = "diagnostics")]
                    Command::PartialUpdates(enabled) => {
                        partial = enabled;
                        if let Some(target) = &mut gpu {
                            target.partial_updates(enabled);
                        }
                    }
                    Command::Reset => {
                        peak = Peak::default();
                        playback = None;
                        active.clear();
                        fresh = 0;
                    }
                    Command::Sample(reply) => {
                        if fresh != 0 {
                            report = Some(reply);
                            break;
                        }
                        let _ = reply.send(std::mem::take(&mut stats));
                    }
                    Command::Hit(event) => {
                        let epoch = self.epoch.load(Ordering::Acquire);
                        if gpu.is_none() || event.epoch != epoch {
                            continue;
                        }
                        if !event.valid_at(epoch, Instant::now()) || fresh == pending.len() {
                            stats.late += 1;
                            continue;
                        }
                        if event.theme == Theme::Peak {
                            playback = None;
                        }
                        if active.len() == active.capacity() {
                            active.remove(0);
                        }
                        active.push(event);
                        pending[fresh] = Some(event.at);
                        fresh += 1;
                    }
                }
            }
            let Some(target) = &mut gpu else { continue };
            if target.parked() {
                let epoch = self.epoch.load(Ordering::Acquire);
                if !active.iter().any(|e| e.epoch == epoch)
                    && !playback.as_ref().is_some_and(|p| p.epoch == epoch)
                {
                    active.clear();
                    playback = None;
                    continue;
                }
                let start = Instant::now();
                if target.resume().is_err() {
                    // Release the old composition target before recreating it
                    // for the same HWND. Disable further parking after recovery.
                    let (w, h) = desktop.expect("only desktop canvases can be parked");
                    drop(gpu.take());
                    gpu = Some(Gpu::desktop(window, w, h)?);
                    park_after = None;
                }
                stats.resume_us = start.elapsed().as_micros();
                // Reset, expiry or a focus change while rebuilding must invalidate
                // the triggering event. Never substitute a new timestamp for it.
                let epoch = self.epoch.load(Ordering::Acquire);
                let before = active.len();
                let restored = Instant::now();
                active.retain(|e| e.valid_at(epoch, restored));
                stats.late += (before - active.len()) as u64;
                fresh = active.len();
                for (slot, event) in pending.iter_mut().zip(&active) {
                    *slot = Some(event.at);
                }
                dirty = true;
            }
            let Some(target) = &mut gpu else { continue };
            let current = self.epoch.load(Ordering::Acquire);
            let now = Instant::now();
            let mut first = None;
            if let Some(score) = &mut playback {
                if score.epoch == current {
                    while let Some((event, due)) = score.due(now) {
                        if score.next == 1 {
                            first = Some(score.trigger);
                        }
                        stats.demo_arcs += event.hit.from.is_some() as u32;
                        stats.demo_bursts += event.hit.burst as u32;
                        if fresh == pending.len() {
                            stats.late += 1;
                            continue;
                        }
                        if active.len() == 48 {
                            active.remove(0);
                        }
                        active.push(event);
                        pending[fresh] = Some(due);
                        fresh += 1;
                    }
                }
                if score.next == score.len() || score.epoch != current {
                    playback = None;
                }
            }
            scene.strokes.clear();
            scene.overflow = 0;
            if let Some(latest) = active.last().copied().filter(|e| e.theme == Theme::Peak) {
                if latest.epoch == current {
                    for event in &active[active.len().saturating_sub(fresh)..] {
                        if event.epoch == current {
                            peak.strike(event.at);
                        }
                    }
                    // Only the current foreground window is needed for the held image.
                    active.clear();
                    active.push(latest);
                    let hold = peak.frame(&mut scene, now);
                    if playback.is_none() {
                        hold_until = hold;
                    }
                }
            } else {
                active.retain(|e| {
                    e.epoch == current
                        && now.duration_since(e.at)
                            < Duration::from_millis(if e.hit.burst { 590 } else { 365 })
                });
                if active.is_empty() && !dirty {
                    continue;
                }
                for (index, event) in active.iter().rev().enumerate() {
                    // Preserve the latest hits. Under extreme input rates keep older
                    // cores but spend no more geometry on their trails or borders.
                    let compact = index >= 6 && active.len() > 10;
                    stats.reduced += compact as u64;
                    scene.hit(
                        event.hit,
                        now.duration_since(event.at).as_secs_f32() * 1000.,
                        event.theme,
                        compact,
                    )
                }
            }
            if scene.strokes.is_empty() {
                peak = Peak::default();
                active.clear();
                fresh = 0;
            }
            if self.epoch.load(Ordering::Acquire) != current {
                dirty = true;
                continue;
            }
            stats.peak = stats.peak.max(scene.strokes.len());
            stats.overflow += scene.overflow;
            target.draw(&scene.strokes)?;
            if active
                .iter()
                .find_map(|e| e.foreground)
                .is_some_and(|f| !f.focused())
            {
                active.clear();
                peak = Peak::default();
                hold_until = None;
                fresh = 0;
                target.draw(&[])?;
            }
            if self.epoch.load(Ordering::Acquire) != current {
                dirty = true;
                continue;
            }
            let before = Instant::now();
            target.present()?;
            stats.frames += 1;
            if cfg!(feature = "diagnostics") && bench {
                let returned = Instant::now();
                if let Some(t) = first {
                    stats
                        .first_us
                        .push(before.duration_since(t).as_micros() as u32);
                }
                for time in pending[..fresh].iter().flatten() {
                    stats
                        .returned_us
                        .push(returned.duration_since(*time).as_micros() as u32);
                    stats
                        .submit_us
                        .push(before.duration_since(*time).as_micros() as u32);
                }
                stats.merged += fresh.saturating_sub(1) as u64;
            }
            // Never show an uninitialized swap chain. Recheck the epoch and
            // focus after the potentially blocking Present on a hidden window.
            if show_layer
                && !active.is_empty()
                && (!visible || (fresh != 0 && !unsafe { IsWindowVisible(window) }.as_bool()))
                && self.epoch.load(Ordering::Acquire) == current
                && active
                    .iter()
                    .filter_map(|e| e.foreground)
                    .all(|f| f.focused())
            {
                visible = unsafe { ShowWindowAsync(window, SW_SHOWNOACTIVATE) }.as_bool();
            }
            dirty = !active.is_empty();
            park_at = None;
            if !dirty {
                stats.clears += 1;
                // Leave the fully transparent, click-through layer in place
                // between bursts. One deadline also handles --keep-canvas.
                park_at = park_after
                    .or(visible.then_some(CANVAS_IDLE))
                    .map(|delay| Instant::now() + delay);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waking_never_extends_a_hit_or_revives_it_after_a_reset() {
        let at = Instant::now();
        let event = Event {
            hit: Input::new().tap(30, Duration::ZERO).unwrap(),
            at,
            theme: Theme::Storm,
            epoch: 7,
            foreground: None,
        };
        assert!(event.valid_at(7, at + Duration::from_millis(120)));
        assert!(!event.valid_at(7, at + Duration::from_micros(120001)));
        assert!(!event.valid_at(8, at + Duration::from_millis(1)));
    }
    #[test]
    fn peak_preview_gives_sixteen_contacts_and_one_release() {
        let mut p = Playback::new(Theme::Peak, Instant::now(), 1);
        for i in 0..16 {
            let (e, _) = p.due(p.start + INTERVAL * i).unwrap();
            assert_eq!((e.hit.combo, e.hit.burst), (i + 1, i == 15));
        }
        assert!(p.due(p.start + Duration::from_secs(3)).is_none());
    }
    #[test]
    fn desktop_demo_triggers_once_per_deadline() {
        let mut p = Playback::new(Theme::Blade, Instant::now(), 7);
        let start = p.start;
        for i in 0..8 {
            let due = start + INTERVAL * i;
            assert!(p.due(due - Duration::from_micros(1)).is_none());
            let (e, _) = p.due(due).unwrap();
            assert_eq!((e.hit.combo, e.hit.burst, e.epoch), (i + 1, i == 7, 7));
            assert_eq!(e.theme, Theme::Blade);
            assert!(p.due(due).is_none());
        }
        assert!(p.due(start + Duration::from_secs(30)).is_none());
    }
    #[test]
    fn invalidation_survives_full_queue() {
        let (tx, rx) = channel();
        let h = crate::input::Input::new().tap(30, Duration::ZERO).unwrap();
        for _ in 0..64 {
            assert!(tx.send(h, Instant::now(), Theme::Storm));
        }
        assert!(!tx.send(h, Instant::now(), Theme::Storm));
        tx.clear();
        for cmd in rx.rx.try_iter() {
            if let Command::Hit(e) = cmd {
                assert_ne!(e.epoch, rx.epoch.load(Ordering::Relaxed))
            }
        }
    }
}
