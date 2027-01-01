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
const REST: f32 = 0.96;
const HOLD: f32 = 2.;
const FADE: f32 = 4.5;
// Match site/assets/peak/stone.js and scripts/bake-peak.cjs. Tiles
// 0..16 are the charge. Four frames of preload precede the fracture.
const SHOT: Duration = Duration::from_nanos(783_333_333); // 47 frames at 60 Hz
const CONTACT: f32 = 0.436;
const MAX_CONTACTS: usize = 32;

#[derive(Default)]
pub(crate) struct Peak {
    state: Charge,
    contacts: VecDeque<(Instant, u32)>,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Charge {
    last: Option<Instant>,
    angle: f32,
    speed: f32,
    count: u32,
    full: Option<Instant>,
    queued: Option<Instant>,
    round: u8,
    active: Finale,
    next: Finale,
}

// Each release consumes one bank of sixteen. A held key or a quiet
// interval can never build an unbounded queue of animation or sound.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Finale {
    #[default]
    Cut,
    Magma,
    Thunder,
    Eclipse,
}

const RELEASE_FRAMES: [u8; 19] = [
    0, 1, 2, 3, 4, 6, 8, 11, 14, 17, 19, 20, 21, 22, 23, 25, 29, 35, 41,
];

impl Finale {
    fn tile(self, age: f32) -> f32 {
        let preload = if self == Self::Eclipse { 6. } else { 4. };
        let tick = age * 60. - preload;
        if tick < 0. {
            return 16. + age * 240. / preload;
        }
        let base = match self {
            Self::Cut => 20.,
            Self::Magma => 39.,
            Self::Thunder => 58.,
            Self::Eclipse => 77.,
        };
        let hi = RELEASE_FRAMES.partition_point(|&sample| (sample as f32) <= tick);
        if hi == RELEASE_FRAMES.len() {
            return base + (RELEASE_FRAMES.len() - 1) as f32;
        }
        let a = RELEASE_FRAMES[hi - 1] as f32;
        let b = RELEASE_FRAMES[hi] as f32;
        base + (hi - 1) as f32 + (tick - a) / (b - a)
    }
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

impl Charge {
    fn burst(&self, now: Instant) -> Option<Instant> {
        self.queued.filter(|&q| now >= q).or(self.full)
    }

    pub(crate) fn strike(&mut self, at: Instant) -> crate::music::Pulse {
        if let Some(t) = self.last {
            let gap = age(at, t);
            if gap >= FADE {
                self.round = 0;
            }
            self.angle = (self.angle + self.speed * travel(gap)) % std::f32::consts::TAU;
            self.speed *= (1. - gap / REST).max(0.);
            self.count = charge(self.count, gap).ceil() as u32;
        }
        if self.queued.is_some_and(|t| at >= t) {
            self.full = self.queued.take();
            self.active = self.next;
        }
        if self.full.is_some_and(|t| at >= t + SHOT) {
            self.full = None;
        }
        self.speed = (self.speed + 1.75).min(10.5);
        self.last = Some(at);
        self.count += 1;
        let index = self.count;
        let mut split = None;
        let finale = match self.round {
            1 => Finale::Magma,
            2 => Finale::Thunder,
            3 => Finale::Eclipse,
            _ => Finale::Cut,
        };
        if index == FULL {
            self.round = (self.round + 1) % 4;
            // Extra hits charge the next summit immediately. Bound the
            // backlog to one burst even if input outpaces the animation.
            if let Some(t) = self.full {
                if self.queued.is_none() {
                    self.queued = Some(t + SHOT);
                    self.next = finale;
                    split = self.queued;
                }
            } else {
                self.full = Some(at);
                self.active = finale;
                split = self.full;
            }
            self.count = 0;
        }
        crate::music::Pulse {
            at,
            charge: index as u8,
            finale,
            split: split.map(|t| {
                t + if finale == Finale::Eclipse {
                    Duration::from_millis(100)
                } else {
                    Duration::from_nanos(66_666_667)
                }
            }),
        }
    }
}
impl Peak {
    // Audio receives the pulse immediately. Its matching frame consumes the
    // exact same charge snapshot even when a Present call spans several hits.
    pub(crate) fn apply(&mut self, at: Instant, state: Charge) {
        self.state = state;
        let index = if state.count == 0 { FULL } else { state.count };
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
    #[cfg(test)]
    pub(crate) fn strike(&mut self, at: Instant) {
        let mut state = self.state;
        state.strike(at);
        self.apply(at, state);
    }

    // During a quiet hold let the renderer sleep until a hit, reset or decay.
    pub(crate) fn frame(&self, scene: &mut Scene, now: Instant) -> Option<Instant> {
        let last = self.state.last?;
        let since = age(now, last);
        let full = self.state.burst(now);
        let release = full.filter(|&at| now < at + SHOT).map(|t| age(now, t));
        let mut impulse = 0.;
        let mut charging = 0.;
        let mut cadence = 0.;
        for &(at, id) in &self.contacts {
            let t = age(now, at);
            if t < CONTACT {
                let j = (t - 0.012).max(0.);
                impulse += ((t + 0.007) / 0.019).min(1.) * (66. * j).cos() * (-23. * j).exp();
                if id <= self.state.count && full.is_none_or(|f| at > f) {
                    charging += 1. - smooth((t + 0.012) / 0.147);
                }
                cadence += 1. - smooth((t - 0.04) / (CONTACT - 0.04));
            }
        }
        let surge = ((cadence - 1.) / 1.4).clamp(0., 1.);
        let push = (impulse * 1.24).clamp(-0.51, 1.24);
        let q = (charge(self.state.count, since) - charging).max(0.);
        let mut weight = 1.;
        if let Some(t) = release {
            // The banks have already met by the time we blend back.
            // The two additive weights sum to one, including coverage.
            weight = smooth((t - 0.527) / 0.256);
            let finale = if self.state.queued.is_some_and(|at| now >= at) {
                self.state.next
            } else {
                self.state.active
            };
            // The core draws in light for 100 ms before the last release.
            let eclipse = if finale == Finale::Eclipse {
                1. - 0.58 * smooth(t / 0.081) * (1. - smooth((t - 0.088) / 0.034))
            } else {
                1.
            };
            mountain(scene, finale.tile(t), (1. - weight) * eclipse, push);
            if finale == Finale::Eclipse && t < 0.126 {
                let energy = smooth(t / 0.08) * (1. - smooth((t - 0.097) / 0.029));
                let reach = 53. - 48. * smooth(t / 0.10);
                scene.line(
                    P(503. - reach * 4., 250.),
                    P(503. + reach * 4., 250.),
                    15.,
                    CYAN,
                    energy,
                    STAR,
                );
            }
        }
        // An empty scene is the renderer's end-of-effect signal. Keep
        // the charged summit visible across the gap before a queued split.
        if self.state.queued.is_some_and(|at| now < at) {
            mountain(scene, FULL as f32, weight, push);
        } else if self.state.count != 0 {
            mountain(scene, q, weight * (1. - smooth((since - 3.9) / 0.6)), push);
        }
        let fracture = release.is_some_and(|t| t < 0.47);
        let moving = self.state.speed > 2.1 && self.state.count >= 3;
        if moving && !fracture {
            let lift =
                (self.state.speed / 7.).min(1.) * (1. - smooth((since - 0.28) / (REST - 0.28)));
            orbit(
                scene,
                q,
                lift * weight,
                self.state.angle + self.state.speed * travel(since),
                since,
            );
        }
        for &(at, id) in &self.contacts {
            let t = age(now, at);
            if t < CONTACT {
                contact(scene, t, id, push, release, surge);
            }
        }
        let settled = if moving { REST } else { CONTACT };
        if release.is_none() && self.state.count != 0 && (settled..HOLD).contains(&since) {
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
// Integrate a damped angular impulse. The integrated angle stays
// continuous across consecutive taps, even when two share a frame.
fn travel(dt: f32) -> f32 {
    let t = dt.min(REST);
    t * (1. - 0.5 * t / REST)
}

fn orbit(scene: &mut Scene, q: f32, lift: f32, phase: f32, since: f32) {
    let power = smooth((q - 2.) / 8.) * lift;
    if power < 0.008 {
        return;
    }
    let drop = smooth((since - 0.11) / 0.81);
    for band in 0..2 {
        let cooler = band != 0;
        let lum = if cooler {
            power * smooth((q - 6.) / 6.)
        } else {
            power
        };
        if lum < 0.008 {
            continue;
        }
        let (radius, thin, tilt, tint) = if cooler {
            (1.195, 0.277, 0.471, CYAN)
        } else {
            (1.09, 0.225, 0.315, GOLD)
        };
        let (s, c) = (tilt + q * 0.005).sin_cos();
        let spin = if cooler { -phase * 0.82 + 0.9 } else { phase };
        let point = |a: f32, b: f32, sink: f32| {
            let z = 83. / (1. - 0.097 * a);
            let x = 120. + (c * b * radius + s * a * thin) * z;
            let y = 93. + (0.085 - s * b * radius + c * a * thin) * z + sink;
            P(x * 4., y * 3.)
        };
        // The back arc disappears behind the mountain. The loose stones
        // lose lift at different rates and sink as their tangential speed dies.
        for i in 0..7 {
            let angle = spin + i as f32 * std::f32::consts::TAU / 7.;
            let (a, b) = angle.sin_cos();
            let cover = smooth((a + 0.27) / 0.54);
            if cover < 0.01 {
                continue;
            }
            let size = 1.3 + ((i * 5 + band * 2) % 7) as f32 * 0.29;
            let weight = lum * cover;
            let center = point(a, b, drop * drop * (7. + size * 5.));
            let (sn, cs) = (angle * 2. + i as f32).sin_cos();
            let edge = |d: f32| P(center.0 + cs * d * 4., center.1 + sn * d * 3.);
            scene.line(
                edge(-size * 1.35),
                edge(size * 1.35),
                size * 3.,
                tint,
                weight,
                STONE,
            );
            if i % 3 == 0 {
                let mut head = point(a, b, 0.);
                for j in 1..=5 {
                    let tail = angle - if cooler { -0.073 } else { 0.073 } * j as f32;
                    let (v, u) = tail.sin_cos();
                    let tip = point(v, u, 0.);
                    scene.line(
                        head,
                        tip,
                        5.6 - 0.6 * j as f32,
                        tint,
                        (1. - j as f32 / 6.) * weight,
                        1.,
                    );
                    head = tip;
                }
                scene.line(
                    P(center.0 - 19., center.1),
                    P(center.0 + 19., center.1),
                    11.,
                    tint,
                    weight * 0.82,
                    STAR,
                );
            }
        }
    }
}

fn colour(id: f32) -> Color {
    let heat = smooth((id - 11.) / 4.);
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
    // Two moving beads run along the near half of the baked orbit. Stop
    // at the silhouette so the back arc stays occluded by the mountain.
    if (5..16).contains(&n) && t < 0.21 && release.is_none() {
        let u = t / 0.21;
        let cool = n >= 10 && n.is_multiple_of(2);
        let (radius, thin, tilt, light) = if cool {
            (1.195, 0.277, 0.471, CYAN)
        } else {
            (1.09, 0.225, 0.315, GOLD)
        };
        let (s, c) = (tilt + k * 0.005).sin_cos();
        let phase = if n.is_multiple_of(2) { 0.32 } else { 1.78 };
        let theta = phase + 1.24 * (1. - (1. - u).powi(2));
        let bead = |angle: f32| {
            let (a, b) = angle.sin_cos();
            let z = 83. / (1. - 0.097 * a);
            P(
                4. * (120. + (c * b * radius + s * a * thin) * z),
                3. * (93. + (0.085 - s * b * radius + c * a * thin) * z),
            )
        };
        let glow = smooth((k - 4.) / 5.) * (1. - smooth((u - 0.16) / 0.84));
        let head = bead(theta);
        let mid = bead(theta - 0.095);
        scene.line(head, mid, 5., light, 0.92 * glow, 1.);
        scene.line(mid, bead(theta - 0.19), 3.5, light, 0.4 * glow, 1.);
        scene.line(
            P(head.0 - 22., head.1),
            P(head.0 + 22., head.1),
            12.,
            light,
            glow,
            STAR,
        );
    }
    // A split-second compression and two chisel chips leaving opposite
    // faces of the fault. Small graphite fragments catch the hot edge.
    if t < 0.195 {
        let u = t / 0.195;
        for face in [-1., 1.] {
            let dx = face * (3. + (22. + surge * 11.) * (1. - (1. - u).powi(2)));
            let dy = (if face == side { -22. } else { -11. }) * u + 15. * u * u;
            let (sn, cs) = (side + face * u * 7.).sin_cos();
            let fade = 1. - smooth((u - 0.3) / 0.7);
            scene.line(
                point(dx - cs * 2.2, dy - sn * 2.2),
                point(dx + cs * 2.2, dy + sn * 2.2),
                5.7,
                tint,
                fade,
                STONE,
            );
        }
    }
    let accent = n.is_multiple_of(4);
    let size = if accent { 17. } else { 12. } + 3.4 * surge;
    if accent && t < 0.16 {
        // On each downbeat, two glancing trails open away from the contact.
        let sweep = 1. - (1. - t / 0.16).powi(3);
        for side in [-1., 1.] {
            let r = side * (3. + sweep * 25.);
            scene.line(
                point(r * 0.24, r * 0.086),
                point(r, r * 0.36),
                5.,
                tint,
                (1. - sweep) * 1.25,
                1.,
            );
        }
    }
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
            assert_eq!(u64::from(p.state.count), i % 16);
            if i >= 16 && i % 16 <= 8 {
                assert_eq!(
                    p.state.full,
                    Some(start + Duration::from_millis(87 * (i / 16) * 16))
                );
            }
        }
        s.strokes.clear();
        let last = p.state.last.unwrap();
        assert_eq!(
            p.frame(&mut s, last + Duration::from_secs(1)),
            Some(last + Duration::from_secs(2))
        );
        assert_eq!(s.strokes.len(), 1);
        assert_eq!(s.strokes[0].tint, [4., 0., 0., 1.]);
    }

    #[test]
    fn four_rounds_and_quiet_reset() {
        let mut state = Charge::default();
        let t = Instant::now();
        let mut shots = Vec::new();
        for n in 1..=80 {
            let at = t + Duration::from_millis(n * 100);
            let pulse = state.strike(at);
            assert_eq!(pulse.split.is_some(), n % 16 == 0);
            if pulse.split.is_some() {
                assert_eq!(pulse.finale, state.active);
                shots.push(pulse.finale);
            }
        }
        use Finale::*;
        assert_eq!(shots, [Cut, Magma, Thunder, Eclipse, Cut]);
        for n in 0..16 {
            state.strike(t + Duration::from_millis(12500 + n * 70));
        }
        assert_eq!(state.active, Cut);
        for (act, base) in [(Cut, 20.), (Magma, 39.), (Thunder, 58.), (Eclipse, 77.)] {
            for tick in (if act == Eclipse { 6 } else { 4 })..=47 {
                let frame = act.tile(tick as f32 / 60.);
                assert!((base..=base + 18.).contains(&frame));
            }
        }
    }
    #[test]
    fn compression_is_four_frames_and_the_quiet_burst_ends_in_under_a_second() {
        let mut p = Peak::default();
        let mut s = Scene::new();
        let start = Instant::now();
        for _ in 0..16 {
            p.strike(start);
        }
        for (frame, tile) in [(0, 16.), (4, 20.), (12, 26.), (27, 34.)] {
            s.strokes.clear();
            p.frame(&mut s, start + Duration::from_secs_f64(frame as f64 / 60.));
            let tint = s.strokes[0].tint;
            assert!((tint[0] + tint[2] - tile).abs() < 0.0001);
        }
        s.strokes.clear();
        p.frame(&mut s, start + SHOT);
        assert!(s.strokes.is_empty());
        p.strike(start + SHOT);
        assert_eq!(p.state.count, 1);
        assert_eq!(p.state.full, None);
    }

    #[test]
    fn queued_split_keeps_the_renderer_alive_between_bursts() {
        let mut p = Peak::default();
        let mut scene = Scene::new();
        let start = Instant::now();
        for i in 0..32 {
            p.strike(start + Duration::from_millis(30 * i));
        }
        let full = p.state.full.unwrap();
        assert_eq!(p.state.active, Finale::Cut);
        assert_eq!(p.state.next, Finale::Magma);
        for millis in 0..=350 {
            scene.strokes.clear();
            let at = full + SHOT - Duration::from_millis(250) + Duration::from_millis(millis);
            assert_eq!(p.frame(&mut scene, at), None);
            assert!(scene.strokes.first().is_some_and(|stroke| stroke.is_peak()));
            if millis == 350 {
                assert_eq!(scene.strokes[0].tint[0], 41.);
            }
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
        assert_eq!(p.state.burst(start), Some(start));
        assert_eq!(p.state.burst(start + SHOT), Some(start + SHOT));
        s.strokes.clear();
        p.frame(&mut s, start + 2 * SHOT);
        assert!(s.strokes.is_empty());
    }

    #[test]
    fn orbit_settles_and_a_short_pause_retains_the_next_release() {
        let mut p = Peak::default();
        let mut scene = Scene::new();
        let start = Instant::now();
        for i in 0..26 {
            p.strike(start + Duration::from_millis(i * 120));
        }
        let last = p.state.last.unwrap();
        let fast = p.state.speed;
        assert!(fast > 7.);
        assert_eq!(p.frame(&mut scene, last + Duration::from_millis(550)), None);
        assert!(scene.strokes.iter().any(|s| s.shape[1] == STONE));
        scene.strokes.clear();
        assert_eq!(
            p.frame(&mut scene, last + Duration::from_secs(1)),
            Some(last + Duration::from_secs(2))
        );
        assert_eq!(scene.strokes.len(), 1);
        p.strike(last + Duration::from_millis(3250));
        assert_eq!(p.state.count, 6);
        assert!(p.state.speed < fast);
        for i in 1..=10 {
            p.strike(last + Duration::from_millis(3250 + i * 100));
        }
        assert_eq!(p.state.active, Finale::Magma);
    }

    #[test]
    fn only_the_final_release_gets_the_extra_hold() {
        let mut state = Charge::default();
        let t = Instant::now();
        for i in 1..=64 {
            let at = t + Duration::from_millis(i * 125);
            let pulse = state.strike(at);
            if i % 16 == 0 {
                let hold = pulse.split.unwrap() - at;
                assert_eq!(
                    hold.as_nanos(),
                    if i == 64 { 100_000_000 } else { 66_666_667 }
                );
            }
        }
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
        assert_eq!(p.state.count, 5);
        s.strokes.clear();
        p.frame(&mut s, start + Duration::from_secs(9));
        assert!(s.strokes.is_empty());
        p.strike(start + Duration::from_secs(9));
        assert_eq!(p.state.count, 1);
    }
}
