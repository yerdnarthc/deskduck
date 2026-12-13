# DeskDuck

<img src="crates/deskduck-app/assets/icon.png" width="88" align="right" alt="DeskDuck">

DeskDuck lowers your music while another Windows app plays audio, then brings it back to its previous volume. Keep Spotify playing while you preview a mix in FL Studio, test a game in Godot, or join a call. Only the selected music app's Windows audio session changes.

This branch contains the **Rust 2.0.0-alpha.1** build for Windows x64. For the earlier C# version, see the [v1.0.1-beta release](https://github.com/yerdnarthc/deskduck/releases/tag/v1.0.1-beta).

## Try it

1. Run `DeskDuck.exe`. On **Controls**, pick your music app under **Music app**, or type its process name with or without `.exe` and click **Apply**.
2. Play sound in the apps that should interrupt your music. Check them under **Trigger apps**. Checked apps appear first. **No session** means the app is still selected but has no audio session on this output. Hover over a trigger to see its process name. A browser trigger covers the whole process, including other tabs.
3. Use the **Auto ducking** switch at the top of any tab to turn ducking on. Click **Test Duck** on Controls. With **Duck to** at 25%, a music session at 80% drops to 20% and returns to 80%.
4. Close the window to keep monitoring in the tray. Double-click the icon or run the executable again to reopen the same instance. Right-click for shortcuts or **Exit DeskDuck**.

## Controls

**Controls** shows the current state, music volume, trigger apps and timing together. Use **Ctrl+Tab** or **Ctrl+Shift+Tab** to switch tabs. Use **Tab** or **Shift+Tab** to focus **Auto ducking** on any tab and **Space** to switch it on or off. On Controls, Tab also reaches the music app field and the timing knobs. **READY** means the music is at normal volume.

<p>
  <img src="docs/screenshots/controls.png" width="46%" alt="Controls with ducking on, Audio level selected and all three timing knobs visible">
  <img src="docs/screenshots/sessions.png" width="46%" alt="Live sessions with Spotify marked as the target">
</p>

**Session activity** responds whenever Windows marks a trigger session active, even if it is silent. If the music stays quiet, check **Sessions** for an app that keeps its stream open. Switch to **Audio level** to duck when a trigger reaches the threshold. For example, at −27 dBFS the trigger releases below −30 dBFS. Watch the live meters to choose a cutoff.

| Knob | Default | What it changes |
| --- | ---: | --- |
| Attack | 100 ms | Time to lower the music |
| Hold | 400 ms | Pause after the last trigger goes quiet |
| Release | 800 ms | Time to return to the previous volume |

Drag vertically, hold Shift for finer adjustments, or use the wheel. With a knob focused, use the arrow keys for small steps, Page Up or Page Down for 10% jumps, and Home or End for the limits. Double-click to reset.

**Sessions** shows the music app’s measured volume and the detection rule above the live list. Music sessions come first, followed by triggers and other apps. Hover over an app name or press **Ctrl+I** to see full names and process IDs. Use **Page Up** and **Page Down** to scroll through sessions, or **Home** and **End** to jump to either end. **N/A** means the meter is unavailable. Measured silence reads **−60 dB**.

When the measured volume drops, amber highlights each triggering app’s loudest active session in Audio level mode. Exact ties share the highlight. In Session activity mode, every active session of that trigger counts. Each music session changes from **TARGET** to **DUCKED** in green when its measured volume falls below its own starting level. When music sessions have different volumes, the summary shows **Mixed**. Hover over a music session or expand details to see its volume. If the music app has no session, start playback on the selected output. **No trigger session** lists configured apps missing from that output. **Edit triggers** opens Controls. **Log** keeps the last 300 events, including volume recovery decisions. **Help** covers setup, detection modes and volume recovery. See the [redesign measurements](docs/issue-22.md) for the before and after comparison.

## Settings and volume recovery

Exit the old version before starting the Rust build. DeskDuck reads the existing `%APPDATA%\DeskDuck\settings.json` automatically. Changes save as you make them.

DeskDuck records the original volume before ducking. If the target closes or DeskDuck stops unexpectedly, it checks the volume when the target returns. It restores a session still near the ducked level and leaves a clear manual increase alone. Check **Log** if the result differs from what you expected.

## Build from source

Use the x64 MSVC Rust toolchain (Rust 1.92 or newer), Visual Studio C++ Build Tools and a Windows SDK. From the workspace root in PowerShell, exit any running copy built in this folder, then run

```powershell
cargo build --release
.\target\release\DeskDuck.exe
```

Only `DeskDuck.exe` needs to be copied. Fonts and the tray image are embedded. The release profile enables LTO, uses one code generation unit, strips symbols and aborts on panic. See the [Windows verification notes](docs/release-verification.md) for measurements and test results.

## Workspace

| Crate | Responsibility |
| --- | --- |
| [deskduck-core](crates/deskduck-core) | Safe Rust ducking engine, process matching, recovery decisions and JSON settings |
| [deskduck-audio](crates/deskduck-audio) | Windows Core Audio (WASAPI) on a dedicated COM thread, session callbacks, cached volume controls and meters |
| [deskduck-app](crates/deskduck-app) | iced daemon, tiny-skia rendering, system tray, single-instance handoff and Windows shutdown handling |

In Activity mode, closing **Sessions** stops the 100 ms peak-meter poll. Closing the main window drops its rendering surface. The audio service continues to respond to session events and fade timers.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The [headless monitor guide](docs/monitor-cli.md) covers testing WASAPI without the UI.

## License

[MIT](LICENSE)
