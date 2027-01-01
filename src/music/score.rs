//! Original 118 BPM electronic score. No files, key identities or wall-clock
//! queries. Both the preview and the output device run this same sample clock.
use crate::fx::Finale;
use std::f32::consts::TAU;

const BPM: u64 = 118;
const ROOTS: [i32; 4] = [38, 34, 41, 36];
const CHORDS: [[i32; 5]; 4] = [
    [50, 53, 57, 60, 64],
    [46, 50, 53, 57, 60],
    [53, 57, 60, 64, 67],
    [48, 55, 60, 62, 64],
];
const SCALE: [i32; 10] = [62, 65, 67, 69, 72, 74, 77, 79, 81, 84];
const POLYPHONY: usize = 32;

#[derive(Clone, Copy, PartialEq)]
enum Sound {
    Glass,
    Pad,
    Bass,
    Kick,
    Hat,
    Clap,
    Sub,
    Bell,
}
use Sound::*;

#[derive(Clone, Copy)]
struct Voice {
    sound: Sound,
    phase: f32,
    step: f32,
    vibrato: f32,
    left: f32,
    right: f32,
    elapsed: u32,
    duration: u32,
    attack: u32,
    delay: u32,
    envelope: f32,
    fall: f32,
    prev: f32,
}

impl Voice {
    const EMPTY: Self = Self {
        sound: Glass,
        phase: 0.,
        step: 0.,
        vibrato: 0.,
        left: 0.,
        right: 0.,
        elapsed: 0,
        duration: 0,
        attack: 1,
        delay: 0,
        envelope: 0.,
        fall: 0.,
        prev: 0.,
    };
}

fn sine(t: f32) -> f32 {
    (TAU * t).sin()
}

pub(super) struct Score {
    rate: u32,
    frame: u64,
    next: u64,
    step: u64,
    drive: f32,
    last: u64,
    charge: u8,
    chord: usize,
    melody: i32,
    random: u32,
    voices: [Voice; POLYPHONY],
    echo: Vec<[f32; 2]>,
    head: usize,
    wet: [f32; 2],
    duck: f32,
}

impl Score {
    pub(super) fn new(rate: u32) -> Self {
        Self {
            rate,
            frame: 0,
            next: 0,
            step: 0,
            drive: 0.,
            last: 0,
            charge: 0,
            chord: 0,
            melody: 3,
            random: 0x14c7f1,
            voices: [Voice::EMPTY; POLYPHONY],
            echo: vec![[0.; 2]; (rate as u64 * 45 / BPM) as usize],
            head: 0,
            wet: [0.; 2],
            duck: 0.,
        }
    }
    pub(super) fn reset(&mut self) {
        self.voices.fill(Voice::EMPTY);
        self.echo.fill([0.; 2]);
        self.wet = [0.; 2];
        self.duck = 0.;
        self.frame = 0;
        self.step = 0;
        self.next = 0;
        self.charge = 0;
        self.last = 0;
    }
    pub(super) fn quiet(&self) -> bool {
        self.charge == 0 || (self.frame - self.last) * 10 >= u64::from(self.rate) * 22
    }
    fn random(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random
    }
    fn note(&mut self, sound: Sound, midi: i32, gain: f32, pan: f32, offset: u32) {
        let rate = self.rate as f32;
        let (attack, seconds, decay) = match sound {
            Glass => (0.0014, 0.42, 5.3),
            Pad => (0.110, 1.92, 1.65),
            Bass => (0.007, 0.23, 2.1),
            Kick => (0.001, 0.31, 5.5),
            Hat => (0.001, 0.09, 5.),
            Clap => (0.002, 0.16, 4.8),
            Sub => (0.006, 0.67, 4.6),
            Bell => (0.003, 0.34, 4.9),
        };
        let freq = 440. * 2f32.powf((midi - 69) as f32 / 12.);
        let mut slot = 0;
        let mut min = f32::MAX;
        for (i, v) in self.voices.iter().enumerate() {
            if v.duration == 0 {
                slot = i;
                break;
            }
            let level = (v.left + v.right) * v.envelope;
            if level < min {
                min = level;
                slot = i;
            }
        }
        self.voices[slot] = Voice {
            sound,
            step: freq / rate,
            left: gain * (1. - pan).sqrt(),
            right: gain * (1. + pan).sqrt(),
            duration: (seconds * rate) as u32,
            attack: (attack * rate) as u32,
            delay: offset,
            envelope: 1.,
            fall: (-decay / (seconds * rate)).exp(),
            ..Voice::EMPTY
        };
    }
    // Every hit has an unquantized transient. Only the backing follows the grid.
    // The crest is scheduled against the visual compression, not the next beat.
    pub(super) fn hit(&mut self, charge: u8, drop: Option<u32>, finale: Finale) {
        let restart = self.charge == 0 || self.frame - self.last > self.rate as u64 * 14 / 10;
        if restart {
            self.next = self.frame;
            self.step = 0;
        }
        let spacing = (self.frame - self.last) as f32 / self.rate as f32;
        self.drive = if restart {
            0.
        } else {
            0.62 * self.drive + 0.38 * ((0.30 - spacing) / 0.20).clamp(0., 1.)
        };
        self.last = self.frame;
        self.charge = charge;
        let r = self.random();
        self.melody = (self.melody + [-2, -1, 1, 2, 1, -1, 0][r as usize % 7]).clamp(0, 9);
        let octave = if charge >= 10 && self.melody < 6 && (r >> 8) % 5 < 2 {
            12
        } else {
            0
        };
        let note = if charge.is_multiple_of(4) {
            CHORDS[self.chord][1 + ((charge / 4 - 1) as usize % 4)] + 12
        } else {
            SCALE[self.melody as usize] + octave
        };
        let pan = (r >> 16) as f32 / 131072. - 0.25;
        self.note(
            Glass,
            note,
            0.145 + charge as f32 * 0.0032 - self.drive * 0.024,
            pan,
            0,
        );
        if self.drive > 0.42 && charge >= 5 && charge % 2 == 1 {
            self.note(Bell, note + 12, self.drive * 0.06, -pan, 0);
        }
        if charge.is_multiple_of(4) {
            self.note(Bell, CHORDS[self.chord][2] + 12, 0.06, -0.38, 0);
            self.note(Bell, CHORDS[self.chord][3] + 12, 0.05, 0.38, 0);
        }
        if let Some(drop_delay) = drop {
            self.note(Kick, 33, 0.48, 0., drop_delay);
            self.note(Sub, 34, 0.23, 0., drop_delay);
            self.note(Hat, 60, 0.15, 0.22, drop_delay);
            // All accents share the same clock as the opening of the fault.
            match finale {
                Finale::Cut => (),
                Finale::Magma => {
                    self.note(Clap, 60, 0.11, -0.32, drop_delay + self.rate * 36 / 1000);
                    self.note(Kick, 31, 0.29, 0.08, drop_delay + self.rate * 77 / 1000);
                }
                Finale::Thunder => {
                    self.note(Clap, 60, 0.175, -0.4, drop_delay);
                    self.note(Hat, 60, 0.13, 0.45, drop_delay + self.rate / 24);
                    self.note(Sub, 31, 0.20, 0., drop_delay + self.rate / 11);
                }
                Finale::Eclipse => {
                    for (i, pitch) in CHORDS[self.chord].iter().take(4).enumerate() {
                        self.note(
                            Glass,
                            pitch + 24,
                            0.085,
                            0.6 - i as f32 * 0.4,
                            drop_delay + self.rate * 24 * i as u32 / 1000,
                        );
                    }
                    self.note(Clap, 60, 0.14, 0., drop_delay + self.rate * 7 / 20);
                }
            }
            for (i, pitch) in CHORDS[self.chord].iter().enumerate() {
                self.note(
                    Bell,
                    pitch + 12,
                    0.115,
                    (i as f32 - 2.) * 0.28,
                    drop_delay + self.rate * 45 * i as u32 / 1000,
                );
            }
            self.chord = (self.chord + 1) % 4;
            self.next = self.frame + u64::from(drop_delay) + self.rate as u64 * 15 / BPM;
            self.step = 0;
        } else if charge == 1 && !restart {
            self.next = self.frame;
            self.step = 0;
        }
    }
    fn grid(&mut self) {
        let n = self.step;
        self.step += 1;
        let rate = self.rate as u64;
        // Change the next subdivision only. Never delay a key to a beat.
        let bpm = BPM + (self.drive * 18.) as u64;
        self.next += ((n + 1) * rate * 15 / bpm) - (n * rate * 15 / bpm);
        let age = self.frame - self.last;
        // Stop feeding the arrangement promptly. Let existing notes ring out.
        if age * 10 > rate * 7 || self.charge == 16 {
            return;
        }
        if n > 0 && n.is_multiple_of(16) {
            self.chord = (self.chord + 1) % 4;
        }
        let chord = CHORDS[self.chord];
        let root = ROOTS[self.chord];
        let power = self.charge;
        if n.is_multiple_of(16) {
            for (i, m) in chord.iter().enumerate().take(4) {
                self.note(Pad, *m, 0.032, [-0.6, 0.45, -0.25, 0.65][i], 0);
            }
        }
        if n.is_multiple_of(2) {
            self.note(
                Bass,
                root + match n % 16 {
                    6 | 14 => 7,
                    10 => 12,
                    _ => 0,
                },
                0.188,
                0.,
                0,
            );
        }
        if power >= 4 && (n.is_multiple_of(4) || self.drive > 0.68 && power >= 10 && n % 8 == 6) {
            self.note(Kick, 33, 0.355, 0., 0);
        }
        if power >= 8 && n % 8 == 4 {
            self.note(Clap, 60, 0.128, 0.04, 0);
        }
        if power >= 8 && n % 4 == 2 || power >= 12 && n % 2 == 1 {
            self.note(
                Hat,
                60,
                if n % 2 == 0 { 0.064 } else { 0.032 },
                if n % 2 == 0 { -0.32 } else { 0.4 },
                0,
            );
        }
        if (12..15).contains(&power) {
            let i = [0, 2, 4, 1, 3, 1, 4, 2][n as usize % 8];
            self.note(
                Bell,
                chord[i] + 12,
                0.049,
                if i % 2 == 1 { -0.51 } else { 0.51 },
                0,
            );
        }
    }
    pub(super) fn sample(&mut self) -> [f32; 2] {
        if self.quiet() {
            return [0.; 2];
        }
        if self.frame >= self.next {
            self.grid();
        }
        let rate = self.rate as f32;
        let age = (self.frame - self.last) as f32 / rate;
        self.frame += 1;
        let noise = self.random() as i32 as f32 / 2147483648.;
        let mut mix = [0.; 2];
        let mut send = [0.; 2];
        self.duck = (self.duck - 6. / rate).max(0.);
        for v in &mut self.voices {
            if v.duration == 0 {
                continue;
            }
            if v.delay > 0 {
                v.delay -= 1;
                continue;
            }
            let p = v.phase;
            let t = v.elapsed as f32 / rate;
            let mut step = v.step;
            let sample = match v.sound {
                Glass => {
                    let fm = sine(2. * p + v.vibrato) * v.envelope * 0.19;
                    0.78 * sine(p + fm) + 0.22 * sine(2. * p + v.vibrato)
                }
                Bell => 0.83 * sine(p) + 0.17 * sine(3. * p),
                Pad => 0.54 * sine(p) + 0.46 * sine(p + v.vibrato) + 0.18 * sine(2. * p),
                Bass => {
                    (sine(p) * 0.82 + sine(2. * p) * 0.27 + sine(3. * p) * 0.14)
                        * (1. - self.duck * 0.72)
                }
                Kick => {
                    if v.elapsed == 0 {
                        self.duck = 1.;
                    }
                    step = (45. + 111. * (-49. * t).exp()) / rate;
                    sine(p) + 0.12 * noise * (1. - t * 150.).max(0.)
                }
                Sub => {
                    step = (32. + 63. * (-9. * t).exp()) / rate;
                    sine(p)
                }
                Hat | Clap => {
                    let hp = noise - v.prev;
                    v.prev = noise;
                    if v.sound == Hat {
                        0.52 * hp
                    } else {
                        v.vibrato += 0.28 * (hp - v.vibrato);
                        v.vibrato
                            * (if t < 0.043 {
                                0.75 + 0.65 * sine(t * 72.)
                            } else {
                                0.8
                            })
                    }
                }
            };
            if v.sound != Clap {
                v.vibrato += step * 0.0033;
            }
            v.phase += step;
            if v.phase >= 1. {
                v.phase -= 1.;
            }
            let env = v.envelope
                * (v.elapsed as f32 / v.attack as f32).min(1.)
                * ((v.duration - v.elapsed) as f32 / (rate * 0.032)).min(1.);
            v.envelope *= v.fall;
            v.elapsed += 1;
            if v.elapsed >= v.duration {
                v.duration = 0;
            }
            let lead = matches!(v.sound, Glass | Bell | Pad);
            for (i, g) in [v.left, v.right].into_iter().enumerate() {
                let a = sample * env * g;
                mix[i] += a;
                if lead {
                    send[i] += a;
                }
            }
        }
        let echo = self.echo[self.head];
        let fade = ((2.2 - age) * 2.).clamp(0., 1.);
        for i in 0..2 {
            self.wet[i] += 0.34 * (echo[1 - i] - self.wet[i]);
            self.echo[self.head][i] = send[i] + 0.32 * self.wet[i];
            let x = (mix[i] + 0.265 * self.wet[i]) * 1.22;
            mix[i] = fade * 0.8 * x / (1. + x.abs());
        }
        self.head = (self.head + 1) % self.echo.len();
        mix
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits_sound_immediately_and_idle_is_silent() {
        for rate in [44_100, 48_000, 96_000] {
            let mut music = Score::new(rate);
            assert_eq!(music.sample(), [0.; 2]);
            music.hit(1, None, Finale::Cut);
            assert!((0..rate / 500).any(|_| music.sample()[0].abs() > 0.001));
            for _ in 0..rate * 23 / 10 {
                music.sample();
            }
            assert!(music.quiet());
            assert_eq!(music.sample(), [0.; 2]);
            music.hit(1, None, Finale::Cut);
            assert!((0..rate / 500).any(|_| music.sample()[0].abs() > 0.001));
            music.reset();
            assert_eq!(music.sample(), [0.; 2]);
        }
    }
    #[test]
    fn polyphony_is_bounded_and_drop_does_not_latch() {
        let mut music = Score::new(48_000);
        for n in 1..=97 {
            let level = (n - 1) % 16 + 1;
            music.hit(level, (level == 16).then_some(2400), Finale::Eclipse);
            for _ in 0..1472 {
                assert!(music
                    .sample()
                    .into_iter()
                    .all(|s| s.is_finite() && s.abs() <= 0.8));
            }
        }
        assert_eq!(music.charge, 1);
        assert_eq!(music.voices.len(), POLYPHONY);
    }
    #[test]
    fn layers_follow_the_peak_not_the_key_or_tempo() {
        for charge in [1, 3, 4, 7, 8, 11, 12, 15, 16] {
            let mut score = Score::new(48_000);
            score.hit(charge, (charge == 16).then_some(2700), Finale::Magma);
            for _ in 0..13000 {
                score.sample();
            }
            let has = |s| score.voices.iter().any(|v| v.sound == s && v.duration > 0);
            assert_eq!(has(Kick), charge >= 4);
            assert_eq!(has(Sub), charge == 16);
            assert_eq!(has(Hat), (8..16).contains(&charge));
        }
    }
    // scripts/site-gifs.mjs puts the last hit at frame 20/25. The first
    // frame is partway through the charge, so let the score play into it.
    #[test]
    #[ignore = "render the website soundtrack with the desktop synthesizer"]
    fn website_loop() {
        const RATE: u32 = 48_000;
        const STEP: u32 = RATE / 8;
        const CYCLE: u32 = 16 * STEP;
        const START: u32 = 4 * CYCLE + 15 * STEP - RATE * 20 / 25;
        const LENGTH: u32 = 4 * CYCLE;
        const BLEND: usize = (RATE / 32) as usize;
        let mut score = Score::new(RATE);
        let mut clip = Vec::with_capacity(LENGTH as usize + BLEND);
        for frame in 0..START + LENGTH + BLEND as u32 {
            if frame % STEP == 0 {
                let level = (frame / STEP % 16 + 1) as u8;
                score.hit(level, (level == 16).then_some(RATE * 4 / 60), Finale::Cut);
            }
            let sample = score.sample();
            if frame >= START {
                clip.push(sample);
            }
        }
        // Carry the previous tail over the seam, before the next attack at 50 ms.
        for i in 0..BLEND {
            let x = i as f32 / BLEND as f32;
            let mix = x * x * (3. - 2. * x);
            for ch in 0..2 {
                let tail = clip[LENGTH as usize + i][ch];
                clip[i][ch] = tail + (clip[i][ch] - tail) * mix;
            }
        }
        let mut pcm = Vec::with_capacity(LENGTH as usize * 4);
        for sample in clip[..LENGTH as usize].iter().flatten() {
            pcm.extend_from_slice(&((sample * 32767.) as i16).to_le_bytes());
        }
        write_clip("target/music/peak-loop.wav", RATE, &pcm);
    }

    #[test]
    #[ignore = "write the synthetic audition clip, no input or capture"]
    fn audition() {
        let rate = 48_000u32;
        let frames = rate * 12;
        let mut music = Score::new(rate);
        let mut pcm = Vec::with_capacity(frames as usize * 4);
        let hits = crate::music::audition_hits();
        let mut charge = crate::fx::Charge::default();
        let start = std::time::Instant::now();
        let mut n = 0;
        for frame in 0..frames {
            if hits.get(n) == Some(&frame) {
                let pulse = charge
                    .strike(start + std::time::Duration::from_secs_f64(frame as f64 / rate as f64));
                music.hit(
                    pulse.charge,
                    pulse
                        .split
                        .map(|at| ((at - pulse.at).as_secs_f64() * rate as f64).round() as u32),
                    pulse.finale,
                );
                n += 1;
            }
            for sample in music.sample() {
                pcm.extend_from_slice(&((sample * 32767.) as i16).to_le_bytes());
            }
        }
        write_clip("target/music/KeyBoom-M2.6.1.wav", rate, &pcm);
    }

    fn write_clip(path: &str, rate: u32, pcm: &[u8]) {
        use std::{fs, io::Write};
        fs::create_dir_all("target/music").unwrap();
        let mut f = fs::File::create(path).unwrap();
        let len = pcm.len() as u32;
        for chunk in [
            &b"RIFF"[..],
            &(len + 36).to_le_bytes(),
            b"WAVEfmt ",
            &16u32.to_le_bytes(),
            &1u16.to_le_bytes(),
            &2u16.to_le_bytes(),
            &rate.to_le_bytes(),
            &(rate * 4).to_le_bytes(),
            &4u16.to_le_bytes(),
            &16u16.to_le_bytes(),
            b"data",
            &len.to_le_bytes(),
            pcm,
        ] {
            f.write_all(chunk).unwrap();
        }
    }
}
