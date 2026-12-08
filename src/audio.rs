// Media keys go through SendInput. Volume and mute talk to the default output
// device directly so the step size is ours, not Windows' fixed 2%.

use crate::config::Action;
use std::mem::size_of;
use windows::core::Result;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    VIRTUAL_KEY, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP,
};

pub struct Audio {
    enumerator: IMMDeviceEnumerator,
    step: f32,
}

impl Audio {
    // COM is set up per thread, so call this on the thread that runs the actions.
    pub fn new(step: f32) -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let enumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            Ok(Self {
                enumerator,
                step: step / 100.0,
            })
        }
    }

    pub fn perform(&self, action: Action) -> Result<()> {
        match action {
            Action::PlayPause => send_key(VK_MEDIA_PLAY_PAUSE),
            Action::NextTrack => send_key(VK_MEDIA_NEXT_TRACK),
            Action::PreviousTrack => send_key(VK_MEDIA_PREV_TRACK),
            Action::Stop => send_key(VK_MEDIA_STOP),
            Action::VolumeUp => self.change_volume(self.step),
            Action::VolumeDown => self.change_volume(-self.step),
            Action::ToggleMute => self.toggle_mute(),
            Action::None => Ok(()),
        }
    }

    // looked up every time so switching to headphones etc. just works
    fn volume(&self) -> Result<IAudioEndpointVolume> {
        unsafe {
            let device = self.enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
            device.Activate(CLSCTX_ALL, None)
        }
    }

    fn change_volume(&self, delta: f32) -> Result<()> {
        let vol = self.volume()?;
        unsafe {
            let level = (vol.GetMasterVolumeLevelScalar()? + delta).clamp(0.0, 1.0);
            vol.SetMasterVolumeLevelScalar(level, std::ptr::null())?;
            println!("volume {:.0}%", level * 100.0);
        }
        Ok(())
    }

    fn toggle_mute(&self) -> Result<()> {
        let vol = self.volume()?;
        unsafe {
            let muted = vol.GetMute()?.as_bool();
            vol.SetMute(!muted, std::ptr::null())?;
            println!("{}", if muted { "unmuted" } else { "muted" });
        }
        Ok(())
    }
}

fn send_key(vk: VIRTUAL_KEY) -> Result<()> {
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
    let inputs = [input(KEYBD_EVENT_FLAGS(0)), input(KEYEVENTF_KEYUP)];
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        return Err(windows::core::Error::from_thread());
    }
    Ok(())
}
