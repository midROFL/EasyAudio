#![allow(non_upper_case_globals)]
// no console window in release, so it can sit in the background
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod config;
mod gesture;
mod hook;
mod startup;

use config::{Action, Config};
use gesture::{Detector, Gesture, Timing};
use hook::KeyEvent;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};

fn main() {
    let arg = std::env::args().nth(1);
    // Borrow the terminal's console for the options so their output shows. Not for a
    // plain run though, or the background copy would print into whoever started it.
    if arg.is_some() {
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
    if let Err(e) = run(arg.as_deref()) {
        fail(&e);
    }
}

// Two copies would both react to every tap. None means one is already running,
// otherwise keep the handle open for as long as this copy runs.
fn lock() -> Result<Option<HANDLE>, String> {
    unsafe {
        let handle = CreateMutexW(None, true, w!("EasyAudio"))
            .map_err(|e| format!("couldn't check for another copy: {e}"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return Ok(None);
        }
        Ok(Some(handle))
    }
}

// there's usually no console to print to, so errors go in a popup
fn fail(msg: &str) -> ! {
    eprintln!("error: {msg}");
    unsafe {
        MessageBoxW(None, &HSTRING::from(msg), w!("EasyAudio"), MB_ICONERROR);
    }
    std::process::exit(1);
}

fn run(arg: Option<&str>) -> Result<(), String> {
    match arg {
        None => {}
        Some("--detect") => {
            println!("Detect mode: press keys to see their codes. Ctrl+C to quit.");
            return hook::run_detect().map_err(|e| format!("keyboard hook failed: {e}"));
        }
        Some("--install") => return startup::install(),
        Some("--uninstall") => return startup::uninstall(),
        Some(arg) => return Err(format!("unknown option {arg}")),
    }

    let Some(_lock) = lock()? else {
        return Err("EasyAudio is already running.".into());
    };

    let path = config::path();
    let cfg = config::load(&path)?;
    let vk = config::parse_key(&cfg.key).ok_or_else(|| format!("unknown key {:?}", cfg.key))?;

    println!(
        "EasyAudio: listening on {} (config: {})",
        cfg.key,
        path.display()
    );
    let a = &cfg.actions;
    println!(
        "  tap: {:?} | double: {:?} | triple: {:?} | hold: {:?} | tap+hold: {:?}",
        a.single_tap, a.double_tap, a.triple_tap, a.hold, a.tap_hold
    );

    let (tx, rx) = mpsc::channel();
    let worker_cfg = cfg.clone();
    std::thread::spawn(move || {
        if let Err(e) = worker(worker_cfg, rx) {
            fail(&e);
        }
    });

    hook::run(vk, cfg.suppress_key, tx).map_err(|e| format!("keyboard hook failed: {e}"))
}

fn worker(cfg: Config, rx: Receiver<KeyEvent>) -> Result<(), String> {
    let audio =
        audio::Audio::new(cfg.volume_step).map_err(|e| format!("audio init failed: {e}"))?;
    let mut detector = Detector::new(Timing {
        hold: Duration::from_millis(cfg.hold_ms),
        tap_gap: Duration::from_millis(cfg.tap_gap_ms),
        repeat: Duration::from_millis(cfg.repeat_ms.max(10)),
    });

    loop {
        // sleep while idle, but poll mid-gesture so timeouts can fire
        let event = if detector.is_idle() {
            match rx.recv() {
                Ok(ev) => Some(ev),
                Err(_) => return Ok(()),
            }
        } else {
            match rx.recv_timeout(Duration::from_millis(10)) {
                Ok(ev) => Some(ev),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        };

        let gesture = match event {
            Some(KeyEvent::Down(t)) => detector.key_down(t),
            Some(KeyEvent::Up(t)) => detector.key_up(t),
            None => detector.tick(Instant::now()),
        };

        if let Some(g) = gesture {
            let action = action_for(&cfg, g);
            if let Gesture::Hold { repeat: true, .. } = g {
                if !action.repeats() {
                    continue;
                }
            } else {
                println!("{g:?} -> {action:?}");
            }
            if let Err(e) = audio.perform(action) {
                eprintln!("{action:?} failed: {e}");
            }
        }
    }
}

fn action_for(cfg: &Config, g: Gesture) -> Action {
    let a = &cfg.actions;
    match g {
        Gesture::Taps(1) => a.single_tap,
        Gesture::Taps(2) => a.double_tap,
        Gesture::Taps(3) => a.triple_tap,
        Gesture::Hold { taps_before: 0, .. } => a.hold,
        Gesture::Hold { taps_before: 1, .. } => a.tap_hold,
        _ => Action::None,
    }
}
