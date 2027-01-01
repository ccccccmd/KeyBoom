use crate::{
    fx::{Charge, Peak, Scene, Theme},
    gpu::Gpu,
    guard::Foreground,
    input::{Hit, Input, DEMO},
};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{IsWindowVisible, ShowWindowAsync, SW_HIDE, SW_SHOWNOACTIVATE},
};

mod pacing;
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
    extended: bool,
    input: Input,
    epoch: u64,
}
impl Playback {
    fn new(theme: Theme, trigger: Instant, epoch: u64, extended: bool) -> Self {
        Self {
            start: Instant::now(),
            trigger,
            theme,
            epoch,
            next: 0,
            extended,
            input: Input::new(),
        }
    }
    fn len(&self) -> usize {
        if self.extended {
            64
        } else if self.theme == Theme::Peak {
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
        let interval = if self.extended {
            Duration::from_millis(125)
        } else {
            INTERVAL
        };
        let offset = interval * self.next as u32;
        let due = self.start + offset;
        if now < due {
            return None;
        }
        let at = if self.next == 0 { self.trigger } else { due };
        self.next += 1;
        let mut hit = self.input.tap(key, offset)?;
        if self.theme == Theme::Peak {
            hit.from = None;
            hit.burst = self.next.is_multiple_of(16);
        }
        Some((
            Event {
                hit,
                at: now,
                theme: self.theme,
                epoch: self.epoch,
                foreground: None,
                charge: Charge::default(),
            },
            at,
        ))
    }
}

#[derive(Clone, Copy)]
struct Event {
    hit: Hit,
    charge: Charge,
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
    Play(Theme, Instant, u64, bool),
    Resize(u32, u32),
    TunePeak(f32, f32),
    Reset,
    Enable,
    Release,
    CanvasIdle(Option<Duration>, bool),
    #[cfg(feature = "diagnostics")]
    PartialUpdates(bool),
    Sample(SyncSender<Stats>),
}

// Only hold this lock while accepting a strike or changing the score.
// Rendering, Present, device setup and audio synthesis never run under it.
#[derive(Default)]
struct Track {
    charge: Charge,
    preview: Option<Instant>,
    music: Option<crate::music::Player>,
}
impl Track {
    fn reset(&mut self) {
        self.charge = Charge::default();
        self.preview = None;
        if let Some(player) = &self.music {
            player.reset();
        }
    }
    fn accept(&mut self, state: Charge, pulse: crate::music::Pulse) {
        self.charge = state;
        if let Some(player) = &self.music {
            player.push(pulse);
        }
    }
}

#[derive(Clone)]
pub struct Pipe {
    tx: pacing::Sender,
    epoch: Arc<AtomicU64>,
    track: Arc<Mutex<Track>>,
}
impl Pipe {
    pub(crate) fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::Acquire)
    }
    pub(crate) fn guarded(&self, hit: Hit, at: Instant, epoch: u64, foreground: Foreground) {
        let _ = self.enqueue(Event {
            hit,
            at,
            theme: Theme::Peak,
            epoch,
            foreground: Some(foreground),
            charge: Charge::default(),
        });
    }
    fn enqueue(&self, mut e: Event) -> bool {
        if e.theme != Theme::Peak {
            return self.tx.try_send(Command::Hit(e)).is_ok();
        }
        let mut track = self.track.lock().unwrap();
        if !e.valid_at(self.epoch(), Instant::now()) || e.foreground.is_some_and(|f| !f.focused()) {
            return false;
        }
        e.charge = track.charge;
        let pulse = e.charge.strike(e.at);
        if self.tx.try_send(Command::Hit(e)).is_err() {
            return false;
        }
        track.preview = None;
        track.accept(e.charge, pulse);
        true
    }
    pub fn music(&self, enabled: bool, failed: impl FnOnce() + Send + 'static) -> bool {
        let player = if enabled {
            let Some(player) = crate::music::Player::new(
                failed,
                #[cfg(feature = "diagnostics")]
                None,
            ) else {
                return false;
            };
            Some(player)
        } else {
            None
        };
        self.track.lock().unwrap().music = player;
        true
    }
    #[cfg(feature = "diagnostics")]
    pub(crate) fn music_probe(&self, probe: crate::music::timing::Probe) -> Option<()> {
        let player = crate::music::Player::new(|| {}, Some(probe))?;
        self.track.lock().unwrap().music = Some(player);
        Some(())
    }

    pub fn preview(&self) -> bool {
        self.start_playback(Theme::Peak, false)
    }
    #[cfg(feature = "diagnostics")]
    pub fn play(&self, theme: Theme) -> bool {
        self.start_playback(theme, false)
    }
    pub fn showcase(&self) -> bool {
        self.start_playback(Theme::Peak, true)
    }
    fn start_playback(&self, theme: Theme, extended: bool) -> bool {
        let mut track = self.track.lock().unwrap();
        let trigger = Instant::now();
        if self
            .tx
            .try_send(Command::Play(theme, trigger, self.epoch(), extended))
            .is_err()
        {
            return false;
        }
        track.reset();
        track.preview = Some(trigger);
        true
    }
    // A panel tap conveys timing only, independent of the key pressed.
    pub fn tap_peak(&self) -> bool {
        let now = Instant::now();
        self.send(crate::guard::Rhythm::default().next(now), now, Theme::Peak)
    }
    pub fn tune_peak(&self, strength: u8, opacity: u8) -> bool {
        self.tx
            .try_send(Command::TunePeak(
                strength.clamp(30, 150) as f32 / 100.,
                opacity.clamp(25, 100) as f32 / 100.,
            ))
            .is_ok()
    }
    pub fn volume(&self, percent: u8) {
        if let Some(player) = &self.track.lock().unwrap().music {
            player.volume(percent);
        }
    }
    pub fn resize(&self, w: u32, h: u32) -> bool {
        self.tx.try_send(Command::Resize(w, h)).is_ok()
    }
    pub fn send(&self, hit: Hit, at: Instant, theme: Theme) -> bool {
        let epoch = self.epoch.load(Ordering::Acquire);
        self.enqueue(Event {
            hit,
            at,
            theme,
            epoch,
            foreground: None,
            charge: Charge::default(),
        })
    }
    pub fn clear(&self) {
        let mut track = self.track.lock().unwrap();
        self.epoch.fetch_add(1, Ordering::AcqRel);
        track.reset();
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
    pacer: Option<pacing::Pacer>,
    rx: Receiver<Command>,
    epoch: Arc<AtomicU64>,
    track: Arc<Mutex<Track>>,
}

pub fn channel() -> (Pipe, Renderer) {
    let (tx, rx) = mpsc::sync_channel(64);
    let (tx, pacer) = pacing::Sender::wrap(tx);
    let epoch = Arc::new(AtomicU64::new(0));
    let track = Arc::new(Mutex::new(Track::default()));
    (
        Pipe {
            tx,
            epoch: epoch.clone(),
            track: track.clone(),
        },
        Renderer {
            rx,
            epoch,
            track,
            pacer,
        },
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
        let mut frame_deadline = None;
        let mut style = (1., 1.);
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
            let mut cmd = if let (Some(until), Some(pacer)) = (frame_deadline.take(), &self.pacer) {
                pacer.wait(&self.rx, until)
            } else if let Some(until) = hold_until.take() {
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
                    Command::TunePeak(strength, opacity) => {
                        style = (strength, opacity);
                    }
                    Command::Play(theme, trigger, epoch, extended) => {
                        if gpu.is_some() && epoch == self.epoch.load(Ordering::Acquire) {
                            active.clear();
                            peak = Peak::default();
                            fresh = 0;
                            playback = Some(Playback::new(theme, trigger, epoch, extended));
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
                    while let Some((mut event, due)) = score.due(now) {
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
                        if event.theme == Theme::Peak {
                            let mut track = self.track.lock().unwrap();
                            if track.preview != Some(score.trigger) {
                                break;
                            }
                            event.charge = track.charge;
                            let pulse = event.charge.strike(event.at);
                            track.accept(event.charge, pulse);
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
                            peak.apply(event.at, event.charge);
                        }
                    }
                    // Only the current foreground window is needed for the held image.
                    active.clear();
                    active.push(latest);
                    let hold = peak.frame(&mut scene, now);
                    scene.tune_peak(style.0, style.1);
                    if playback.is_none() {
                        hold_until = hold;
                    }
                }
            } else {
                #[cfg(any(test, feature = "diagnostics"))]
                active.retain(|e| {
                    e.epoch == current
                        && now.duration_since(e.at)
                            < Duration::from_millis(if e.hit.burst { 590 } else { 365 })
                });
                if active.is_empty() && !dirty {
                    continue;
                }
                #[cfg(any(test, feature = "diagnostics"))]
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
                {
                    let mut track = self.track.lock().unwrap();
                    if self.epoch.load(Ordering::Acquire) == current {
                        track.reset();
                    }
                }
                target.draw(&[])?;
            }
            if self.epoch.load(Ordering::Acquire) != current {
                dirty = true;
                continue;
            }
            let before = Instant::now();
            // DWM still composes the corner at refresh. Wait for the next
            // frame on the command channel so a tap can interrupt that wait.
            let paced = self.pacer.is_some()
                && desktop.is_some()
                && scene.strokes.first().is_some_and(|s| s.is_peak());
            if paced {
                target.present_interval(0)?;
                if hold_until.is_none() {
                    frame_deadline = Some(now + Duration::from_micros(16_667));
                }
            } else {
                target.present()?;
            }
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
            theme: Theme::Peak,
            epoch: 7,
            foreground: None,
            charge: Charge::default(),
        };
        assert!(event.valid_at(7, at + Duration::from_millis(120)));
        assert!(!event.valid_at(7, at + Duration::from_micros(120001)));
        assert!(!event.valid_at(8, at + Duration::from_millis(1)));
    }
    #[test]
    fn peak_preview_gives_sixteen_contacts_and_one_release() {
        let mut p = Playback::new(Theme::Peak, Instant::now(), 1, false);
        for i in 0..16 {
            let (e, _) = p.due(p.start + INTERVAL * i).unwrap();
            assert_eq!((e.hit.combo, e.hit.burst), (i + 1, i == 15));
        }
        assert!(p.due(p.start + Duration::from_secs(3)).is_none());
    }
    #[test]
    fn showcase_has_four_releases_and_no_extra_taps() {
        let mut p = Playback::new(Theme::Peak, Instant::now(), 1, true);
        for i in 0..64 {
            let due = p.start + Duration::from_millis(i * 125);
            assert!(p.due(due - Duration::from_micros(1)).is_none());
            let (e, _) = p.due(due).unwrap();
            assert_eq!(e.hit.burst, i % 16 == 15);
            assert!(p.due(due).is_none());
        }
        assert!(p.due(p.start + Duration::from_secs(10)).is_none());
    }
    #[test]
    fn desktop_demo_triggers_once_per_deadline() {
        let mut p = Playback::new(Theme::Blade, Instant::now(), 7, false);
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
    fn rejected_hits_do_not_charge_the_next_frame_or_note() {
        let (tx, rx) = channel();
        let at = Instant::now();
        let hit = Input::new().tap(30, Duration::ZERO).unwrap();
        assert!(!tx.send(hit, at - Duration::from_millis(121), Theme::Peak));
        for _ in 0..64 {
            assert!(tx.tap_peak());
        }
        assert!(!tx.tap_peak());
        let mut state = tx.track.lock().unwrap().charge;
        assert_eq!(state.strike(Instant::now()).charge, 1);
        tx.clear();
        rx.rx.try_iter().for_each(drop);
        assert!(tx.tap_peak());
        let Command::Hit(event) = rx.rx.try_recv().unwrap() else {
            panic!()
        };
        let mut state = event.charge;
        assert_eq!(state.strike(Instant::now()).charge, 2);
    }
    #[test]
    fn invalidation_survives_full_queue() {
        let (tx, rx) = channel();
        let h = crate::input::Input::new().tap(30, Duration::ZERO).unwrap();
        for _ in 0..64 {
            assert!(tx.send(h, Instant::now(), Theme::Peak));
        }
        assert!(!tx.send(h, Instant::now(), Theme::Peak));
        tx.clear();
        for cmd in rx.rx.try_iter() {
            if let Command::Hit(e) = cmd {
                assert_ne!(e.epoch, rx.epoch.load(Ordering::Relaxed))
            }
        }
    }
}
