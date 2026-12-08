# EasyAudio

Controls your music and volume on Windows with taps and holds on one key (Pause by default).

| Gesture        | Does          |
|----------------|---------------|
| Tap            | Play / pause  |
| Double tap     | Next track    |
| Triple tap     | Mute / unmute |
| Hold           | Volume up     |
| Tap, then hold | Volume down   |

## Running it

Grab `easyaudio.exe` from [Releases](https://github.com/midROFL/EasyAudio/releases) and run `easyaudio.exe --install` (see below), or build it yourself:

```powershell
cargo build --release
.\target\release\easyaudio.exe
```

It runs in the background with no window. Errors (like a typo in the config) show up as a popup.

The first run creates `config.toml` next to the exe. You can change the key, the timings and what each gesture does there. Restart after editing.

If you're not sure what a key sends, run `easyaudio.exe --detect` and press it.

## Installing

```powershell
.\target\release\easyaudio.exe --install
```

This copies it to `%LOCALAPPDATA%\EasyAudio`, sets it to start at login and starts it. Your `config.toml` comes along unless there's already one installed. After that, edit the config in `%LOCALAPPDATA%\EasyAudio`.

To stop it (you'll need to before reinstalling):

```powershell
taskkill /im easyaudio.exe
```

`--uninstall` stops it starting at login. It leaves the files in `%LOCALAPPDATA%\EasyAudio`, so delete that folder too if you want it gone.

## Releasing

Bump `version` in `Cargo.toml`, commit, then push a matching tag:

```powershell
git tag v0.2.0
git push origin v0.2.0
```

GitHub Actions runs the tests, builds the exe and publishes it as a release.

## Good to know

- A single tap waits `tap_gap_ms` before it fires, since it has to rule out a double tap. Triple taps fire right away.
- Volume and mute use the Windows volume keys, so the normal volume pop-up shows. They move in 2% steps, so `volume_step` gets rounded to an even number.
- With `suppress_key = true` other apps won't see the key.
