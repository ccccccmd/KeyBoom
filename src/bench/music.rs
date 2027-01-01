//! Synthetic, opt-in diagnostic. Only the test render stream is muted.
use super::{cpu, log, measure, memory, mib, Pattern};
use crate::{
    engine::{Pipe, CANVAS_IDLE},
    fx::Theme,
    music::timing::Probe,
};
use std::{
    fs::File,
    io::Write,
    thread::sleep,
    time::{Duration, Instant},
};

fn checkpoint(out: &mut File, probe: &Probe, name: &str, cost: u64) -> Option<()> {
    let data = probe.0.lock().ok()?;
    let (ws, commit, handles) = memory();
    writeln!(
        out,
        "{name},{},{},{},{},{},{},{},{},{},{},{:.3},{},{},{},{},{}",
        data.rate,
        data.frames,
        data.driver_us,
        data.starts,
        data.parks,
        data.writes,
        data.records.len(),
        data.errors,
        mib(ws),
        mib(commit),
        cost as f64 / 10000.,
        handles,
        usize::from(data.parks == data.starts),
        data.period,
        data.fill,
        data.empty
    )
    .ok()?;
    out.flush().ok()
}

pub fn music_load(pipe: Pipe, quick: bool) -> Option<()> {
    let mut log = log("music-load")?;
    let path = |name: &str| format!("measurements/music-{name}-{}.csv", std::process::id());
    let mut idle = File::create(path("memory")).ok()?;
    let mut events = File::create(path("delay")).ok()?;
    writeln!(idle,"phase,hz,frames,driver_us,starts,stops,writes,readings,errors,private_mib,commit_mib,cpu_ms,handles,parked,period_frames,fill_frames,empty_callbacks").ok()?;
    writeln!(events, "phase,charge,write_us,clock_us,split_offset_us").ok()?;
    let probe = Probe::default();
    pipe.canvas_idle(Some(CANVAS_IDLE), false).then_some(())?;
    pipe.sample()?;
    sleep(Duration::from_millis(320));
    checkpoint(&mut idle, &probe, "off", 0)?;
    let start = Instant::now();
    pipe.music_probe(probe.clone())?;
    while probe.0.lock().ok()?.rate == 0 {
        if start.elapsed() > Duration::from_secs(6) {
            return None;
        }
        sleep(Duration::from_millis(1));
    }
    let setup = start.elapsed();
    checkpoint(
        &mut idle,
        &probe,
        &format!("ready_{}us", setup.as_micros()),
        0,
    )?;
    let mut count = 0;
    let mut emit = |name: &str| -> Option<usize> {
        sleep(Duration::from_millis(140));
        let data = probe.0.lock().ok()?;
        let n = data.records.len() - count;
        for hit in &data.records[count..] {
            writeln!(
                events,
                "{name},{},{:.1},{:.1},{}",
                hit.charge,
                hit.write_us,
                hit.play_us,
                hit.split_delta_us
                    .map(|v| format!("{v:.1}"))
                    .unwrap_or_default()
            )
            .ok()?;
        }
        count = data.records.len();
        events.flush().ok()?;
        Some(n)
    };
    let mut valid = true;
    for (name, pattern, hz) in [
        ("first", Pattern::GlobalFirst, 1),
        ("normal", Pattern::GlobalNormal, 5),
        ("fast", Pattern::GlobalFast, 10),
    ] {
        pipe.clear();
        let seconds = if hz == 1 {
            1
        } else if quick {
            4
        } else {
            16
        };
        measure(&mut log, &pipe, name, pattern, Theme::Peak, seconds)?;
        valid &= emit(name)? == hz * seconds as usize;
        checkpoint(&mut idle, &probe, name, 0)?;
    }
    if !quick {
        // Vary the cadence, otherwise 100 and 200 ms can stay locked to
        // precisely the same phase of a 10 ms shared audio period.
        pipe.clear();
        let mut rhythm = crate::guard::Rhythm::default();
        for i in 0..96 {
            sleep(Duration::from_millis(63 + (i * 37) % 131));
            let at = Instant::now();
            pipe.send(rhythm.synthetic_tap(at)?, at, Theme::Peak)
                .then_some(())?;
        }
        valid &= pipe.sample()?.submit_us.len() == 96 && emit("varied")? == 96;
        checkpoint(&mut idle, &probe, "varied", 0)?;
    }
    // F3 uses the same sequence as the interactive preview.
    pipe.clear();
    pipe.play(Theme::Peak).then_some(())?;
    sleep(Duration::from_millis(2550));
    valid &= emit("demo")? == 16;
    // Keep the longer idle benchmark comparable with M2.5. Exercise F7
    // through the actual renderer and output clock in the smoke test.
    if quick {
        pipe.sample()?;
        pipe.clear();
        pipe.showcase().then_some(())?;
        sleep(Duration::from_millis(8300));
        let stats = pipe.sample()?;
        valid &= emit("showcase")? == 64 && stats.submit_us.len() == 64 && stats.demo_bursts == 4;
        checkpoint(&mut idle, &probe, "showcase", 0)?;
    }
    for i in 0..if quick { 1 } else { 4 } {
        sleep(Duration::from_secs(5));
        pipe.sample()?;
        if !quick {
            sleep(CANVAS_IDLE + Duration::from_secs(1));
        }
        let a = pipe.sample()?;
        let writes = probe.0.lock().ok()?.writes;
        checkpoint(&mut idle, &probe, &format!("idle_{i}"), 0)?;
        let before = cpu();
        sleep(Duration::from_secs(if !quick && i == 0 { 60 } else { 2 }));
        let cost = cpu() - before;
        let b = pipe.sample()?;
        checkpoint(&mut idle, &probe, &format!("rest_{i}"), cost)?;
        {
            let data = probe.0.lock().ok()?;
            valid &= data.writes == writes
                && data.starts == data.parks
                && b.frames == 0
                && (quick || a.parks == 1);
        }
        let now = Instant::now();
        pipe.send(
            crate::guard::Rhythm::default().synthetic_tap(now)?,
            now,
            Theme::Peak,
        )
        .then_some(())?;
        let t = pipe.sample()?;
        valid &= t.submit_us.len() == 1 && emit("wake")? == 1;
        checkpoint(
            &mut idle,
            &probe,
            &format!("wake_{i}_{}us", t.submit_us.first().copied().unwrap_or(0)),
            0,
        )?;
    }
    pipe.clear();
    pipe.music(false, || {}).then_some(())?;
    sleep(Duration::from_millis(900));
    checkpoint(&mut idle, &probe, "disabled", 0)?;
    let data = probe.0.lock().ok()?;
    valid &= data.errors == 0 && data.starts == data.parks;
    valid.then_some(())
}
