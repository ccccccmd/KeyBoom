//! Only the hidden benchmark calls this. No real app is eligible.
use super::{cpu, log, measure, memory, mib, Pattern};
use crate::{
    engine::{Pipe, CANVAS_IDLE},
    fx::Theme,
    guard::Rhythm,
};
use std::{
    fs::File,
    io::Write,
    thread::sleep,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, PartialEq)]
enum Policy {
    Keep,
    Canvas,
    Trim,
    Device,
}

impl Policy {
    fn name(self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::Canvas => "canvas",
            Self::Trim => "trim",
            Self::Device => "device",
        }
    }
}

fn stamp() -> Option<u128> {
    Some(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_millis(),
    )
}

pub fn idle_bench(pipe: Pipe, quick: bool) -> Option<()> {
    let mut active = log("idle-load")?;
    let mut out =
        File::create(format!("measurements/idle-wake-{}.csv", std::process::id())).ok()?;
    writeln!(out,"policy,trial,wait_ms,start_ms,wake_ms,idle_cpu_ms,private_before_mib,private_idle_mib,commit_idle_mib,handles,parks,park_us,idle_presents,init_us,resume_us,submitted,stale,submit_us,returned_us").ok()?;
    // Accelerate the deadline for repeat observations, never accelerate the GPU.
    let short = Duration::from_millis(180);
    let long = if quick { short } else { CANVAS_IDLE };
    let repeats = if quick { 3 } else { 30 };
    let mut ok = true;
    for policy in [Policy::Keep, Policy::Canvas, Policy::Trim, Policy::Device] {
        let canvas = matches!(policy, Policy::Canvas | Policy::Trim);
        let trim = policy == Policy::Trim;
        pipe.canvas_idle(canvas.then_some(long), trim)
            .then_some(())?;
        measure(
            &mut active,
            &pipe,
            policy.name(),
            Pattern::GlobalNormal,
            Theme::Storm,
            if quick { 2 } else { 12 },
        )?;
        // Start the idle clock after the last effect has cleared. No polling or
        // sample commands during the long hold. The full-release control sends
        // a single explicit Release to the same renderer at the chosen delay.
        sleep(Duration::from_millis(if quick { 235 } else { 750 }));
        for trial in 1..=repeats {
            let first = trial == 1;
            let long_wait = first && !quick;
            let hold = if long_wait {
                Duration::from_secs(60)
            } else {
                Duration::from_millis(380)
            };
            let first_stats = pipe.sample()?;
            let before = memory().0;
            let start_ms = stamp()?;
            let start = Instant::now();
            let c0 = cpu();
            if policy == Policy::Device {
                sleep(if long_wait { CANVAS_IDLE } else { short });
                pipe.release().then_some(())?;
            }
            sleep(hold.saturating_sub(start.elapsed()));
            let idle_cpu = (cpu() - c0) as f64 / 10_000.;
            let idle = pipe.sample()?;
            let (private, commit, handles) = memory();
            let wait = start.elapsed().as_millis();
            let parks = first_stats.parks + idle.parks;
            let park_us = first_stats.park_us + idle.park_us;
            // Queue the next deadline before this hit. It only starts after the
            // next transparent clear. Rebuild time counts against the original hit.
            if first {
                pipe.canvas_idle(canvas.then_some(short), trim)
                    .then_some(())?;
            }
            let wake_ms = stamp()?;
            let at = Instant::now();
            if policy == Policy::Device {
                pipe.enable().then_some(())?;
            }
            let hit = Rhythm::default().next(at);
            pipe.send(
                hit,
                at,
                if trial % 2 == 1 {
                    Theme::Storm
                } else {
                    Theme::Blade
                },
            )
            .then_some(())?;
            let response = pipe.sample()?;
            let n = response.submit_us.len();
            let submit = response
                .submit_us
                .first()
                .map(u32::to_string)
                .unwrap_or_default();
            let returned = response
                .returned_us
                .first()
                .map(u32::to_string)
                .unwrap_or_default();
            writeln!(out,"{},{trial},{wait},{start_ms},{wake_ms},{idle_cpu:.4},{},{},{},{handles},{parks},{park_us},{},{},{},{n},{},{submit},{returned}",
                policy.name(),mib(before),mib(private),mib(commit),
                idle.frames,response.init_us,response.resume_us,response.late).ok()?;
            out.flush().ok()?;
            // Device recreation is a negative control, never a shipping policy.
            if policy != Policy::Device {
                ok &= parks == u32::from(canvas)
                    && n == 1
                    && response.late == 0
                    && (!long_wait || idle.frames == 0);
            }
            sleep(Duration::from_millis(435));
        }
    }
    ok.then_some(())
}
