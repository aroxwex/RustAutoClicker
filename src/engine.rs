use std::ptr::null;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::OnceLock;
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows_sys::Win32::System::Threading::{
    CreateWaitableTimerExW, SetWaitableTimer, WaitForSingleObject, INFINITE,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEINPUT,
};

pub static CPS: AtomicU32 = AtomicU32::new(20);

pub static BUTTON: AtomicU32 = AtomicU32::new(0);

pub static JITTER: AtomicU32 = AtomicU32::new(0);

pub static REQUESTED: AtomicBool = AtomicBool::new(false);

pub static TARGET_OK: AtomicBool = AtomicBool::new(true);

pub static DUTY: AtomicU32 = AtomicU32::new(50);

pub static UNLIMITED: AtomicBool = AtomicBool::new(false);

pub static LIMIT: AtomicU64 = AtomicU64::new(0);

pub static CLICKS: AtomicU64 = AtomicU64::new(0);

static ENGINE: OnceLock<Thread> = OnceLock::new();

pub fn should_run() -> bool {
    REQUESTED.load(Relaxed) && TARGET_OK.load(Relaxed)
}

pub fn wake() {
    if let Some(t) = ENGINE.get() {
        t.unpark();
    }
}

pub fn start() {
    if let Ok(handle) = thread::Builder::new().name("engine".into()).spawn(run) {
        let _ = ENGINE.set(handle.thread().clone());
    }
}

struct Rng(u64);
impl Rng {
    fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

struct Timer {
    handle: HANDLE,
    high_res: bool,
}

impl Timer {
    fn new() -> Self {
        let h = unsafe { CreateWaitableTimerExW(null(), null(), 0x2, 0x1F0003) };
        if !h.is_null() {
            return Self {
                handle: h,
                high_res: true,
            };
        }
        let h = unsafe { CreateWaitableTimerExW(null(), null(), 0, 0x1F0003) };
        Self {
            handle: h,
            high_res: false,
        }
    }

    fn wait(&self, d: Duration) {
        if self.handle.is_null() {
            thread::sleep(d);
            return;
        }
        let units = (d.as_nanos() / 100).max(1) as i64;
        let due: i64 = -units;
        unsafe {
            if SetWaitableTimer(self.handle, &due, 0, None, null(), 0) != 0 {
                WaitForSingleObject(self.handle, INFINITE);
            } else {
                thread::sleep(d);
            }
        }
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe { CloseHandle(self.handle) };
        }
    }
}

fn mouse_input(flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send_clicks(buf: &mut Vec<INPUT>, count: usize, button: u32) {
    let (down, up) = match button {
        1 => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
        2 => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        _ => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
    };
    let mut remaining = count;
    while remaining > 0 {
        let n = remaining.min(128);
        buf.clear();
        for _ in 0..n {
            buf.push(mouse_input(down));
            buf.push(mouse_input(up));
        }
        unsafe {
            SendInput(
                buf.len() as u32,
                buf.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
        }
        remaining -= n;
    }
    CLICKS.fetch_add(count as u64, Relaxed);
}

fn send_edge(buf: &mut Vec<INPUT>, button: u32, down: bool) {
    let flag = match (button, down) {
        (1, true) => MOUSEEVENTF_MIDDLEDOWN,
        (1, false) => MOUSEEVENTF_MIDDLEUP,
        (2, true) => MOUSEEVENTF_RIGHTDOWN,
        (2, false) => MOUSEEVENTF_RIGHTUP,
        (_, true) => MOUSEEVENTF_LEFTDOWN,
        (_, false) => MOUSEEVENTF_LEFTUP,
    };
    buf.clear();
    buf.push(mouse_input(flag));
    unsafe {
        SendInput(1, buf.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}

pub fn release_button() {
    let mut buf = Vec::with_capacity(1);
    send_edge(&mut buf, BUTTON.load(Relaxed), false);
}

fn sleep_until(timer: &Timer, until: Instant) {
    loop {
        if !should_run() {
            return;
        }
        let now = Instant::now();
        if now >= until {
            return;
        }
        timer.wait((until - now).min(Duration::from_millis(20)));
    }
}

fn run() {
    let timer = Timer::new();
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ Instant::now().elapsed().as_nanos() as u64 | 1);
    let mut buf: Vec<INPUT> = Vec::with_capacity(256);

    loop {
        while !should_run() {
            thread::park();
        }

        if !timer.high_res {
            unsafe { timeBeginPeriod(1) };
        }

        let mut next = Instant::now();
        let mut done: u64 = 0;
        let mut last_poll = Instant::now();
        while should_run() {
            if last_poll.elapsed() >= Duration::from_millis(40) {
                last_poll = Instant::now();
                if !crate::input::hold_still_pressed(BUTTON.load(Relaxed)) {
                    REQUESTED.store(false, Relaxed);
                    crate::input::release_hotkey();
                    crate::input::notify();
                    break;
                }
            }
            let cps = if UNLIMITED.load(Relaxed) {
                5000.0
            } else {
                CPS.load(Relaxed).max(1) as f64
            };
            let button = BUTTON.load(Relaxed);
            let jitter = JITTER.load(Relaxed) as f64 / 100.0;
            let duty = DUTY.load(Relaxed).min(99) as f64 / 100.0;
            let limit = LIMIT.load(Relaxed);

            let tick = (1.0 / cps).max(0.001);
            let per_tick = (cps * tick).round().max(1.0) as usize;

            if per_tick == 1 && tick >= 0.004 && duty > 0.0 {
                send_edge(&mut buf, button, true);
                let hold = (tick * duty).clamp(0.001, tick - 0.001);
                sleep_until(&timer, Instant::now() + Duration::from_secs_f64(hold));
                send_edge(&mut buf, button, false);
                CLICKS.fetch_add(1, Relaxed);
                done += 1;
            } else {
                let n = if limit > 0 {
                    per_tick.min(limit.saturating_sub(done) as usize)
                } else {
                    per_tick
                };
                send_clicks(&mut buf, n, button);
                done += n as u64;
            }

            if limit > 0 && done >= limit {
                REQUESTED.store(false, Relaxed);
                crate::input::notify();
                break;
            }

            let mut wait = tick;
            if jitter > 0.0 {
                wait *= 1.0 + (rng.next_f64() * 2.0 - 1.0) * jitter;
            }
            next += Duration::from_secs_f64(wait.max(0.0002));

            let now = Instant::now();
            if now > next + Duration::from_millis(50) {
                next = now;
            }
            sleep_until(&timer, next);
        }

        if !timer.high_res {
            unsafe { timeEndPeriod(1) };
        }
    }
}
