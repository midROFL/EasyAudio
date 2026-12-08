use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::OnceLock;
use std::time::Instant;
use windows::core::Result;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, WH_KEYBOARD_LL,
    WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

#[derive(Debug, Clone, Copy)]
pub enum KeyEvent {
    Down(Instant),
    Up(Instant),
}

// The hook callback is a plain fn with no context pointer, so its settings live here.
static trigger: AtomicU32 = AtomicU32::new(0);
static suppress: AtomicBool = AtomicBool::new(true);
static detect: AtomicBool = AtomicBool::new(false);
static sender: OnceLock<Sender<KeyEvent>> = OnceLock::new();

unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let down = matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let up = matches!(wparam.0 as u32, WM_KEYUP | WM_SYSKEYUP);

        if detect.load(Ordering::Relaxed) {
            if down {
                let name = crate::config::key_name(kb.vkCode);
                println!("key = \"0x{:02X}\"   ({name})", kb.vkCode);
            }
            return CallNextHookEx(None, code, wparam, lparam);
        }

        // skip injected keys so the media keys we send ourselves can't loop back
        let injected = kb.flags.0 & LLKHF_INJECTED.0 != 0;
        if kb.vkCode == trigger.load(Ordering::Relaxed) && !injected {
            if let Some(tx) = sender.get() {
                let now = Instant::now();
                if down {
                    let _ = tx.send(KeyEvent::Down(now));
                } else if up {
                    let _ = tx.send(KeyEvent::Up(now));
                }
            }
            if suppress.load(Ordering::Relaxed) {
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

// prints every key press instead of handling gestures
pub fn run_detect() -> Result<()> {
    detect.store(true, Ordering::Relaxed);
    let (tx, _) = std::sync::mpsc::channel();
    run(0, false, tx)
}

// blocks for the life of the program
pub fn run(vk: u32, block: bool, tx: Sender<KeyEvent>) -> Result<()> {
    trigger.store(vk, Ordering::Relaxed);
    suppress.store(block, Ordering::Relaxed);
    let _ = sender.set(tx);
    unsafe {
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), None, 0)?;
        // a low-level hook only gets called while this thread pumps messages
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnhookWindowsHookEx(hook);
    }
    Ok(())
}
