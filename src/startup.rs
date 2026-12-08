// Installs into %LOCALAPPDATA%\EasyAudio and starts at login through the per-user
// Run key, so no admin rights are needed.

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use windows::core::w;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
};
use windows::Win32::System::Threading::DETACHED_PROCESS;

const run_key: windows::core::PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

pub fn install() -> Result<(), String> {
    // a running copy would lock the exe we're about to replace
    match crate::lock()? {
        Some(handle) => unsafe {
            let _ = CloseHandle(handle);
        },
        None => {
            return Err(
                "EasyAudio is running. Stop it first with: taskkill /im easyaudio.exe".into(),
            )
        }
    }

    let local = std::env::var("LOCALAPPDATA").map_err(|_| "LOCALAPPDATA isn't set")?;
    let dir = PathBuf::from(local).join("EasyAudio");
    fs::create_dir_all(&dir).map_err(|e| format!("couldn't create {}: {e}", dir.display()))?;

    let src = std::env::current_exe().map_err(|e| format!("couldn't find the exe: {e}"))?;
    let exe = dir.join("easyaudio.exe");
    // copying a file onto itself would wipe it, which happens when reinstalling from there
    let same = fs::canonicalize(&exe).ok() == fs::canonicalize(&src).ok();
    if !same {
        fs::copy(&src, &exe).map_err(|e| format!("couldn't copy to {}: {e}", exe.display()))?;
    }

    // bring your config along, but don't overwrite one that's already installed
    let cfg = dir.join("config.toml");
    let src_cfg = src.with_file_name("config.toml");
    if !cfg.exists() && src_cfg.exists() {
        fs::copy(&src_cfg, &cfg).map_err(|e| format!("couldn't copy config: {e}"))?;
    }

    let cmd: Vec<u16> = format!("\"{}\"", exe.display())
        .encode_utf16()
        .chain([0])
        .collect();
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            run_key,
            w!("EasyAudio"),
            REG_SZ.0,
            Some(cmd.as_ptr().cast()),
            (cmd.len() * 2) as u32,
        )
    }
    .ok()
    .map_err(|e| format!("couldn't add EasyAudio to startup: {e}"))?;

    // detached with no stdio so it doesn't die or print when this terminal closes
    Command::new(&exe)
        .creation_flags(DETACHED_PROCESS.0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("installed, but couldn't start it: {e}"))?;

    println!("Installed to {} and started.", dir.display());
    println!(
        "It will also start when you log in. Config: {}",
        cfg.display()
    );
    Ok(())
}

pub fn uninstall() -> Result<(), String> {
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, run_key, w!("EasyAudio")) }
        .ok()
        .map_err(|e| format!("couldn't remove EasyAudio from startup: {e}"))?;
    println!("EasyAudio won't start at login anymore.");
    Ok(())
}
