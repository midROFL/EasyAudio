// Everything goes through Windows' own media and volume keys, so the usual
// volume pop-up shows and it always hits the current output device.

use crate::config::Action;
use std::mem::size_of;
use windows::core::Result;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    VIRTUAL_KEY, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP,
    VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
};

pub fn perform(action: Action, step: f32) -> Result<()> {
    // each volume key press is 2% and that can't be changed, so a step is several presses
    let presses = (step / 2.0).round().max(1.0) as usize;
    match action {
        Action::PlayPause => send_key(VK_MEDIA_PLAY_PAUSE, 1),
        Action::NextTrack => send_key(VK_MEDIA_NEXT_TRACK, 1),
        Action::PreviousTrack => send_key(VK_MEDIA_PREV_TRACK, 1),
        Action::Stop => send_key(VK_MEDIA_STOP, 1),
        Action::VolumeUp => send_key(VK_VOLUME_UP, presses),
        Action::VolumeDown => send_key(VK_VOLUME_DOWN, presses),
        Action::ToggleMute => send_key(VK_VOLUME_MUTE, 1),
        Action::None => Ok(()),
    }
}

fn send_key(vk: VIRTUAL_KEY, times: usize) -> Result<()> {
    let input = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let press = [input(KEYBD_EVENT_FLAGS(0)), input(KEYEVENTF_KEYUP)];
    let inputs = press.repeat(times);
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        return Err(windows::core::Error::from_thread());
    }
    Ok(())
}
