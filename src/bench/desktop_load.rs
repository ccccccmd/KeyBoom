//! Desktop benchmarks never subscribe to an input source or register hotkeys.
use super::{log, measure, memory, mib, Pattern};
use crate::{
    engine::{Pipe, CANVAS_IDLE},
    fx::Theme,
    gpu::Gpu,
};
use std::{fs::File, io::Write, thread::sleep, time::Duration};

// The extended run keeps a single process alive through 20 real parks.
// The pause spans animation, charge decay and the canvas timeout. All
// timing is for internal synthetic events, never for actual keyboard input.
pub fn peak_load(pipe: Pipe, soak: bool) -> Option<()> {
    use Pattern::*;
    let mut out = log(if soak { "peak-soak" } else { "peak" })?;
    let name = if soak { "peak-cycles" } else { "peak-wake" };
    let mut wake = File::create(format!("measurements/{name}-{}.csv", std::process::id())).ok()?;
    writeln!(wake,"idle_s,idle_cpu_ms,idle_presents,private_idle_mib,commit_idle_mib,parks,park_us,resume_us,submitted,stale,submit_us,returned_us,cycle,handles").ok()?;
    pipe.canvas_idle(Some(CANVAS_IDLE), false).then_some(())?;
    pipe.sample()?;
    let mut valid = true;
    for cycle in 1..=if soak { 20 } else { 1 } {
        if soak {
            let (name, pattern) = if cycle % 2 == 1 {
                ("normal", GlobalNormal)
            } else {
                ("fast", GlobalFast)
            };
            measure(&mut out, &pipe, name, pattern, Theme::Peak, 14)?;
        } else {
            measure(&mut out, &pipe, "first", GlobalFirst, Theme::Peak, 1)?;
            measure(&mut out, &pipe, "normal", GlobalNormal, Theme::Peak, 12)?;
            measure(&mut out, &pipe, "fast", GlobalFast, Theme::Peak, 8)?;
        }
        sleep(Duration::from_secs(5));
        pipe.sample()?;
        let start = std::time::Instant::now();
        let cpu = super::cpu();
        sleep(CANVAS_IDLE + Duration::from_secs(if soak { 2 } else { 5 }));
        let dt = start.elapsed().as_secs_f64();
        let cost = (super::cpu() - cpu) as f64 / 10000.;
        let idle = pipe.sample()?;
        let (ws, commit, handles) = memory();
        let at = std::time::Instant::now();
        let hit = crate::guard::Rhythm::default().synthetic_tap(at)?;
        pipe.send(hit, at, Theme::Peak).then_some(())?;
        let after = pipe.sample()?;
        writeln!(
            wake,
            "{dt:.3},{cost:.3},{},{},{},{},{},{},{},{},{},{},{cycle},{handles}",
            idle.frames,
            mib(ws),
            mib(commit),
            idle.parks,
            idle.park_us,
            after.resume_us,
            after.submit_us.len(),
            after.late,
            after
                .submit_us
                .first()
                .map(u32::to_string)
                .unwrap_or_default(),
            after
                .returned_us
                .first()
                .map(u32::to_string)
                .unwrap_or_default()
        )
        .ok()?;
        wake.flush().ok()?;
        valid &= idle.frames == 0
            && idle.parks == 1
            && ws > 0
            && after.submit_us.len() == 1
            && after.late == 0;
    }
    valid.then_some(())
}

// Interleave the two policies on the same visible desktop. Never count
// warm-up, transitions or the trailing animation as an idle interval.
pub fn composition(pipe: Pipe) -> Option<()> {
    use Theme::*;
    let mut out = log("composition")?;
    sleep(Duration::from_secs(2));
    measure(&mut out, &pipe, "idle_before", Pattern::Idle, Storm, 9)?;
    measure(&mut out, &pipe, "warmup", Pattern::GlobalNormal, Storm, 3)?;
    for (phase, theme, partial) in [
        ("full_storm_1", Storm, false),
        ("partial_storm_1", Storm, true),
        ("partial_blade_1", Blade, true),
        ("full_blade_1", Blade, false),
        ("partial_storm_2", Storm, true),
        ("full_storm_2", Storm, false),
        ("full_blade_2", Blade, false),
        ("partial_blade_2", Blade, true),
    ] {
        sleep(Duration::from_millis(700));
        pipe.partial_updates(partial).then_some(())?;
        measure(&mut out, &pipe, phase, Pattern::GlobalNormal, theme, 7)?;
    }
    sleep(Duration::from_millis(700));
    measure(&mut out, &pipe, "idle_after", Pattern::Idle, Storm, 9)?;
    Some(())
}

pub fn residency(pipe: Pipe) -> Option<()> {
    use Pattern::*;
    let mut out = log("residency")?;
    let mut snapshots =
        File::create(format!("measurements/memory-{}.csv", std::process::id())).ok()?;
    writeln!(snapshots, "phase,private_mib,commit_mib,handles").ok()?;
    let mut snapshot = |name: &str| {
        if name != "parked" {
            sleep(Duration::from_secs(2));
        }
        let (ws, commit, handles) = memory();
        writeln!(snapshots, "{name},{},{},{handles}", mib(ws), mib(commit)).ok()
    };
    snapshot("uia_only")?;
    let device = Gpu::device().ok()?;
    snapshot("device_only")?;
    drop(device);
    snapshot("after_probe")?;
    pipe.canvas_idle(Some(CANVAS_IDLE), false).then_some(())?;
    pipe.enable().then_some(())?;
    pipe.sample()?;
    snapshot("pipeline")?;
    measure(&mut out, &pipe, "typing", GlobalNormal, Theme::Storm, 8)?;
    snapshot("after_typing")?;
    let before = pipe.sample()?;
    if before.parks != 0 {
        return None;
    }
    // One uninterrupted wait. Only the renderer's normal 10 s timer fires.
    let t = std::time::Instant::now();
    let c0 = super::cpu();
    sleep(Duration::from_secs(60));
    let elapsed = t.elapsed().as_secs_f64();
    let cpu_ms = (super::cpu() - c0) as f64 / 10000.;
    let parked = pipe.sample()?;
    snapshot("parked")?;
    let mut wait = File::create(format!("measurements/hold-{}.csv", std::process::id())).ok()?;
    writeln!(
        wait,
        "seconds,cpu_ms,presents,parks,park_us\n{elapsed:.3},{cpu_ms:.3},{},{},{}",
        parked.frames, parked.parks, parked.park_us
    )
    .ok()?;
    if parked.frames != 0 || parked.parks != 1 {
        return None;
    }
    measure(&mut out, &pipe, "wake", GlobalFirst, Theme::Storm, 1)?;
    pipe.release().then_some(())?;
    pipe.sample()?;
    snapshot("released")?;
    Some(())
}
