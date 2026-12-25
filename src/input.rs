use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicU8, AtomicUsize,
    Ordering::{Relaxed, SeqCst},
};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_SZ,
};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RIDEV_INPUTSINK, RID_INPUT, RIM_TYPEKEYBOARD,
};
use windows_sys::Win32::UI::Shell::{
    ExtractIconExW, ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD,
    NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::engine;
use crate::keys::{combo_active, Capture, MAX_COMBO};

pub use crate::keys::normalize;

const WM_REV_RECONFIG: u32 = WM_APP + 1;
const WM_TRAY: u32 = WM_APP + 2;
const WM_REV_QUIT: u32 = WM_APP + 3;
const WM_REV_SHOW: u32 = WM_APP + 4;
const WM_REV_REPAINT: u32 = WM_APP + 5;
const TRAY_RETRY_TIMER: usize = 1;
const HOOK_WATCHDOG_TIMER: usize = 2;

pub const WINDOW_TITLE: &str = concat!("RustAutoClicker v", env!("APP_VERSION"));
const TRAY_CLASS: &str = "RustAutoClickerTrayWnd";
const CAPTURE_TIMEOUT_MS: u64 = 30_000;
const RI_KEY_BREAK_FLAG: u16 = 0x0001;
const RI_KEY_E0_FLAG: u16 = 0x0002;

pub static COMBO: Mutex<Vec<u32>> = Mutex::new(Vec::new());
pub static MODE_TOGGLE: AtomicBool = AtomicBool::new(false);
pub static FILTER_ON: AtomicBool = AtomicBool::new(false);
pub static APPS: Mutex<Vec<String>> = Mutex::new(Vec::new());
pub static LANG_IDX: AtomicU8 = AtomicU8::new(0);
pub static TRAY_RGBA: OnceLock<Vec<u8>> = OnceLock::new();

pub static CAPTURING: AtomicBool = AtomicBool::new(false);
pub static CAP_LIVE: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static ARMED: AtomicBool = AtomicBool::new(false);
static CAP_START_MS: AtomicU64 = AtomicU64::new(0);
static CAP_RESET: AtomicBool = AtomicBool::new(false);
static CAP_RESULT: Mutex<Option<Vec<u32>>> = Mutex::new(None);

static KEYBOARD_OK: AtomicBool = AtomicBool::new(false);
static MOUSE_HOOK: AtomicUsize = AtomicUsize::new(0);
static KB_HOOK: AtomicUsize = AtomicUsize::new(0);
static MSG_HWND: AtomicUsize = AtomicUsize::new(0);
static TASKBAR_MSG: AtomicU32 = AtomicU32::new(0);
static TRAY_HICON: AtomicUsize = AtomicUsize::new(0);
static TRAY_ADDED: AtomicBool = AtomicBool::new(false);
static HELP_CLICKED: AtomicBool = AtomicBool::new(false);
static HELP_HWND: AtomicUsize = AtomicUsize::new(0);
static OLD_PROC: AtomicUsize = AtomicUsize::new(0);
static CTX: OnceLock<egui::Context> = OnceLock::new();
static TARGET_TX: OnceLock<Mutex<Sender<()>>> = OnceLock::new();

thread_local! {
    static CAPTURE: RefCell<Capture> = RefCell::new(Capture::default());
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn repaint() {
    if let Some(c) = CTX.get() {
        c.request_repaint();
    }
}

pub fn notify() {
    repaint();
}

fn repaint_async() {
    let h = MSG_HWND.load(SeqCst);
    if h != 0 {
        unsafe { PostMessageW(h as HWND, WM_REV_REPAINT, 0, 0) };
    }
}

fn key_down(vk: u32) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

pub fn keyboard_available() -> bool {
    KEYBOARD_OK.load(SeqCst)
}

pub fn set_combo(combo: &[u32]) -> bool {
    let mut cleaned: Vec<u32> = Vec::new();
    for &k in combo {
        let k = normalize(k);
        if k != 0 && !cleaned.contains(&k) && cleaned.len() < MAX_COMBO {
            cleaned.push(k);
        }
    }
    match COMBO.lock() {
        Ok(mut c) => {
            if *c == cleaned {
                false
            } else {
                *c = cleaned;
                true
            }
        }
        Err(_) => false,
    }
}

pub fn hold_still_pressed(clicked_button: u32) -> bool {
    if MODE_TOGGLE.load(Relaxed) {
        return true;
    }
    let Ok(c) = COMBO.try_lock() else {
        return true;
    };
    if c.is_empty() {
        return true;
    }
    let clicked_vk = match clicked_button {
        0 => 0x01,
        1 => 0x04,
        _ => 0x02,
    };
    if c.contains(&clicked_vk) {
        return true;
    }
    c.iter().all(|&k| key_down(k))
}

pub fn release_hotkey() {
    ARMED.store(false, SeqCst);
}

pub fn begin_capture() {
    engine::REQUESTED.store(false, SeqCst);
    ARMED.store(false, SeqCst);
    if let Ok(mut r) = CAP_RESULT.lock() {
        *r = None;
    }
    if let Ok(mut l) = CAP_LIVE.lock() {
        l.clear();
    }
    CAP_RESET.store(true, SeqCst);
    CAP_START_MS.store(now_ms(), SeqCst);
    CAPTURING.store(true, SeqCst);
    reconfigure();
}

pub fn cancel_capture() {
    CAPTURING.store(false, SeqCst);
    CAP_RESET.store(true, SeqCst);
    if let Ok(mut l) = CAP_LIVE.lock() {
        l.clear();
    }
    reconfigure();
    repaint();
}

pub fn take_capture_result() -> Option<Vec<u32>> {
    CAP_RESULT.lock().ok().and_then(|mut r| r.take())
}

fn finish_capture(combo: Vec<u32>) {
    let result = if combo.len() == 1 && combo[0] == 0x1B {
        Vec::new()
    } else {
        combo
    };
    if let Ok(mut r) = CAP_RESULT.lock() {
        *r = Some(result);
    }
    CAPTURING.store(false, SeqCst);
    if let Ok(mut l) = CAP_LIVE.lock() {
        l.clear();
    }
    reconfigure();
    repaint_async();
}

fn capture_event(vk: u32, down: bool) -> bool {
    let outcome = CAPTURE.with(|c| {
        let mut c = c.borrow_mut();
        if CAP_RESET.swap(false, SeqCst) {
            c.reset();
        }
        c.event(vk, down)
    });
    if let Some(live) = outcome.live {
        if let Ok(mut l) = CAP_LIVE.try_lock() {
            *l = live;
        }
        repaint_async();
    }
    if let Some(done) = outcome.done {
        finish_capture(done);
    }
    outcome.swallow
}

fn target_ok() -> bool {
    !FILTER_ON.load(Relaxed) || engine::TARGET_OK.load(Relaxed)
}

fn activation_event(vk: u32, down: bool) {
    let all_down = {
        let Ok(combo) = COMBO.try_lock() else {
            return;
        };
        match combo_active(&combo, vk, down, key_down) {
            Some(v) => v,
            None => return,
        }
    };

    let was_down = ARMED.swap(all_down, SeqCst);
    let requested = engine::REQUESTED.load(SeqCst);
    let next = if MODE_TOGGLE.load(Relaxed) {
        if !all_down || was_down {
            return;
        }
        !requested
    } else if !all_down {
        false
    } else if was_down {
        return;
    } else {
        true
    };

    if next == requested || (next && !target_ok()) {
        return;
    }
    engine::REQUESTED.store(next, SeqCst);
    if next {
        engine::wake();
    }
    repaint_async();
}

fn handle_key(vk: u32, down: bool) -> bool {
    let vk = normalize(vk);
    if CAPTURING.load(SeqCst) {
        return capture_event(vk, down);
    }
    if !down && CAPTURE.with(|c| c.borrow_mut().release_pending(vk)) {
        return true;
    }
    activation_event(vk, down);
    false
}

fn check_capture_timeout() {
    if CAPTURING.load(SeqCst)
        && now_ms().saturating_sub(CAP_START_MS.load(SeqCst)) > CAPTURE_TIMEOUT_MS
    {
        cancel_capture();
    }
}

unsafe extern "system" fn kb_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        check_capture_timeout();
        let k = &*(lparam as *const KBDLLHOOKSTRUCT);
        if k.flags & LLKHF_INJECTED == 0 {
            let swallow = match wparam as u32 {
                WM_KEYDOWN | WM_SYSKEYDOWN => handle_key(k.vkCode, true),
                WM_KEYUP | WM_SYSKEYUP => handle_key(k.vkCode, false),
                _ => false,
            };
            if swallow {
                return 1;
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn ms_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        check_capture_timeout();
        let m = &*(lparam as *const MSLLHOOKSTRUCT);
        if m.flags & LLMHF_INJECTED == 0 {
            let swallow = match wparam as u32 {
                WM_MBUTTONDOWN => handle_key(0x04, true),
                WM_MBUTTONUP => handle_key(0x04, false),
                WM_XBUTTONDOWN | WM_XBUTTONUP => {
                    let which = (m.mouseData >> 16) & 0xFFFF;
                    let vk = if which == 1 { 0x05 } else { 0x06 };
                    handle_key(vk, wparam as u32 == WM_XBUTTONDOWN)
                }
                _ => false,
            };
            if swallow {
                return 1;
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

unsafe fn install_mouse_hook(hinst: *mut c_void) {
    let old = MOUSE_HOOK.swap(0, SeqCst);
    if old != 0 {
        UnhookWindowsHookEx(old as _);
    }
    let h = SetWindowsHookExW(WH_MOUSE_LL, Some(ms_proc), hinst, 0);
    MOUSE_HOOK.store(h as usize, SeqCst);
}

unsafe fn install_keyboard_hook(hinst: *mut c_void) -> bool {
    let old = KB_HOOK.swap(0, SeqCst);
    if old != 0 {
        UnhookWindowsHookEx(old as _);
    }
    let h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_proc), hinst, 0);
    KB_HOOK.store(h as usize, SeqCst);
    !h.is_null()
}

unsafe fn update_mouse_hook() {
    let uses_mouse = COMBO
        .lock()
        .map(|c| c.iter().any(|k| (0x04..=0x06).contains(k)))
        .unwrap_or(false);
    let need = CAPTURING.load(SeqCst) || uses_mouse;
    let cur = MOUSE_HOOK.load(SeqCst);
    if need && cur == 0 {
        install_mouse_hook(GetModuleHandleW(null()));
    } else if !need && cur != 0 {
        UnhookWindowsHookEx(cur as _);
        MOUSE_HOOK.store(0, SeqCst);
    }
}

unsafe fn refresh_hooks() {
    let hinst = GetModuleHandleW(null());
    if MOUSE_HOOK.load(SeqCst) != 0 {
        install_mouse_hook(hinst);
    }
    if KB_HOOK.load(SeqCst) != 0 {
        install_keyboard_hook(hinst);
    }
}

pub fn reconfigure() {
    let h = MSG_HWND.load(SeqCst);
    if h != 0 {
        unsafe { PostMessageW(h as HWND, WM_REV_RECONFIG, 0, 0) };
    }
}

unsafe fn register_raw_keyboard(hwnd: HWND) -> bool {
    let device = RAWINPUTDEVICE {
        usUsagePage: 0x01,
        usUsage: 0x06,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: hwnd,
    };
    RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) != 0
}

unsafe fn on_raw_input(handle: HRAWINPUT) {
    let header = size_of::<RAWINPUTHEADER>() as u32;
    let mut size = 0u32;
    if GetRawInputData(handle, RID_INPUT, null_mut(), &mut size, header) != 0 || size == 0 {
        return;
    }
    let mut buf = [0u64; 64];
    if size as usize > size_of::<[u64; 64]>() {
        return;
    }
    if GetRawInputData(
        handle,
        RID_INPUT,
        buf.as_mut_ptr() as *mut c_void,
        &mut size,
        header,
    ) != size
    {
        return;
    }
    let raw = &*(buf.as_ptr() as *const RAWINPUT);
    if raw.header.dwType != RIM_TYPEKEYBOARD {
        return;
    }
    let kb = raw.data.keyboard;
    let vk = kb.VKey as u32;
    if vk == 0 || vk >= 0xFF {
        return;
    }
    if kb.MakeCode == 0x2A && kb.Flags & RI_KEY_E0_FLAG != 0 {
        return;
    }
    check_capture_timeout();
    handle_key(vk, kb.Flags & RI_KEY_BREAK_FLAG == 0);
}

pub fn exe_icon(path: &str) -> Option<(usize, usize, Vec<u8>)> {
    unsafe {
        let wpath = wide(path);
        let mut large: HICON = null_mut();
        if ExtractIconExW(wpath.as_ptr(), 0, &mut large, null_mut(), 1) == 0 || large.is_null() {
            return None;
        }
        let mut info: ICONINFO = zeroed();
        if GetIconInfo(large, &mut info) == 0 {
            DestroyIcon(large);
            return None;
        }
        let mut bm: BITMAP = zeroed();
        GetObjectW(
            info.hbmColor,
            size_of::<BITMAP>() as i32,
            &mut bm as *mut _ as *mut c_void,
        );
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        let mut result = None;
        if w > 0 && h > 0 && !info.hbmColor.is_null() {
            let mut bmi: BITMAPINFO = zeroed();
            bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            let n = (w * h * 4) as usize;
            let mut px = vec![0u8; n];
            let hdc = GetDC(null_mut());
            let lines = GetDIBits(
                hdc,
                info.hbmColor,
                0,
                h as u32,
                px.as_mut_ptr() as *mut c_void,
                &mut bmi,
                DIB_RGB_COLORS,
            );
            if lines > 0 {
                if px.chunks_exact(4).all(|c| c[3] == 0) && !info.hbmMask.is_null() {
                    let mut mask = vec![0u8; n];
                    let mut mbmi = bmi;
                    GetDIBits(
                        hdc,
                        info.hbmMask,
                        0,
                        h as u32,
                        mask.as_mut_ptr() as *mut c_void,
                        &mut mbmi,
                        DIB_RGB_COLORS,
                    );
                    for (p, m) in px.chunks_exact_mut(4).zip(mask.chunks_exact(4)) {
                        p[3] = if m[0] == 0 { 255 } else { 0 };
                    }
                }
                for p in px.chunks_exact_mut(4) {
                    p.swap(0, 2);
                }
                result = Some((w as usize, h as usize, px));
            }
            ReleaseDC(null_mut(), hdc);
        }
        if !info.hbmColor.is_null() {
            DeleteObject(info.hbmColor);
        }
        if !info.hbmMask.is_null() {
            DeleteObject(info.hbmMask);
        }
        DestroyIcon(large);
        result
    }
}

pub fn set_autostart(enable: bool) {
    unsafe {
        let mut key: HKEY = null_mut();
        let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_SET_VALUE, &mut key) != 0 {
            return;
        }
        let name = wide("RustAutoClicker");
        if enable {
            if let Ok(exe) = std::env::current_exe() {
                let value = wide(&format!("\"{}\" --tray", exe.display()));
                RegSetValueExW(
                    key,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    value.as_ptr() as *const u8,
                    (value.len() * 2) as u32,
                );
            }
        } else {
            RegDeleteValueW(key, name.as_ptr());
        }
        RegCloseKey(key);
    }
}

unsafe fn make_hicon() -> HICON {
    let cached = TRAY_HICON.load(SeqCst);
    if cached != 0 {
        return cached as HICON;
    }
    let size = 32u32;
    let fallback = || LoadIconW(null_mut(), IDI_APPLICATION);
    let Some(rgba) = TRAY_RGBA.get() else {
        return fallback();
    };
    if rgba.len() != (size * size * 4) as usize {
        return fallback();
    }
    let mut xor = Vec::with_capacity(rgba.len());
    let mut and = vec![0u8; (size * size / 8) as usize];
    for (i, px) in rgba.chunks_exact(4).enumerate() {
        xor.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
        if px[3] == 0 {
            let (row, col) = (i as u32 / size, i as u32 % size);
            and[(row * (size / 8) + col / 8) as usize] |= 0x80 >> (col % 8);
        }
    }
    let h = CreateIcon(
        GetModuleHandleW(null()),
        size as i32,
        size as i32,
        1,
        32,
        and.as_ptr(),
        xor.as_ptr(),
    );
    if h.is_null() {
        return fallback();
    }
    TRAY_HICON.store(h as usize, SeqCst);
    h
}

unsafe fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = make_hicon();
    for (i, c) in wide(WINDOW_TITLE)
        .iter()
        .take(nid.szTip.len() - 1)
        .enumerate()
    {
        nid.szTip[i] = *c;
    }
    nid
}

unsafe fn add_tray_icon(hwnd: HWND) -> bool {
    let nid = tray_data(hwnd);
    let ok = Shell_NotifyIconW(NIM_ADD, &nid) != 0;
    TRAY_ADDED.store(ok, SeqCst);
    ok
}

pub fn tray_available() -> bool {
    TRAY_ADDED.load(SeqCst)
}

unsafe fn quit(hwnd: HWND) {
    engine::release_button();
    let nid = tray_data(hwnd);
    Shell_NotifyIconW(NIM_DELETE, &nid);
    std::process::exit(0);
}

unsafe fn tray_menu(hwnd: HWND) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let german = LANG_IDX.load(Relaxed) == 1;
    let show_txt = if german { "Anzeigen" } else { "Show" };
    let quit_txt = if german { "Beenden" } else { "Quit" };
    AppendMenuW(menu, MF_STRING, 1, wide(show_txt).as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, 2, wide(quit_txt).as_ptr());
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        hwnd,
        null(),
    );
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);
    match cmd {
        1 => show_main_window(),
        2 => quit(hwnd),
        _ => {}
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_INPUT => {
            on_raw_input(lparam as HRAWINPUT);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_REV_RECONFIG => {
            update_mouse_hook();
            0
        }
        WM_REV_REPAINT => {
            repaint();
            0
        }
        WM_REV_QUIT => {
            quit(hwnd);
            0
        }
        WM_REV_SHOW => {
            show_main_window();
            0
        }
        WM_TRAY => {
            match (lparam as u32) & 0xFFFF {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => show_main_window(),
                WM_RBUTTONUP => tray_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_TIMER => {
            match wparam {
                TRAY_RETRY_TIMER => {
                    if add_tray_icon(hwnd) {
                        KillTimer(hwnd, TRAY_RETRY_TIMER);
                    }
                }
                HOOK_WATCHDOG_TIMER => refresh_hooks(),
                _ => {}
            }
            0
        }
        m if m != 0 && m == TASKBAR_MSG.load(Relaxed) => {
            add_tray_icon(hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn already_running() -> bool {
    unsafe {
        let name = wide("Local\\RustAutoClickerSingleInstance");
        let h = CreateMutexW(null(), 0, name.as_ptr());
        if h.is_null() {
            return false;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(h);
            let tray = FindWindowW(wide(TRAY_CLASS).as_ptr(), null());
            if !tray.is_null() {
                PostMessageW(tray, WM_REV_SHOW, 0, 0);
            }
            return true;
        }
        false
    }
}

struct FindCtx {
    pid: u32,
    found: HWND,
}

unsafe extern "system" fn find_cb(hwnd: HWND, lparam: LPARAM) -> i32 {
    let c = &mut *(lparam as *mut FindCtx);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == c.pid {
        let mut buf = [0u16; 64];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if n > 0 && String::from_utf16_lossy(&buf[..n as usize]) == WINDOW_TITLE {
            c.found = hwnd;
            return 0;
        }
    }
    1
}

fn find_main() -> HWND {
    unsafe {
        let mut c = FindCtx {
            pid: GetCurrentProcessId(),
            found: null_mut(),
        };
        EnumWindows(Some(find_cb), &mut c as *mut _ as LPARAM);
        c.found
    }
}

pub fn show_main_window() {
    unsafe {
        let h = find_main();
        if !h.is_null() {
            ShowWindow(h, SW_SHOW);
            ShowWindow(h, SW_RESTORE);
            SetForegroundWindow(h);
        }
    }
    repaint();
}

pub fn hide_main_window() {
    unsafe {
        let h = find_main();
        if !h.is_null() {
            ShowWindow(h, SW_HIDE);
        }
    }
}

unsafe extern "system" fn help_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_SYSCOMMAND && (wparam & 0xFFF0) == SC_CONTEXTHELP as usize {
        HELP_CLICKED.store(true, SeqCst);
        repaint();
        return 0;
    }
    let old: WNDPROC = std::mem::transmute(OLD_PROC.load(SeqCst));
    CallWindowProcW(old, hwnd, msg, wparam, lparam)
}

pub fn ensure_help_button() {
    let mut hwnd = HELP_HWND.load(SeqCst) as HWND;
    if hwnd.is_null() {
        hwnd = find_main();
        if hwnd.is_null() {
            return;
        }
        HELP_HWND.store(hwnd as usize, SeqCst);
    }
    unsafe {
        if OLD_PROC.load(SeqCst) == 0 {
            let old = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
            OLD_PROC.store(old as usize, SeqCst);
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, help_proc as *const () as isize);
        }
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if style & WS_EX_CONTEXTHELP as isize == 0 {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_CONTEXTHELP as isize);
            SetWindowPos(
                hwnd,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
}

pub fn take_help_click() -> bool {
    HELP_CLICKED.swap(false, SeqCst)
}

pub fn open_url(url: &str) {
    unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(url).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn quit_app() {
    let h = MSG_HWND.load(SeqCst);
    if h != 0 {
        unsafe { PostMessageW(h as HWND, WM_REV_QUIT, 0, 0) };
    } else {
        engine::release_button();
        std::process::exit(0);
    }
}

fn process_path(hwnd: HWND) -> String {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return String::new();
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

fn exe_name(path: &str) -> String {
    path.rsplit('\\').next().unwrap_or("").to_lowercase()
}

pub fn refresh_target() {
    let ok = if !FILTER_ON.load(Relaxed) {
        true
    } else {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            false
        } else {
            let name = exe_name(&process_path(hwnd));
            !name.is_empty() && APPS.lock().map(|a| a.contains(&name)).unwrap_or(false)
        }
    };
    let prev = engine::TARGET_OK.swap(ok, SeqCst);
    if ok {
        engine::wake();
    }
    if prev != ok {
        repaint();
    }
}

fn request_target_refresh() {
    if let Some(tx) = TARGET_TX.get() {
        if let Ok(tx) = tx.lock() {
            let _ = tx.send(());
        }
    }
}

fn spawn_target_worker() {
    let (tx, rx) = channel::<()>();
    if TARGET_TX.set(Mutex::new(tx)).is_err() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("target".into())
        .spawn(move || {
            while rx.recv().is_ok() {
                while rx.try_recv().is_ok() {}
                refresh_target();
            }
        });
}

unsafe extern "system" fn fg_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    request_target_refresh();
}

unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> i32 {
    let list = &mut *(lparam as *mut Vec<(String, String, String)>);
    if IsWindowVisible(hwnd) == 0 {
        return 1;
    }
    if (GetWindowLongW(hwnd, GWL_EXSTYLE) as u32) & WS_EX_TOOLWINDOW != 0 {
        return 1;
    }
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return 1;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == GetCurrentProcessId() {
        return 1;
    }
    let mut t = vec![0u16; len as usize + 1];
    let n = GetWindowTextW(hwnd, t.as_mut_ptr(), t.len() as i32);
    if n <= 0 {
        return 1;
    }
    let title = String::from_utf16_lossy(&t[..n as usize]);
    let path = process_path(hwnd);
    let exe = exe_name(&path);
    if exe.is_empty() || list.iter().any(|(e, _, _)| *e == exe) {
        return 1;
    }
    list.push((exe, title, path));
    1
}

pub fn list_windows() -> Vec<(String, String, String)> {
    let mut v: Vec<(String, String, String)> = Vec::new();
    unsafe { EnumWindows(Some(enum_cb), &mut v as *mut _ as LPARAM) };
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

pub fn start(ctx: egui::Context) {
    let _ = CTX.set(ctx);
    spawn_target_worker();
    let _ = std::thread::Builder::new()
        .name("input".into())
        .spawn(|| unsafe { run() });
}

unsafe fn run() {
    let hinst = GetModuleHandleW(null());
    let class = wide(TRAY_CLASS);
    let wc = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: null_mut(),
        hCursor: null_mut(),
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: class.as_ptr(),
    };
    RegisterClassW(&wc);
    let hwnd = CreateWindowExW(
        0,
        class.as_ptr(),
        class.as_ptr(),
        0,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        hinst,
        null(),
    );
    if hwnd.is_null() {
        return;
    }
    MSG_HWND.store(hwnd as usize, SeqCst);
    TASKBAR_MSG.store(
        RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
        SeqCst,
    );

    let keyboard = register_raw_keyboard(hwnd) || install_keyboard_hook(hinst);
    KEYBOARD_OK.store(keyboard, SeqCst);

    if !add_tray_icon(hwnd) {
        SetTimer(hwnd, TRAY_RETRY_TIMER, 2000, None);
    }
    SetWinEventHook(
        EVENT_SYSTEM_FOREGROUND,
        EVENT_SYSTEM_FOREGROUND,
        null_mut(),
        Some(fg_proc),
        0,
        0,
        WINEVENT_OUTOFCONTEXT,
    );
    SetTimer(hwnd, HOOK_WATCHDOG_TIMER, 5000, None);
    update_mouse_hook();
    request_target_refresh();

    let mut msg: MSG = zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}
