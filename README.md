<h1 align="center">
  <img src="crates/deskduck-app/assets/icon.png" alt="DeskDuck" width="128" />
  <br />
  DeskDuck
</h1>

<p align="center">
  Automatic Windows audio ducking for your music app.
</p>

<p align="center">
  <a href="https://github.com/yerdnarthc/deskduck/releases"><img src="https://img.shields.io/github/v/release/yerdnarthc/deskduck?include_prereleases&label=release" alt="Latest Release" /></a>
  <a href="https://github.com/yerdnarthc/deskduck/actions/workflows/rust.yml"><img src="https://github.com/yerdnarthc/deskduck/actions/workflows/rust.yml/badge.svg" alt="CI Build Status" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-0078D4" alt="Platform: Windows x64" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-yellow.svg" alt="License: MIT" /></a>
  <a href="https://github.com/yerdnarthc/deskduck/releases"><img src="https://img.shields.io/github/downloads/yerdnarthc/deskduck/total" alt="Downloads" /></a>
</p>

Keep Spotify (or any music app) playing while you preview a mix in FL Studio, test audio in Godot, or join a Discord call. DeskDuck automatically lowers only your music app's Windows audio session when a trigger app plays sound, then smoothly restores it when the trigger goes quiet.

---

## Demo

<!-- TODO: Replace this placeholder with your recorded Demo GIF (e.g. docs/demo/deskduck_demo.gif) -->
<p align="center">
  <em>Demo GIF coming soon — shows automatic music ducking, live session meters, and tray recovery in action.</em>
</p>

---

## Features

- **Targeted per-app ducking** — adjusts only your chosen music app's Windows audio session, leaving system volume and every other app untouched.
- **Two detection modes** — react to Windows **Session activity** or dial in a dBFS loudness cutoff in **Audio level** mode with live peak meters.
- **Smooth, tunable fades** — live rotary knobs for **Attack**, **Hold**, and **Release**, plus a **Test Duck** button to preview your curve instantly.
- **Dependable volume recovery** — records your original volume before ducking and restores it across crashes, app restarts, and Windows sign-outs without overwriting manual adjustments.
- **Featherweight Rust tray daemon** — ~4 MiB standalone executable, ~1.2 MiB private working set and 0% CPU in the system tray, and ~33 ms window reopen.
- **Keyboard-first Gruvbox Dark UI** — full keyboard navigation, visible focus rings, and zero-install portability with embedded fonts and icons.

---

## Screenshots

<table>
  <tr>
    <td align="center">
      <img src="docs/screenshots/controls.png" alt="DeskDuck Controls tab" width="100%" />
      <br />
      <strong>Controls</strong> — music target, trigger apps, detection mode, and timing knobs
    </td>
    <td align="center">
      <img src="docs/screenshots/sessions.png" alt="DeskDuck Sessions tab" width="100%" />
      <br />
      <strong>Sessions</strong> — live audio sessions, target state, and peak meters
    </td>
  </tr>
  <tr>
    <td align="center">
      <img src="docs/screenshots/log.png" alt="DeskDuck Log tab" width="100%" />
      <br />
      <strong>Log</strong> — last 300 ducking events and volume recovery decisions
    </td>
    <td align="center">
      <img src="docs/screenshots/help.png" alt="DeskDuck Help tab" width="100%" />
      <br />
      <strong>Help</strong> — built-in guide for setup, detection modes, and recovery
    </td>
  </tr>
</table>

---

## Quick Start

### Download

Download the standalone `DeskDuck.exe` from the [latest release](https://github.com/yerdnarthc/deskduck/releases) (Windows x64 — no installer or `.NET` runtime required).

### Setup

1. Run `DeskDuck.exe`, choose your **Music app** (e.g. `Spotify`) on **Controls**, and click **Apply**.
2. Play sound in the apps that should interrupt your music and check them under **Trigger apps**.
3. Turn **Auto ducking** on at the top of the window and click **Test Duck** to preview the fade (e.g. at **Duck to** 25%, a music session at 80% drops to 20% and returns to 80%).
4. Close the window to keep monitoring silently in the system tray. Double-click the tray icon or run `DeskDuck.exe` again to reopen the same instance.

> **Upgrading from v1.0.1-beta (C# / .NET 10)?**
> Exit the v1 app before starting v2. DeskDuck v2 reads your existing `%APPDATA%\DeskDuck\settings.json` automatically. If you want the original C# / `.NET 10` WPF version, see the [v1.0.1-beta release](https://github.com/yerdnarthc/deskduck/releases/tag/v1.0.1-beta) and the [`legacy/csharp-v1`](https://github.com/yerdnarthc/deskduck/tree/legacy/csharp-v1) branch.

---

## Controls, Modes & Shortcuts

### Detection Modes

- **Session activity** — ducks whenever Windows marks a trigger session active, even if the stream is silent. In this mode, closing **Sessions** stops the 100 ms peak-meter poll to keep background work idle.
- **Audio level** — ducks when a trigger reaches your dBFS threshold and releases with 3 dB hysteresis (for example, triggering at −27 dBFS and releasing below −30 dBFS). Watch the live meters in **Sessions** to pick a cutoff.

### Timing Knobs

| Knob | Default | What it changes |
| --- | ---: | --- |
| **Attack** | 100 ms | Time to lower the music |
| **Hold** | 400 ms | Pause after the last trigger goes quiet |
| **Release** | 800 ms | Time to return to the previous volume |

Drag vertically, hold **Shift** for fine adjustments, or scroll the mouse wheel. With a knob focused, use **Arrow keys** for small steps, **Page Up / Page Down** for 10% jumps, **Home / End** for limits, and **double-click** to reset.

### Tabs, Keyboard Navigation & Volume Recovery

- **Ctrl+Tab** / **Ctrl+Shift+Tab** switches between **Controls**, **Sessions**, **Log**, and **Help**.
- **Tab** / **Shift+Tab** focuses **Auto ducking** on any tab (**Space** toggles it).
- **Sessions** orders music sessions first, followed by triggers and other apps (**Ctrl+I** reveals full process names and PIDs).
- **Volume recovery**: DeskDuck saves your pre-duck volume before lowering it. If the music app closes or DeskDuck exits unexpectedly, it restores the session when the app returns — unless you manually raised the volume yourself.

---

## Performance (`v2.0.0-beta`)

Measured on Windows x64 (100% scaling, `cargo build --release`):

| Metric | Result |
| --- | ---: |
| Standalone executable size | 4.02 MiB |
| Controls open (private working set) | 6.41 MiB |
| System tray idle (private working set) | 1.23 MiB |
| System tray idle CPU | 0.000% |
| Median tray reopen latency | 33 ms |

Full methodology, 100-cycle soak tests, and comparisons are documented in [docs/issue-23.md](docs/issue-23.md), [docs/issue-22.md](docs/issue-22.md), and [docs/release-verification.md](docs/release-verification.md).

---

## Build from Source

Requires the **x64 MSVC Rust toolchain** (Rust 1.92+), **Visual Studio C++ Build Tools**, and a **Windows SDK**.

```powershell
cargo build --release
.\target\release\DeskDuck.exe
```

Run workspace checks:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### Workspace

| Crate | Responsibility |
| --- | --- |
| [deskduck-core](crates/deskduck-core) | Pure safe Rust ducking engine, process matching, recovery logic, and JSON settings |
| [deskduck-audio](crates/deskduck-audio) | Windows Core Audio (WASAPI) on a dedicated COM thread, session callbacks, and meters |
| [deskduck-app](crates/deskduck-app) | `iced` daemon, `tiny-skia` UI, system tray, single-instance handoff, and shutdown handling |

See [docs/monitor-cli.md](docs/monitor-cli.md) for testing WASAPI session monitoring without the UI.

---

## Contributing

Contributions are welcome!

1. Fork the repository
2. Create a feature branch (`git checkout -b feat/your-feature`)
3. Make your changes and run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`
4. Commit your changes using Conventional Commits
5. Open a Pull Request

---

## License

MIT License — see [LICENSE](LICENSE) for details.
