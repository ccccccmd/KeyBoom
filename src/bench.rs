use crate::{
    engine::Pipe,
    fx::Theme,
    input::{Input, DEMO},
};
use std::{
    fs::{self, File},
    io::Write,
    mem::size_of,
    thread::sleep,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::FILETIME,
    System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2},
        Threading::{GetCurrentProcess, GetProcessHandleCount, GetProcessTimes},
    },
};
mod idle;
pub use idle::idle_bench;
mod desktop_load;
mod music;
pub use desktop_load::{composition, peak_load, residency};
pub use music::music_load;

#[derive(Clone, Copy)]
enum Pattern {
    Single,
    Slow,
    Typing,
    Long,
    Burst,
    Stress,
    Idle,
    First,
    Demo,
    GlobalNormal,
    GlobalFast,
    GlobalBurst,
    GlobalFirst,
}
impl Pattern {
    fn item(self, i: u64) -> (u64, usize) {
        let index = i as usize;
        match self {
            Self::Single => (2000 * i, 30),
            Self::Slow => (500 * i, [30, 38][index % 2]),
            Self::Typing => (200 * i, DEMO[index % 8]),
            Self::GlobalNormal => (200 * i, 0),
            Self::GlobalFast => (100 * i, 0),
            Self::Long => (100 * i, [2, 28][index % 2]),
            Self::Burst => (3000 * (i / 8) + 150 * (i % 8), DEMO[index % 8]),
            Self::GlobalBurst => (3000 * (i / 8) + 150 * (i % 8), 0),
            Self::Stress => (10 * i, [30, 38][index % 2]),
            Self::Idle => (u64::MAX, 0),
            Self::First => (i * 5000, 30),
            Self::GlobalFirst => (i * 5000, 0),
            Self::Demo => (i / 8 * 3000, 0),
        }
    }
}

fn cpu() -> u64 {
    let mut times = [FILETIME::default(); 4];
    let [a, b, c, d] = &mut times;
    unsafe { GetProcessTimes(GetCurrentProcess(), a, b, c, d).unwrap() };
    let value = |t: &FILETIME| ((t.dwHighDateTime as u64) << 32) + t.dwLowDateTime as u64;
    value(c) + value(d)
}

fn memory() -> (usize, usize, u32) {
    unsafe {
        let p = GetCurrentProcess();
        let len = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let mut m = PROCESS_MEMORY_COUNTERS_EX2 {
            cb: len,
            ..Default::default()
        };
        let mut n = 0;
        let _ = GetProcessHandleCount(p, &mut n);
        if GetProcessMemoryInfo(p, (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX2).cast(), len)
            .is_err()
        {
            return (0, 0, n);
        }
        (m.PrivateWorkingSetSize, m.PrivateUsage, n)
    }
}
fn quantile(v: &mut [u32], pct: usize) -> String {
    if v.is_empty() {
        return String::new();
    }
    v.sort_unstable();
    v[(v.len() * pct).div_ceil(100) - 1].to_string()
}
fn mib(v: usize) -> String {
    if v == 0 {
        String::new()
    } else {
        format!("{:.2}", v as f64 / 1048576.)
    }
}

fn measure(
    log: &mut File,
    pipe: &Pipe,
    name: &str,
    pattern: Pattern,
    theme: Theme,
    seconds: u64,
) -> Option<()> {
    let idle = matches!(pattern, Pattern::Idle);
    let mut input = Input::new();
    let mut rhythm = crate::guard::Rhythm::default();
    let mut memory_samples = Vec::with_capacity(620);
    let mut enqueue = Vec::with_capacity(620);
    let mut dropped = 0;
    let mut max_delay = 0;
    let mut i = 0;
    let mut arcs = 0;
    let mut bursts = 0;
    pipe.sample()?;
    let c0 = cpu();
    let epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis();
    let start = Instant::now();
    let duration = Duration::from_secs(seconds);
    let mut next_sample = if idle { duration } else { Duration::ZERO };
    memory_samples.push(memory());
    while start.elapsed() < duration {
        let (ms, scan) = pattern.item(i);
        let elapsed = start.elapsed();
        if ms < seconds * 1000 && elapsed.as_millis() >= ms as u128 {
            let arrival = Instant::now();
            max_delay = max_delay.max(elapsed.as_micros().saturating_sub(ms as u128 * 1000));
            if matches!(pattern, Pattern::Demo) {
                if name == "cold_demo" && !pipe.enable() {
                    return None;
                }
                if pipe.play(theme) {
                    enqueue.push(arrival.elapsed().as_micros() as u32);
                } else {
                    dropped += 8;
                }
                i += 8;
                continue;
            }
            if name != "base" {
                let hit = match pattern {
                    Pattern::GlobalNormal
                    | Pattern::GlobalFast
                    | Pattern::GlobalBurst
                    | Pattern::GlobalFirst => rhythm.synthetic_tap(arrival)?,
                    _ => input.tap(scan, elapsed)?,
                };
                if name == "recreate" && !pipe.enable() {
                    return None;
                }
                let queued = pipe.send(hit, arrival, theme);
                if queued {
                    enqueue.push(arrival.elapsed().as_micros() as u32)
                } else {
                    dropped += 1;
                }
                arcs += hit.from.is_some() as u32;
                bursts += hit.burst as u32;
            }
            i += 1;
            continue;
        }
        if elapsed >= next_sample {
            memory_samples.push(memory());
            next_sample += Duration::from_millis(100);
        }
        let next = duration.min(next_sample).min(Duration::from_millis(ms));
        sleep(next.saturating_sub(start.elapsed()));
    }
    let dt = start.elapsed().as_secs_f64();
    let cpu_ms = (cpu() - c0) as f64 / 10000. / dt;
    memory_samples.push(memory());
    let end = memory_samples.last().copied()?;
    let mut stats = pipe.sample()?;
    arcs += stats.demo_arcs;
    bursts += stats.demo_bursts;
    let mut ws: Vec<_> = memory_samples.iter().map(|m| m.0).collect();
    ws.sort_unstable();
    let peak_commit = memory_samples.iter().map(|m| m.1).max()?;
    let n = stats.submit_us.len();
    let row = [
        name.to_owned(),
        format!("{dt:.3}"),
        i.to_string(),
        arcs.to_string(),
        bursts.to_string(),
        format!("{cpu_ms:.4}"),
        format!(
            "{:.4}",
            cpu_ms / 10. / std::thread::available_parallelism().ok()?.get() as f64
        ),
        mib(ws[ws.len() / 2]),
        mib(ws[(ws.len() * 95).div_ceil(100) - 1]),
        mib(*ws.last()?),
        mib(peak_commit),
        end.2.to_string(),
        stats.frames.to_string(),
        stats.clears.to_string(),
        stats.peak.to_string(),
        stats.overflow.to_string(),
        dropped.to_string(),
        stats.late.to_string(),
        stats.merged.to_string(),
        n.to_string(),
        max_delay.to_string(),
        quantile(&mut enqueue, 99),
        quantile(&mut stats.submit_us, 50),
        quantile(&mut stats.submit_us, 95),
        quantile(&mut stats.submit_us, 99),
        quantile(&mut stats.submit_us, 100),
        stats.reduced.to_string(),
        epoch.to_string(),
        stats.init_us.to_string(),
        stats.first_us.len().to_string(),
        quantile(&mut stats.first_us, 50),
        quantile(&mut stats.first_us, 95),
        quantile(&mut stats.first_us, 100),
    ];
    writeln!(log, "{}", row.join(",")).ok()?;
    log.flush().ok()?;
    Some(())
}

fn log(name: &str) -> Option<File> {
    fs::create_dir_all("measurements").ok()?;
    let mut file = File::create(format!("measurements/{name}-{}.csv", std::process::id())).ok()?;
    writeln!(file,"phase,seconds,generated,arcs,bursts,cpu_ms_s,cpu_pct,private_median_mib,private_p95_mib,private_peak_mib,commit_peak_mib,handles,presents,clears,peak_strokes,stroke_overflow,queue_drop,stale_drop,merged,submitted_hits,max_schedule_slip_us,enqueue_p99_us,submit_p50_us,submit_p95_us,submit_p99_us,submit_max_us,reduced_hit_frames,start_unix_ms,device_init_us,demos,trigger_p50_us,trigger_p95_us,trigger_max_us").ok()?;
    Some(file)
}

pub fn desktop(pipe: Pipe, quick: bool) -> Option<()> {
    use Pattern::*;
    use Theme::*;
    let mut file = log(if quick { "desktop-quick" } else { "desktop" })?;
    let sec = if quick { 3 } else { 60 };
    measure(
        &mut file,
        &pipe,
        "base",
        Idle,
        Storm,
        if quick { 1 } else { 6 },
    )?;
    measure(&mut file, &pipe, "cold_demo", Demo, Storm, 3)?;
    measure(
        &mut file,
        &pipe,
        "warmup",
        Demo,
        Blade,
        if quick { 3 } else { 9 },
    )?;
    measure(&mut file, &pipe, "storm_demo", Demo, Storm, sec)?;
    measure(&mut file, &pipe, "blade_demo", Demo, Blade, sec)?;
    measure(&mut file, &pipe, "idle", Idle, Blade, sec)?;
    measure(&mut file, &pipe, "wake_demo", Demo, Storm, 3)?;
    measure(&mut file, &pipe, "storm_typing", Typing, Storm, sec)?;
    // Include the last animation's tail in a separate row.
    measure(&mut file, &pipe, "tail", Idle, Storm, 1)?;
    Some(())
}

pub fn run(pipe: Pipe, quick: bool, recheck: bool) -> Option<()> {
    use Pattern::*;
    use Theme::*;
    let mut file = log(if recheck {
        "recheck"
    } else if quick {
        "quick"
    } else {
        "bench"
    })?;
    let sec = if quick { 3 } else { 60 };
    let short = if quick { 1 } else { 10 };
    if !recheck {
        measure(&mut file, &pipe, "base", Typing, Storm, short)?;
        measure(&mut file, &pipe, "input", Typing, Storm, short)?;
    }
    if !pipe.enable() {
        return None;
    }
    sleep(Duration::from_millis(700));
    if recheck {
        measure(&mut file, &pipe, "warmup", Typing, Storm, 10)?;
        sleep(Duration::from_millis(850));
    }
    measure(&mut file, &pipe, "first", First, Storm, 1)?;
    for (name, p, t) in [
        ("storm_typing", Typing, Storm),
        ("storm_burst", Burst, Storm),
        ("blade_typing", Typing, Blade),
        ("blade_burst", Burst, Blade),
    ] {
        if recheck && (name == "storm_burst" || name == "blade_typing") {
            continue;
        }
        sleep(Duration::from_millis(800));
        measure(&mut file, &pipe, name, p, t, sec)?;
    }
    sleep(Duration::from_millis(850));
    measure(&mut file, &pipe, "idle", Idle, Blade, sec)?;
    measure(&mut file, &pipe, "wake", First, Blade, 1)?;
    for (name, pattern) in [
        ("single", Single),
        ("slow", Slow),
        ("long", Long),
        ("stress", Stress),
    ] {
        if recheck && name != "stress" {
            continue;
        }
        sleep(Duration::from_millis(800));
        measure(&mut file, &pipe, name, pattern, Storm, short)?;
    }
    sleep(Duration::from_millis(850));
    if !pipe.release() {
        return None;
    }
    sleep(Duration::from_millis(800));
    measure(&mut file, &pipe, "released", Idle, Blade, short)?;
    measure(&mut file, &pipe, "recreate", First, Blade, 1)?;
    Some(())
}

// Hidden composition surface. Only the renderer and the daily rhythm are
// exercised here. No desktop input session is active during the test.
pub fn global_load(pipe: Pipe) -> Option<()> {
    use Pattern::*;
    let mut file = log("global-load")?;
    for (name, pattern, seconds) in [
        ("warmup", GlobalNormal, 6),
        ("normal", GlobalNormal, 60),
        ("burst", GlobalBurst, 60),
        ("blade_normal", GlobalNormal, 60),
        ("blade_burst", GlobalBurst, 60),
        ("idle", Idle, 60),
        ("wake", GlobalFirst, 3),
    ] {
        sleep(Duration::from_millis(800));
        let theme = if name.starts_with("blade_") {
            Theme::Blade
        } else {
            Theme::Storm
        };
        measure(&mut file, &pipe, name, pattern, theme, seconds)?;
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reproducible_minute() {
        use Pattern::*;
        for (pattern, expected) in [
            (Single, (30, 0, 0)),
            (Slow, (120, 0, 15)),
            (Typing, (300, 299, 37)),
            (Long, (600, 599, 75)),
            (Burst, (160, 140, 20)),
            (Stress, (6000, 5999, 750)),
        ] {
            let mut input = Input::new();
            let (mut n, mut arcs, mut bursts) = (0, 0, 0);
            loop {
                let (ms, key) = pattern.item(n);
                if ms >= 60000 {
                    break;
                }
                let hit = input.tap(key, Duration::from_millis(ms)).unwrap();
                arcs += hit.from.is_some() as u32;
                bursts += hit.burst as u32;
                n += 1;
            }
            assert_eq!((n, arcs, bursts), expected);
        }
    }
}
