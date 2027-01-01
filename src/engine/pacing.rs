//! Keep animation time separate from the monitor's blocking Present.
//! Only the corner renderer arms a one-shot timer, only while in motion.
//! There is no process-wide timer resolution change.
use super::Command;
use std::{
    sync::{
        mpsc::{Receiver, SyncSender, TryRecvError},
        Arc,
    },
    time::Instant,
};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
    System::Threading::{
        CreateEventW, CreateWaitableTimerExW, SetEvent, SetWaitableTimer, WaitForMultipleObjects,
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS,
    },
};

// Kernel handles remain valid across threads until the last owner leaves.
struct Signal(isize);
impl Signal {
    fn raw(&self) -> HANDLE {
        HANDLE(self.0 as _)
    }
}
impl Drop for Signal {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.raw());
        }
    }
}

#[derive(Clone)]
pub(super) struct Sender {
    tx: SyncSender<Command>,
    ready: Option<Arc<Signal>>,
}

impl Sender {
    pub(super) fn wrap(tx: SyncSender<Command>) -> (Self, Option<Pacer>) {
        let timer = unsafe {
            CreateWaitableTimerExW(
                None,
                None,
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS.0,
            )
        }
        .ok()
        .map(|h| Signal(h.0 as isize));
        let ready = unsafe { CreateEventW(None, false, false, None) }
            .ok()
            .map(|h| Arc::new(Signal(h.0 as isize)));
        let pacer = timer
            .zip(ready)
            .map(|(timer, ready)| Pacer { timer, ready });
        (
            Self {
                tx,
                ready: pacer.as_ref().map(|p| Arc::clone(&p.ready)),
            },
            pacer,
        )
    }
    fn wake(&self) {
        if let Some(signal) = &self.ready {
            unsafe {
                let _ = SetEvent(signal.raw());
            }
        }
    }
    pub(super) fn try_send(&self, c: Command) -> Result<(), ()> {
        self.tx.try_send(c).map_err(|_| ())?;
        self.wake();
        Ok(())
    }
    pub(super) fn send(&self, c: Command) -> Result<(), ()> {
        self.tx.send(c).map_err(|_| ())?;
        self.wake();
        Ok(())
    }
}

pub(super) struct Pacer {
    timer: Signal,
    ready: Arc<Signal>,
}
impl Pacer {
    pub(super) fn wait(&self, rx: &Receiver<Command>, until: Instant) -> Option<Command> {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        let due = -(left.as_nanos().div_ceil(100) as i64);
        let handles = [self.ready.raw(), self.timer.raw()];
        unsafe {
            // A stale notification from the previous frame is harmless.
            // Always check the queue before going back to the timer.
            if SetWaitableTimer(handles[1], &due, 0, None, None, false).is_err() {
                return rx.recv_timeout(left).ok();
            }
            loop {
                match rx.try_recv() {
                    Ok(msg) => return Some(msg),
                    Err(TryRecvError::Disconnected) => return None,
                    Err(TryRecvError::Empty) => {}
                }
                if WaitForMultipleObjects(&handles, false, 32) != WAIT_OBJECT_0 {
                    return None;
                }
            }
        }
    }
}
