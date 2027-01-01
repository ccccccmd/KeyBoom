//! The solar eclipse and split are a short 3D sequence. Each anonymous
//! strike also pushes the mountain and ejects its own live fan of embers.
use super::{Color, Random, Scene, CYAN, GOLD, P, SHARD, STAR, WHITE};
use std::{
    collections::VecDeque,
    sync::OnceLock,
    time::{Duration, Instant},
};

pub(super) const ATLAS: f32 = 5.;
const STONE: f32 = 6.;
const FULL: u32 = 16;
const HOLD: f32 = 2.;
const FADE: f32 = 4.5;
// Match site/assets/peak/stone.js and scripts/bake-peak.cjs. Tiles
// 0..16 are the charge. Four frames of preload precede the fracture.
const SHOT: Duration = Duration::from_nanos(783_333_333); // 47 frames at 60 Hz
const CONTACT: f32 = 0.436;
const MAX_CONTACTS: usize = 32;

#[derive(Default)]
pub(crate) struct Peak {
    last: Option<Instant>,
    count: u32,
    full: Option<Instant>,
    queued: Option<Instant>,
    contacts: VecDeque<(Instant, u32)>,
}

fn smooth(x: f32) -> f32 {
    let u = x.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

fn age(now: Instant, start: Instant) -> f32 {
    now.saturating_duration_since(start).as_secs_f32()
}

fn charge(count: u32, since: f32) -> f32 {
    count as f32 * (1. - smooth((since - HOLD) / (FADE - HOLD)))
}

impl Peak {
    fn burst(&self, now: Instant) -> Option<Instant> {
        self.queued.filter(|&q| now >= q).or(self.full)
    }

    pub(crate) fn strike(&mut self, at: Instant) {
        if let Some(t) = self.last {
            self.count = charge(self.count, age(at, t)).ceil() as u32;
        }
        if self.queued.is_some_and(|t| at >= t) {
            self.full = self.queued.take();
        }
        if self.full.is_some_and(|t| at >= t + SHOT) {
            self.full = None;
        }
        self.last = Some(at);
        self.count += 1;
        let index = self.count;
        if index == FULL {
            // Extra hits charge the next summit immediately. Bound the
            // backlog to one burst even if input outpaces the animation.
            if let Some(t) = self.full {
                self.queued = Some(t + SHOT);
            } else {
                self.full = Some(at);
            }
            self.count = 0;
        }
        while self.contacts.len() >= MAX_CONTACTS
            || self
                .contacts
                .front()
                .is_some_and(|(t, _)| age(at, *t) >= CONTACT)
        {
            self.contacts.pop_front();
        }
        self.contacts.push_back((at, index));
    }

    // During a quiet hold let the renderer sleep until a hit, reset or decay.
    pub(crate) fn frame(&self, scene: &mut Scene, now: Instant) -> Option<Instant> {
        let last = self.last?;
        let since = age(now, last);
        let full = self.burst(now);
        let release = full.filter(|&at| now < at + SHOT).map(|t| age(now, t));
        let mut impulse = 0.;
        let mut charging = 0.;
        let mut cadence = 0.;
        for &(at, id) in &self.contacts {
            let t = age(now, at);
            if t < CONTACT {
                let j = (t - 0.012).max(0.);
                impulse += ((t + 0.007) / 0.019).min(1.) * (51. * j).cos() * (-20. * j).exp();
                if id <= self.count && full.is_none_or(|f| at > f) {
                    charging += 1. - smooth((t + 0.012) / 0.147);
                }
                cadence += 1. - smooth((t - 0.04) / (CONTACT - 0.04));
            }
        }
        let surge = ((cadence - 1.) / 1.4).clamp(0., 1.);
        let push = impulse.clamp(-0.42, 1.12);
        let q = (charge(self.count, since) - charging).max(0.);
        let mut weight = 1.;
        if let Some(t) = release {
            // The banks have already met by the time we blend back.
            // The two additive weights sum to one, including coverage.
            weight = smooth((t - 0.527) / 0.256);
            mountain(scene, (16. + 60. * t).min(63.), 1. - weight, push);
        }
        // An empty scene is the renderer's end-of-effect signal. Keep
        // the charged summit visible across the gap before a queued split.
        if self.queued.is_some_and(|at| now < at) {
            mountain(scene, FULL as f32, weight, push);
        } else if self.count != 0 {
            mountain(scene, q, weight * (1. - smooth((since - 3.9) / 0.6)), push);
        }
        let fracture = release.is_some_and(|t| t < 0.47);
        if surge > 0.012 && !fracture {
            orbit(scene, q, surge, push);
        }
        for &(at, id) in &self.contacts {
            let t = age(now, at);
            if t < CONTACT {
                contact(scene, t, id, push, release, surge);
            }
        }
        if release.is_none() && self.count != 0 && (CONTACT..HOLD).contains(&since) {
            Some(last + Duration::from_secs_f32(HOLD))
        } else {
            None
        }
    }
}

// Stable coverage across consecutive hits. Pass the frame index, recoil
// and interpolation to the shader so the eclipse stays anchored.
fn mountain(scene: &mut Scene, tile: f32, weight: f32, push: f32) {
    scene.line(
        P(0., 270.),
        P(960., 270.),
        270.,
        [tile.floor(), push, tile.fract()],
        weight,
        ATLAS,
    );
}

// Suspended, bevelled stones outside the banks. Their displacement grows
// with cadence, then settles completely so there is no idle animation.
fn orbit(scene: &mut Scene, q: f32, surge: f32, push: f32) {
    let strength = smooth((q - 2.) / 8.) * surge;
    if strength <= 0.008 {
        return;
    }
    let tint = colour(q);
    for (i, (x, y, size)) in [
        (-77., 94., 2.6),
        (72., 85., 3.1),
        (64., 68., 1.5),
        (-62., 70., 3.3),
        (83., 110., 2.),
        (-87., 106., 1.6),
        (-44., 54., 1.7),
        (62., 124., 2.7),
        (-65., 128., 2.3),
    ]
    .into_iter()
    .enumerate()
    {
        let phase = i as f32 * 2.4 + 0.37 * q;
        let (sn, cs) = (phase + 0.27 * push).sin_cos();
        let cx = 120. + x + (4.6 + 1.1 * push) * cs + x * 0.096 * strength;
        let cy = y - (4. + size * 2.4) * strength + sn * 4.;
        let pt = |d: f32| P((cx + cs * d) * 4., (cy + sn * d) * 3.);
        scene.line(
            pt(-size * 1.47),
            pt(size * 1.47),
            size * 3.,
            tint,
            strength,
            STONE,
        );
    }
}

fn colour(id: f32) -> Color {
    let heat = smooth((id - 7.) / 6.);
    std::array::from_fn(|i| CYAN[i] + (GOLD[i] - CYAN[i]) * heat)
}

struct Spark {
    vx: f32,
    vy: f32,
    tail: f32,
    lifetime: f32,
    width: f32,
    light: f32,
}

// A strike has deterministic directions. Compute the trig once, not
// every frame for every live spark. No heap allocation on the draw path.
const FAN: usize = 19;
fn fan(n: u32) -> &'static [Spark; FAN] {
    static FANS: OnceLock<[[Spark; FAN]; FULL as usize]> = OnceLock::new();
    let fans = FANS.get_or_init(|| {
        std::array::from_fn(|index| {
            let id = index as u32 + 1;
            let side = if id.is_multiple_of(2) { -1. } else { 1. };
            let mut random = Random(id * 7687);
            std::array::from_fn(|i| {
                let theta =
                    (random.next() - 0.5) * if i < 12 { 1.64 } else { 4.8 } + 0.18 + side * 0.34;
                let len = 8. + 29. * random.next().powf(1.67);
                let (sn, cs) = theta.sin_cos();
                Spark {
                    vx: cs * len * side,
                    vy: -sn * len,
                    lifetime: 0.13 + 0.26 * random.next(),
                    tail: 0.22 + 0.35 * random.next(),
                    width: 1.52 + 2.4 * random.next(),
                    light: 0.58 + random.next(),
                }
            })
        })
    });
    &fans[n as usize - 1]
}

// Match the seam coordinates projected onto the 240 x 180 surface. The
// endpoint conversion preserves particle angles in the shared 960 x 540 scene.
fn fault(y: f32) -> f32 {
    if y > 0.15 {
        0.405 * (y - 0.15) - 0.016
    } else if y > -0.072 {
        -0.016 + (0.15 - y) * 0.846
    } else {
        0.173 + (0.072 + y) * 0.612
    }
}
fn contact(scene: &mut Scene, t: f32, n: u32, push: f32, release: Option<f32>, surge: f32) {
    let k = n as f32;
    let y = -0.568 + k * 0.071;
    let split = release.map_or(0., |s| {
        smooth((s - 0.0667) / 0.092) * (1. - smooth((s - 0.34) / 0.108))
    });
    let side = if n.is_multiple_of(2) { -1. } else { 1. };
    let cx = 120. + fault(y) * 83. + side * split * 13.;
    let cy = 93. - (y + 0.067 * (k / 16.).powf(1.6)) * 83. + 2.4 * push + split * (side * 5. - 6.);
    let point = |dx: f32, dy: f32| P((cx + dx) * 4., (cy + dy) * 3.);
    let tint = colour(k + split * 13.);
    let flash = 1. - smooth((t - 0.012) / 0.119);
    let size = 12. + 3.4 * surge;
    scene.line(point(-size, 1.5), point(size, -1.5), 33., tint, flash, STAR);
    scene.line(
        point(-11., 1.),
        point(11., -1.),
        6.,
        WHITE,
        flash * 0.87,
        0.,
    );
    // The travelling gleam follows the zigzag instead of flashing the quad.
    if t < 0.19 {
        let sweep = 1. - (1. - t / 0.19).powi(3);
        let along = |d: f32| point((fault(y + d) - fault(y)) * 83., -83. * d);
        let head = 0.112 * sweep;
        scene.line(
            along(head - 0.107),
            along(head),
            9.,
            tint,
            1.24 * (1. - smooth(t / 0.19)),
            1.,
        );
    }
    let spread = 1. - (-13.6 * t).exp();
    let drag = (-15. * t).exp();
    let scale = 1. + 0.36 * surge;
    for s in fan(n) {
        let tail = (spread + 0.045).min(s.tail * drag + 0.018);
        let (u, v) = (s.vx * spread * scale, s.vy * spread * scale + 49. * t * t);
        let edge = (cy + v).min(180. - cy - v);
        let fade = (1. - smooth((t - 0.034) / s.lifetime)) * smooth((edge - 2.) / 7.);
        scene.line(
            point(u - s.vx * tail, v - s.vy * tail - 0.75),
            point(u, v),
            s.width,
            tint,
            fade * s.light,
            SHARD,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_preserves_new_strikes_and_resets_on_the_exact_sixteenth() {
        let mut p = Peak::default();
        let mut s = Scene::new();
        let start = Instant::now();
        for i in 1..=52 {
            let now = start + Duration::from_millis(87 * i);
            p.strike(now);
            s.strokes.clear();
            p.frame(&mut s, now);
            assert!(s.strokes[0].is_peak() && s.strokes.len() > 16);
            assert_eq!(u64::from(p.count), i % 16);
            if i >= 16 && i % 16 <= 8 {
                assert_eq!(
                    p.full,
                    Some(start + Duration::from_millis(87 * (i / 16) * 16))
                );
            }
        }
        s.strokes.clear();
        let last = p.last.unwrap();
        assert_eq!(
            p.frame(&mut s, last + Duration::from_secs(1)),
            Some(last + Duration::from_secs(2))
        );
        assert_eq!(s.strokes.len(), 1);
        assert_eq!(s.strokes[0].tint, [4., 0., 0., 1.]);
    }

    #[test]
    fn compression_is_four_frames_and_the_quiet_burst_ends_in_under_a_second() {
        let mut p = Peak::default();
        let mut s = Scene::new();
        let start = Instant::now();
        for _ in 0..16 {
            p.strike(start);
        }
        for (frame, tile) in [(0, 16.), (4, 20.), (13, 29.), (27, 43.)] {
            s.strokes.clear();
            p.frame(&mut s, start + Duration::from_secs_f64(frame as f64 / 60.));
            let tint = s.strokes[0].tint;
            assert!((tint[0] + tint[2] - tile).abs() < 0.0001);
        }
        s.strokes.clear();
        p.frame(&mut s, start + SHOT);
        assert!(s.strokes.is_empty());
        p.strike(start + SHOT);
        assert_eq!(p.count, 1);
        assert_eq!(p.full, None);
    }

    #[test]
    fn queued_split_keeps_the_renderer_alive_between_bursts() {
        let mut p = Peak::default();
        let mut scene = Scene::new();
        let start = Instant::now();
        for i in 0..32 {
            p.strike(start + Duration::from_millis(30 * i));
        }
        let full = p.full.unwrap();
        for millis in 0..=350 {
            scene.strokes.clear();
            let at = full + SHOT - Duration::from_millis(250) + Duration::from_millis(millis);
            assert_eq!(p.frame(&mut scene, at), None);
            assert!(scene.strokes.first().is_some_and(|stroke| stroke.is_peak()));
            if millis == 249 {
                assert_eq!(scene.strokes[0].tint[0], FULL as f32);
            }
        }
    }

    #[test]
    fn simultaneous_hits_bound_geometry_and_never_interrupt_a_burst() {
        let mut p = Peak::default();
        let mut s = Scene::new();
        let start = Instant::now();
        for _ in 0..1024 {
            p.strike(start);
        }
        assert_eq!(p.contacts.len(), MAX_CONTACTS);
        p.frame(&mut s, start + Duration::from_millis(45));
        assert_eq!(s.overflow, 0);
        assert!(s.strokes[0].is_peak());
        assert_eq!(p.burst(start), Some(start));
        assert_eq!(p.burst(start + SHOT), Some(start + SHOT));
        s.strokes.clear();
        p.frame(&mut s, start + 2 * SHOT);
        assert!(s.strokes.is_empty());
    }

    #[test]
    fn quiet_charge_holds_without_redraw_and_decays_before_the_next_hit() {
        let mut p = Peak::default();
        let mut s = Scene::new();
        let start = Instant::now();
        for _ in 0..8 {
            p.strike(start);
        }
        assert_eq!(
            p.frame(&mut s, start + Duration::from_secs(1)),
            Some(start + Duration::from_secs(2))
        );
        p.strike(start + Duration::from_millis(3250));
        assert_eq!(p.count, 5);
        s.strokes.clear();
        p.frame(&mut s, start + Duration::from_secs(9));
        assert!(s.strokes.is_empty());
        p.strike(start + Duration::from_secs(9));
        assert_eq!(p.count, 1);
    }
}
