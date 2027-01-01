#[cfg(any(test, feature = "diagnostics"))]
use crate::input::{Hit, Kind};
#[cfg(any(test, feature = "diagnostics"))]
use std::f32::consts::{PI, TAU};

mod peak;
pub(crate) use peak::{Charge, Finale, Peak};

pub const CAPACITY: usize = 4096;
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Stroke {
    endpoints: [f32; 4],
    tint: [f32; 4],
    shape: [f32; 2],
}

impl Stroke {
    pub(crate) fn is_peak(&self) -> bool {
        self.shape[1] == peak::ATLAS
    }
    // Axis-aligned envelope of the vertex shader quad in scene coordinates.
    // A line can be extended both along and across its tangent by its radius.
    pub(crate) fn bounds(&self) -> [f32; 4] {
        let [x, y, u, v] = self.endpoints;
        let [radius, profile] = self.shape;
        let pad = if profile < 1.5 {
            radius * std::f32::consts::SQRT_2
        } else {
            radius
        };
        [
            x.min(u) - pad,
            y.min(v) - pad,
            x.max(u) + pad,
            y.max(v) + pad,
        ]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Peak,
    // Historical full-canvas workloads for regression tests only.
    #[cfg(any(test, feature = "diagnostics"))]
    Storm,
    #[cfg(any(test, feature = "diagnostics"))]
    Blade,
}

// Shader profile numbers, kept in the existing 40-byte instance layout.
const SHARD: f32 = 2.;
const STAR: f32 = 3.;
#[cfg(any(test, feature = "diagnostics"))]
const CUT: f32 = 4.;
type Color = [f32; 3];
const CYAN: Color = [0.07, 0.55, 1.0];
#[cfg(any(test, feature = "diagnostics"))]
const FIRE: Color = [1.0, 0.29, 0.035];
const GOLD: Color = [1.0, 0.68, 0.11];
const WHITE: Color = [1.0, 0.97, 0.91];
#[cfg(any(test, feature = "diagnostics"))]
const MINT: Color = [0.12, 1.0, 0.85];
#[cfg(any(test, feature = "diagnostics"))]
const ROSE: Color = [1.0, 0.07, 0.39];

#[derive(Clone, Copy)]
struct P(f32, f32);
#[cfg(any(test, feature = "diagnostics"))]
impl P {
    fn polar(self, a: f32, r: f32) -> P {
        let (s, c) = a.sin_cos();
        P(self.0 + c * r, self.1 + s * r)
    }
    fn lerp(self, b: P, u: f32) -> P {
        P(self.0 + u * (b.0 - self.0), self.1 + u * (b.1 - self.1))
    }
    fn from(xy: [f32; 2]) -> P {
        P(xy[0] * 960., xy[1] * 540.)
    }
}

struct Random(u32);
impl Random {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16777216.0
    }
}

pub struct Scene {
    pub strokes: Vec<Stroke>,
    pub overflow: u64,
}
impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}
impl Scene {
    // Peak only. Preserve the premultiplied colour/alpha ratio, and leave
    // the eclipse anchored while changing the force of the impact.
    pub(crate) fn tune_peak(&mut self, strength: f32, opacity: f32) {
        if strength == 1. && opacity == 1. {
            return;
        }
        for stroke in &mut self.strokes {
            if stroke.is_peak() {
                stroke.tint[1] *= strength;
                stroke.tint[3] *= opacity;
            } else {
                stroke.tint[3] *= opacity * strength;
            }
        }
    }
    pub fn new() -> Self {
        Self {
            strokes: Vec::with_capacity(CAPACITY),
            overflow: 0,
        }
    }
    fn line(&mut self, a: P, b: P, width: f32, color: Color, power: f32, taper: f32) {
        if power <= 0.005 || width < 0.02 || ((a.0 - b.0).abs() + (a.1 - b.1).abs()) < 0.002 {
            return;
        }
        if self.strokes.len() == CAPACITY {
            self.overflow += 1;
            return;
        }
        self.strokes.push(Stroke {
            endpoints: [a.0, a.1, b.0, b.1],
            tint: [color[0], color[1], color[2], power],
            shape: [width, taper],
        })
    }
}

#[cfg(any(test, feature = "diagnostics"))]
impl Scene {
    fn ray(&mut self, p: P, angle: f32, r: f32, w: f32, col: Color, amp: f32) {
        self.line(p.polar(angle, -r), p.polar(angle, r), w, col, amp, 1.0)
    }
    // Keep the main channel fixed through the strike. The thinner branches
    // retract independently instead of rebuilding random paths each frame.
    fn bolt(&mut self, a: P, b: P, seed: u32, t: f32, vertical: bool, hot: bool) {
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let len = dx.hypot(dy);
        if len < 1. || t >= 157. {
            return;
        }
        let mut rand = Random(seed);
        let steps = (len / 8.).clamp(5., 48.) as u32;
        let axis = dy.atan2(dx);
        let k = if vertical { 1.62 } else { 1. };
        let pulse = 1. - (t / 157.).powi(2);
        let mut prev = a;
        for j in 1..=steps {
            let u = j as f32 / steps as f32;
            let tip = ((u + 0.22) * 5. - (t - 92.).max(0.) * 0.086).clamp(0., 1.);
            let col = if vertical || (hot && u > 0.8) {
                GOLD
            } else {
                CYAN
            };
            let side = (rand.next() - 0.5) * 12. + (u * 12.6).sin() * 8.;
            let bend = if vertical {
                ((u * 3.4).fract() - 0.5) * 22.
            } else {
                0.
            };
            let offset = (side + bend) * (PI * u).sin() * k * (len / 92.).min(1.);
            let q = a.lerp(b, u).polar(
                axis + PI / 2.,
                if vertical {
                    offset * ((1. - u) * 6.).min(1.)
                } else {
                    offset
                },
            );
            let e = pulse * tip * (0.73 + 0.29 * rand.next());
            let w = k * (0.85 + rand.next() * 0.38);
            self.line(prev, q, 8.5 * w, col, e, 0.);
            self.line(
                prev,
                q,
                20. * w,
                if vertical { FIRE } else { col },
                e * 0.105,
                0.,
            );
            self.line(prev, q, 2.7 * w, WHITE, e * 0.79, 0.);
            if j % 6 == 2 && j + 2 < steps {
                let sign = if j % 12 < 6 { 1. } else { -1. };
                let end = q.polar(
                    axis + sign * (0.5 + rand.next() * 0.6),
                    k * (17. + rand.next() * 16.),
                );
                let bend = q.lerp(end, 0.56).polar(axis, 6.);
                let tail = end.polar(axis - sign * 0.12, 15. * k);
                let f = e * (1. - t / 144.).max(0.).sqrt();
                self.line(q, bend, 4. * k, col, f, 0.);
                self.line(bend, end, 3.2 * k, col, f * 0.86, 0.);
                self.line(end, tail, 2.1 * k, col, f * 0.7, 1.);
                self.line(end, q.lerp(b, 0.34), 2. * k, col, f * 0.31, 1.);
            }
            prev = q;
        }
    }
    fn corona(&mut self, p: P, t: f32, space: bool) {
        if !(8.0..420.).contains(&t) {
            return;
        }
        // Broken elliptical sweeps with separately delayed trailing strands.
        let room = (p.0.min(960. - p.0) - 9.).clamp(55., 149.);
        for arc in 0..4 {
            let age = t - 8. - arc as f32 * 12.;
            if age < 0. {
                continue;
            }
            let u = age / 420.;
            let fade = (1. - u).powi(2);
            let r = (1. - (-9. * u).exp()) * room * if space { 0.62 } else { 1. };
            let tilt = if space { 0. } else { -0.45 };
            let point = |a: f32, scale: f32| {
                p.polar(tilt, r * scale * a.cos())
                    .polar(tilt + PI / 2., 0.39 * r * scale * a.sin())
            };
            let start = arc as f32 * PI + u * 2.3 + 0.15;
            let mut prev = point(start, 1.);
            for i in 1..=17 {
                let v = i as f32 / 17.;
                let a = start + v * 2.54;
                let end = point(a, 1.);
                // Leave a gap in the upper sweep where the main bolt lands.
                let x = ((end.0 - p.0) / 24.).abs();
                let pulse = (PI * v).sin()
                    * fade
                    * if end.1 < p.1 && !space {
                        0.34 + 0.66 * x.min(1.)
                    } else {
                        1.
                    };
                let w = if arc < 2 { 1. } else { 0.48 };
                self.line(prev, end, 11. * w, FIRE, pulse * 1.3 * w, 0.);
                self.line(prev, end, 3.2 * w, GOLD, pulse * 1.35 * w, 0.);
                if i % 4 == 1 {
                    self.line(
                        point(a - 0.34, 0.94),
                        point(a + 0.1, 1.08),
                        4.8 * w,
                        GOLD,
                        pulse * 1.6 * w,
                        SHARD,
                    );
                }
                prev = end;
            }
        }
    }
    fn cut(&mut self, p: P, dir: f32, t: f32, scale: f32, color: Color) {
        if !(0.0..287.).contains(&t) {
            return;
        }
        let u = t / 287.;
        let e = (1. - u).powi(2);
        let span = (122. + 88. * (1. - (-0.022 * t).exp())) * scale;
        let w = span * 0.175;
        let pivot = (0.5 + (p.0 - 480.) / 1850.).clamp(0.3, 0.70);
        let bend = w * (0.86 * 4. * pivot * (1. - pivot) - 0.39);
        let root = p.polar(dir + PI / 2., bend);
        let a = root.polar(dir, -pivot * span);
        let b = root.polar(dir, (1. - pivot) * span);
        self.line(a, b, w, color, e * 1.44, CUT);
        self.line(
            a.lerp(b, 0.13).polar(dir - PI / 2., w * 0.32),
            b,
            w * 0.68,
            color,
            e * 0.5,
            CUT,
        );
        self.line(
            a.lerp(b, 0.035),
            b.lerp(a, 0.18),
            w * 0.52,
            color,
            e * 0.34,
            CUT,
        );
    }
    fn edge(&mut self, t: f32, blade: bool) {
        if !(63.0..566.).contains(&t) {
            return;
        }
        let u = (t - 63.) / 503.;
        let e = (u * 12.).min(1.) * (1. - u).powi(2);
        let radius = 40. + 136. * (1. - (1. - u).powi(6));
        for (x, sx) in [(0., 1.), (960., -1.)] {
            for (y, sy) in [(0., 1.), (540., -1.)] {
                let color = if !blade {
                    FIRE
                } else if sx == sy {
                    ROSE
                } else {
                    MINT
                };
                let at = |s: f32, w: f32| {
                    P(
                        x + sx * (s * s * radius + w),
                        y + sy * ((1. - s).powi(2) * radius * 0.72 + w),
                    )
                };
                let mut prev = at(0., 0.);
                for i in 1..=14 {
                    let v = i as f32 / 14.;
                    let offset = if blade { 0. } else { (v * 32.).sin() * 2.5 };
                    let next = at(v, offset);
                    let energy = (PI * v).sin() * e;
                    self.line(prev, next, 7., color, energy, 0.);
                    if i % 4 == 0 {
                        self.line(at(v - 0.24, 6.), at(v, 8.), 2.6, color, energy, SHARD);
                    }
                    prev = next;
                }
            }
        }
    }
    fn debris(&mut self, h: Hit, t: f32, blade: bool, dir: f32) {
        if t >= 365. {
            return;
        }
        let p = P::from(h.xy);
        let mut rand = Random(h.combo.wrapping_mul(947).wrapping_add(7357));
        let hot = h.combo >= 4;
        let count = if h.burst {
            60
        } else if hot {
            29
        } else {
            18
        };
        let back = h.kind == Kind::Delete;
        let scale = if h.burst {
            1.42
        } else if hot {
            1.09
        } else {
            0.81
        };
        for j in 0..count {
            let main = j < 3;
            let a = if blade {
                dir + if j % 2 == 0 { PI } else { 0. } + (rand.next() - 0.5) * 1.5
            } else if j % 4 == 3 || h.from.is_none() {
                rand.next() * TAU
            } else {
                dir + (rand.next() - 0.5) * if main { 0.72 } else { 1.42 }
            };
            let u = (t / (201. + 164. * rand.next())).min(1.);
            let v = 1. - u;
            let sz = rand.next();
            let run = if main {
                70. + j as f32 * 22.
            } else {
                14. + sz * 81.
            };
            let travel = if back { v * v } else { 1. - v.powi(4) };
            let size = (if main {
                47. + 11. * j as f32
            } else {
                4. + sz * 21.
            }) * v
                * scale;
            let angle = if blade {
                a + (rand.next() - 0.5) * u * 1.4
            } else {
                a + u * 0.31
            };
            let start =
                P(p.0, p.1 + u * u * if blade { 23. } else { 32. }).polar(a, run * scale * travel);
            let end = start.polar(angle, size);
            let c = if blade {
                if j % 4 == 0 {
                    ROSE
                } else {
                    MINT
                }
            } else if !hot || j % 8 == 4 {
                CYAN
            } else if j % 3 == 0 {
                FIRE
            } else {
                GOLD
            };
            let width = if blade {
                (1.8 + sz * 3.8) * (0.57 + 0.43 * u)
            } else if main {
                3.5
            } else {
                0.72 + sz * 1.74
            };
            let energy = v * if main { 1.28 } else { 0.86 };
            self.line(start, end, width * v * scale, c, energy, SHARD);
            if blade && main {
                self.line(start, end, 1.8, WHITE, energy * 0.61, 1.);
            } else if !blade && (main || j % 4 == 0) {
                self.line(
                    start.polar(a, -run * travel * 0.55),
                    end,
                    4.8,
                    c,
                    energy * 0.74,
                    1.,
                );
                self.line(start, end, 1.5, WHITE, energy * 0.66, 1.);
            }
        }
    }
    pub fn hit(&mut self, h: Hit, t: f32, theme: Theme, compact: bool) {
        if theme == Theme::Peak {
            return; // A single persistent mountain is drawn by Peak::frame.
        }
        let p = P::from(h.xy);
        let hot = h.combo >= 4;
        let back = h.kind == Kind::Delete;
        let blade = theme == Theme::Blade;
        let heavy = h.burst || h.kind == Kind::Enter;
        let prev = h.from.map(P::from);
        let scale = if h.burst {
            1.66
        } else if hot {
            1.12
        } else {
            0.88
        };
        let dir = if blade {
            if h.combo % 2 == 1 || heavy {
                -0.49
            } else {
                0.47
            }
        } else {
            prev.map_or(-0.28, |q| {
                (p.1 - q.1).atan2(p.0 - q.0) - if p.0 >= q.0 { 0.24 } else { -0.24 }
            })
        };
        if t < 260. && !back {
            let e = (1. - t / 260.).powi(2);
            if blade {
                self.ray(p, dir, 28. * scale, 9., MINT, e);
                self.ray(p, dir, 18. * scale, 3., WHITE, e);
            } else {
                let color = if hot { GOLD } else { CYAN };
                let r = scale * (9. + 40. * e);
                self.line(P(p.0 - r, p.1), P(p.0 + r, p.1), r, color, 1.4 * e, STAR);
                self.ray(p, 0., r * 1.75, 4., color, 0.89 * e);
                self.ray(p, PI / 2., r * 1.35, 3., WHITE, 0.71 * e);
            }
        }
        if compact {
            return;
        }
        if !back {
            if blade {
                self.cut(
                    p,
                    dir,
                    t,
                    scale,
                    if hot && !heavy && h.combo % 2 == 0 {
                        ROSE
                    } else {
                        MINT
                    },
                );
                if heavy {
                    self.cut(p, 0.53, t - 40., scale * 0.66, ROSE)
                }
                if let Some(q) = prev {
                    let e = (1. - t / 151.).max(0.);
                    let d = (q.0 - p.0).hypot(q.1 - p.1);
                    self.line(q, p, (d * 0.095).min(26.), MINT, e * 0.41, CUT);
                }
            } else {
                if let Some(q) = prev {
                    self.bolt(q, p, h.combo.wrapping_mul(3149), t, false, hot);
                }
                if h.kind == Kind::Enter {
                    self.bolt(P(p.0 - 62., 0.), p, 5171, t, true, true)
                }
            }
            if (!blade && h.burst) || h.kind == Kind::Space {
                self.corona(p, t, h.kind == Kind::Space)
            }
        }
        self.debris(h, t, blade, dir);
        if h.burst {
            self.edge(t, blade)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_finite_geometry() {
        let mut scene = Scene::new();
        let mut keys = crate::input::Input::new();
        for code in crate::input::DEMO {
            let hit = keys.tap(code, std::time::Duration::ZERO).unwrap();
            for theme in [Theme::Storm, Theme::Blade] {
                for age in [0., 67., 200., 500., 605.] {
                    scene.strokes.clear();
                    scene.hit(hit, age, theme, false);
                    assert!(scene
                        .strokes
                        .iter()
                        .all(|s| s.endpoints.iter().all(|f| f.is_finite())));
                    if age == 605. {
                        assert!(scene.strokes.is_empty())
                    }
                    if age == 0. {
                        assert!(!scene.strokes.is_empty())
                    }
                }
            }
        }
        assert_eq!(scene.overflow, 0);
    }
}
