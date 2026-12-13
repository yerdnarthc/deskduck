# DeskDuck Headless Monitor CLI Guide

The `monitor` example in `deskduck-audio` is a standalone, headless Windows Core Audio (WASAPI) CLI for running and verifying live automatic ducking before the desktop UI is attached.

## Running the CLI

From the repository root:

```powershell
cargo run -p deskduck-audio --example monitor -- [OPTIONS]
```

> **Note:** The `--` separator tells Cargo that everything after it belongs to the `monitor` CLI rather than Cargo itself.

For faster startup on repeated runs, build once in release mode and run the binary directly:

```powershell
cargo build -p deskduck-audio --example monitor --release
.\target\release\examples\monitor.exe --target Spotify --trigger Brave
```

---

## Configuration Precedence & Safety

1. On startup, the CLI loads your saved `%AppData%\DeskDuck\settings.json` (falling back to `AppSettings::default()` if none exists).
2. Any CLI flags you pass override those loaded values **in memory only** — the CLI **never** overwrites `%AppData%\DeskDuck\settings.json`.
3. Passing one or more `--trigger` flags **replaces** the loaded trigger list for that run.
4. Ducking is always enabled (`enabled = true`) while `monitor` is running.
5. Pressing `Ctrl+C`, `Ctrl+Break`, or closing the console window triggers `RestoreForExit`, restoring the target app's volume before the process exits.

---

## Parameters Reference

| Flag | Value | Default (if no `settings.json`) | Valid Range / Behavior |
| :--- | :--- | :--- | :--- |
| `--target <name>` | Process name | `Spotify` | Case-insensitive; trailing `.exe` is stripped automatically (`Spotify`, `spotify`, and `Spotify.exe` are identical). |
| `--trigger <name>` | Process name | Saved triggers | **Repeatable.** Pass multiple times for multiple triggers (e.g. `--trigger Brave --trigger Discord`). Case-insensitive; `.exe` stripped. |
| `--mode <mode>` | `activity` \| `level` | `activity` | `activity` ducks whenever a trigger session is active (0% idle CPU). `level` polls peak meters at 100 ms and ducks when peak exceeds `--threshold`. |
| `--threshold <dB>` | Float (`f64`) | `-30.0` | Clamped to `-60.0..=0.0` dBFS. Only used in `level` mode. Built-in `3.0 dB` release hysteresis prevents rapid flickering near the threshold. |
| `--duck <factor>` | Float (`f64`) | `0.25` | Clamped to `0.01..=1.00`. Target volume multiplier while ducked (`0.25` = 25% of normal volume, `0.10` = 10%, `1.0` = no reduction). |
| `--attack <ms>` | Integer (`u32`) | `100` | Clamped to `0..=5000` ms. Linear fade-down duration (40 Hz / 25 ms steps). `0` = instant drop. |
| `--hold <ms>` | Integer (`u32`) | `400` | Clamped to `0..=10000` ms. How long to stay ducked after all triggers stop before releasing. |
| `--release <ms>` | Integer (`u32`) | `800` | Clamped to `0..=10000` ms. Linear fade-up duration back to normal volume. `0` = instant restore. |
| `--meters` | *(flag)* | Off | Forces 100 ms peak-meter polling and prints `[meters]` lines for sessions above `-59.5 dB` (even in `activity` mode). |
| `--test-duck` | *(flag)* | Off | Triggers a one-shot Test Duck cycle (`Attack` -> `400 ms Hold` -> `Release`) immediately on startup to verify volume control. |
| `-h`, `--help` | *(flag)* | Off | Prints the usage summary and exits. |

---

## Detection Modes

### `activity` (default)
- Ducks whenever Windows reports any configured trigger session as `Active`.
- Does **not** poll peak meters unless `--meters` is also passed.
- Sleeps purely on WASAPI COM callbacks and ramp timers (**0% idle CPU**).
- Best for apps that cleanly mark their audio session `Inactive` when paused/silent (e.g. browsers, Discord voice, DAWs).

### `level`
- Polls `IAudioMeterInformation::GetPeakValue` every `100 ms` on tracked sessions.
- Latches a trigger when its active peak exceeds `--threshold` (e.g. `-30 dB`) and unlatches once it drops `3.0 dB` below the threshold (`-33 dB` hysteresis).
- Best for apps that keep an audio session `Active` even while outputting silence (e.g. games, DAWs with an open audio engine, virtual mixers).

---

## Practical Recipes

### Duck Spotify when Brave or Discord plays (Activity mode)
```powershell
cargo run -p deskduck-audio --example monitor -- --target Spotify --trigger Brave --trigger Discord
```

### Duck Spotify on loud audio only (Level mode + live meters)
```powershell
cargo run -p deskduck-audio --example monitor -- --target Spotify --trigger FL64 --mode level --threshold -36 --meters
```

### Fast drop, long hold, gentle fade-back
```powershell
cargo run -p deskduck-audio --example monitor -- --target Spotify --trigger Brave --duck 0.15 --attack 50 --hold 1200 --release 1500
```

### Instant snap (no ramps)
```powershell
cargo run -p deskduck-audio --example monitor -- --target Spotify --trigger Brave --attack 0 --hold 200 --release 0
```

### Verify volume control immediately with Test Duck
```powershell
cargo run -p deskduck-audio --example monitor -- --target Spotify --test-duck
```

---

## Reading the Console Output

| Prefix | Meaning |
| :--- | :--- |
| `[sessions]` | Printed on startup, session creation/expiration, and default-device switches. Shows the active render device name and every tracked session's resolved process name, PID, state (`Active`/`Inactive`), and last peak level. |
| `[state]` | Printed whenever `DuckEngine` changes state (`Normal`, `Ducking`, `Ducked`, `Holding`, `Releasing`, `Disabled`), showing the current target volume percentage, active triggers, and reason. |
| `[meters]` | Printed every `100 ms` when `--meters` is enabled, listing sessions currently above `-59.5 dB`. |
| `[log]` | Engine and WASAPI lifecycle events (e.g. default render device switches, endpoint re-initialization, pending-restore recovery). |
