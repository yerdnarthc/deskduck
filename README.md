<a id="readme-top"></a>

<div align="center">
  <a href="https://github.com/yerdnarthc/muscduck">
    <img src="crates/muscduck-app/assets/icon.png" alt="MuscDuck" width="128" />
  </a>

  <h1 align="center">MuscDuck</h1>

  <p align="center">
    Automatic Windows audio ducking for your music app.
    <br />
    <br />
    <a href="https://github.com/yerdnarthc/muscduck/releases">Download</a>
    &middot;
    <a href="#demo">View Demo</a>
    &middot;
    <a href="https://github.com/yerdnarthc/muscduck/issues/new?labels=bug">Report Bug</a>
    &middot;
    <a href="https://github.com/yerdnarthc/muscduck/issues/new?labels=enhancement">Request Feature</a>
  </p>
</div>

<p align="center">
  <a href="https://github.com/yerdnarthc/muscduck/releases"><img src="https://img.shields.io/github/v/release/yerdnarthc/muscduck?include_prereleases&label=release" alt="Latest Release" /></a>
  <a href="https://github.com/yerdnarthc/muscduck/actions/workflows/rust.yml"><img src="https://github.com/yerdnarthc/muscduck/actions/workflows/rust.yml/badge.svg" alt="CI Build Status" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-0078D4" alt="Platform: Windows x64" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-yellow.svg" alt="License: MIT" /></a>
  <a href="https://github.com/yerdnarthc/muscduck/releases"><img src="https://img.shields.io/github/downloads/yerdnarthc/muscduck/total" alt="Downloads" /></a>
</p>

Stop pausing Spotify or digging into the Windows Volume Mixer every time you preview a mix in FL Studio, test sound in Godot, or hop on a Discord call. MuscDuck watches the apps you pick, lowers only your music app's Windows audio session while they play, and brings your music right back when they go quiet.

<details>
  <summary>Table of Contents</summary>
  <ol>
    <li><a href="#demo">Demo</a></li>
    <li><a href="#features">Features</a></li>
    <li><a href="#screenshots">Screenshots</a></li>
    <li>
      <a href="#quick-start">Quick Start</a>
      <ul>
        <li><a href="#download">Download</a></li>
        <li><a href="#setup">Setup</a></li>
      </ul>
    </li>
    <li><a href="#controls-modes-and-shortcuts">Controls, Modes, and Shortcuts</a></li>
    <li><a href="#performance">Performance</a></li>
    <li>
      <a href="#build-from-source">Build from Source</a>
      <ul>
        <li><a href="#workspace">Workspace</a></li>
        <li><a href="#built-with">Built With</a></li>
      </ul>
    </li>
    <li><a href="#contributing">Contributing</a></li>
    <li><a href="#code-signing--privacy">Code Signing &amp; Privacy</a></li>
    <li><a href="#license">License</a></li>
    <li><a href="#acknowledgments">Acknowledgments</a></li>
  </ol>
</details>

## Demo

https://github.com/user-attachments/assets/e6af1685-6954-495e-93ca-0be0da867962

## Features

- 🎵 **Only your music gets quiet.**<br />
  MuscDuck touches your music app's Windows audio session and nothing else. Your DAW, game engine, call audio, and master volume stay right where you left them.

- 🦀 **Written in Rust, built to live in your tray.**<br />
  Install with the Windows Setup Wizard or run the standalone ~4 MiB portable `.exe` with no `.NET` runtime required. Close it to the tray and it sits at ~1.2 MiB of RAM and 0% CPU, then pops back open in ~33 ms. You can leave it running all day and forget it is there.

- 🎚️ **Trigger on activity or actual loudness.**<br />
  Use Session activity to duck the moment a trigger app opens an audio stream, or switch to Audio level with a dBFS threshold so silent background streams never hold your music down.

- 🎛️ **Shape the fade to fit your workflow.**<br />
  Dial in Attack, Hold, and Release with live rotary knobs, then click Test Duck to hear the exact drop and return before you get back to work.

- 🛡️ **Your volume always comes back.**<br />
  MuscDuck records your starting level before every duck. If Spotify crashes, you sign out of Windows, or MuscDuck restarts, it restores your music volume when the app returns, while respecting any manual volume increase you made.

- ⌨️ **Fast Gruvbox Dark UI with full keyboard control.**<br />
  Embedded fonts, crisp keyboard focus rings, and shortcuts to switch tabs or toggle ducking without taking your hands off the keyboard.

- 🔄 **Lightweight in-app updates, with full opt-out.**<br />
  Checks GitHub Releases in the background or on demand in Help, verifies downloads with SHA-256 and Authenticode, restores your music volume first, and upgrades silently (or self-replaces the portable `.exe`). Turn off **Check for updates** in Help for 100% offline use.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Screenshots

<table>
  <tr>
    <td align="center">
      <img src="docs/screenshots/controls.png" alt="MuscDuck Controls tab" width="100%" />
      <br />
      <strong>Controls:</strong> music target, trigger apps, detection mode, and timing knobs.
    </td>
    <td align="center">
      <img src="docs/screenshots/sessions.png" alt="MuscDuck Sessions tab" width="100%" />
      <br />
      <strong>Sessions:</strong> live audio sessions, target state, and peak meters.
    </td>
  </tr>
  <tr>
    <td align="center">
      <img src="docs/screenshots/log.png" alt="MuscDuck Log tab" width="100%" />
      <br />
      <strong>Log:</strong> last 300 ducking events and volume recovery decisions.
    </td>
    <td align="center">
      <img src="docs/screenshots/help.png" alt="MuscDuck Help tab" width="100%" />
      <br />
      <strong>Help:</strong> built-in guide for setup, detection modes, recovery, and update controls.
    </td>
  </tr>
</table>

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Quick Start

### Download

Download MuscDuck for Windows x64 from the [latest release](https://github.com/yerdnarthc/muscduck/releases) (see [Code Signing Policy](docs/CODE_SIGNING.md) for signing, checksums, and privacy details):

- **Windows Setup Wizard (Recommended):** `MuscDuck-<version>-Setup.exe` installs per-user by default under `%LocalAppData%\Programs\MuscDuck\` without UAC (optional All Users mode), adds a Start Menu shortcut, and offers optional Desktop shortcut, Start with Windows, and Launch on finish. Upgrades close a running tray instance cleanly and preserve `%APPDATA%\MuscDuck\settings.json`. Uninstall cleanly via Windows Add/Remove Programs (settings are kept unless you opt in to delete them).
- **Standalone Portable Binary:** `MuscDuck-<version>-portable.exe`, a single `.exe` with no installer or `.NET` runtime required.

### Setup

1. Install with `MuscDuck-<version>-Setup.exe` (or run `MuscDuck-<version>-portable.exe`), choose your Music app (for example, `Spotify`) on Controls, and click Apply.
2. Play sound in the apps that should interrupt your music and check them under Trigger apps.
3. Turn Auto ducking on at the top of the window and click Test Duck to preview the fade. At 25%, a music session at 80% drops to 20% and returns to 80%.
4. Close the window to keep monitoring in the system tray. Double-click the tray icon or launch MuscDuck again to reopen the same instance.

> **Upgrading from v1.0.1-beta (C# / .NET 10)?**
> Exit v1 before starting v2. MuscDuck v2 uses the same JSON format under `%APPDATA%\MuscDuck\settings.json`. Copy your existing `%APPDATA%\DeskDuck\settings.json` there to carry over v1 settings. If you want the original C# / `.NET 10` WPF build, see the [v1.0.1-beta release](https://github.com/yerdnarthc/muscduck/releases/tag/v1.0.1-beta) and the [`legacy/csharp-v1`](https://github.com/yerdnarthc/muscduck/tree/legacy/csharp-v1) branch.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Controls, Modes, and Shortcuts

### Detection Modes

- **Session activity:** ducks whenever Windows marks a trigger session active, even if the stream is silent. In this mode, closing Sessions stops the 100 ms peak-meter poll so background work stays idle.
- **Audio level:** ducks when a trigger reaches your dBFS threshold and releases with 3 dB hysteresis (for example, triggering at -27 dBFS and releasing below -30 dBFS). Watch the live meters in Sessions to pick a cutoff.

### Timing Knobs

| Knob | Default | What it changes |
| --- | ---: | --- |
| Attack | 100 ms | Time to lower the music |
| Hold | 400 ms | Pause after the last trigger goes quiet |
| Release | 800 ms | Time to return to the previous volume |

Drag vertically, hold Shift for fine adjustments, or scroll the mouse wheel. With a knob focused, use the arrow keys for small steps, Page Up or Page Down for 10% jumps, Home or End for limits, and double-click to reset.

### Tabs, Shortcuts, and Volume Recovery

Press Ctrl+Tab or Ctrl+Shift+Tab to switch between Controls, Sessions, Log, and Help. Press Tab or Shift+Tab to focus Auto ducking on any tab, then press Space to toggle it. Sessions orders music sessions first, followed by triggers and other apps, and Ctrl+I reveals full process names and PIDs.

Before every duck, MuscDuck saves your pre-duck volume. If the music app closes or MuscDuck exits unexpectedly, it restores the session when the app returns, unless you manually raised the volume yourself.

When an update is available, an inline banner and tray menu entry let you install it directly; you can also check manually or disable automatic checks from **Help**.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Performance

Measured on Windows x64 (`v2.0.0-beta`, 100% scaling, `cargo build --release`):

| Metric | Result |
| --- | ---: |
| Standalone executable size | 4.02 MiB |
| Controls open (private working set) | 6.41 MiB |
| System tray idle (private working set) | 1.23 MiB |
| System tray idle CPU | 0.000% |
| Median tray reopen latency | 33 ms |

Full methodology, 100-cycle soak tests, and comparisons are documented in [docs/issue-23.md](docs/issue-23.md), [docs/issue-22.md](docs/issue-22.md), and [docs/release-verification.md](docs/release-verification.md).

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Build from Source

Requires the x64 MSVC Rust toolchain (Rust 1.92+), Visual Studio C++ Build Tools, and a Windows SDK.

```powershell
cargo build --release
.\target\release\MuscDuck.exe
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
| [muscduck-core](crates/muscduck-core) | Pure safe Rust ducking engine, process matching, recovery logic, JSON settings, and update verification |
| [muscduck-audio](crates/muscduck-audio) | Windows Core Audio (WASAPI) on a dedicated COM thread, session callbacks, and meters |
| [muscduck-app](crates/muscduck-app) | `iced` daemon, `tiny-skia` UI, system tray, single-instance handoff, WinHTTP auto-updater, and shutdown handling |

See [docs/monitor-cli.md](docs/monitor-cli.md) for testing WASAPI session monitoring without the UI.

### Built With

<p>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white" alt="Rust" /></a>
  <a href="https://iced.rs/"><img src="https://img.shields.io/badge/iced-0.14-3584E4?style=for-the-badge" alt="iced 0.14" /></a>
  <a href="https://learn.microsoft.com/en-us/windows/win32/coreaudio/wasapi"><img src="https://img.shields.io/badge/Windows-WASAPI-0078D4?style=for-the-badge" alt="Windows WASAPI" /></a>
</p>

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Contributing

Contributions are welcome. Check the [open issues](https://github.com/yerdnarthc/muscduck/issues) to report a bug, suggest a feature, or pick up an open task.

1. Fork the repository
2. Create a feature branch (`git checkout -b feat/your-feature`)
3. Make your changes and run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`
4. Commit your changes using Conventional Commits
5. Open a Pull Request

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## Code Signing & Privacy

Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

MuscDuck collects zero telemetry, analytics, or crash reports. When **Check for updates** is enabled (default), it only contacts `github.com` / `api.github.com` over HTTPS to check GitHub Releases (verifying downloads with SHA-256 and Windows Authenticode when signed). Turn off **Check for updates** in the **Help** tab or set `"CheckForUpdates": false` in `%APPDATA%\MuscDuck\settings.json` for 100% offline use with zero network requests. See [docs/CODE_SIGNING.md](docs/CODE_SIGNING.md) for the full code signing policy, build integrity details, team roles, and privacy policy.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

## License

MIT License. See [LICENSE](LICENSE) for details.

## Acknowledgments

- [iced](https://iced.rs/) (GUI framework and `tiny-skia` software renderer)
- [windows-rs](https://github.com/microsoft/windows-rs) (Windows Core Audio / WASAPI bindings)
- [tray-icon](https://github.com/tauri-apps/tray-icon) (Windows system tray integration)
- [Gruvbox](https://github.com/morhetz/gruvbox) (color palette)
- [Jost](https://indestructibletype.com/Jost.html) and [Iosevka](https://typeof.net/Iosevka/) (embedded fonts)

<p align="right">(<a href="#readme-top">back to top</a>)</p>
