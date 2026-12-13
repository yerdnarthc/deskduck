# DeskDuck performance profiling and optimization for [#23](https://github.com/yerdnarthc/deskduck/issues/23)

## Environment and methodology

Measured on the same Windows x64 machine as [#22](issue-22.md) (Windows build 26200, 18 logical processors, 100% scaling / 96 DPI, 520 × 720 logical client area, `cargo build --release`, isolated `%APPDATA%` profile, Session activity default).

- **A**: Saved #15 release (`08b236f`, before redesign), baseline numbers from [issue-22.md](issue-22.md).
- **B**: Finished #22 redesign (`6f3d673`, merged into `rust-overhaul`), baseline numbers from [issue-22.md](issue-22.md) plus `VirtualQueryEx` / thread-count profiling on this branch before optimization.
- **C**: Optimized build (`feat/issue-23-optimize-performance`).

For each view, the script waited 3 seconds to settle, then took 5 samples 1 second apart from `Win32_PerfRawData_PerfProc_Process` (`WorkingSetPrivate` and `PrivateBytes`, reporting median bytes) and computed CPU% as `delta(TotalProcessorTime) / (elapsed * logical_processors)`. Sessions was also sampled over 15 seconds with 10 Hz metering active. Tray readings were taken after closing the main window from Controls via `WM_CLOSE`. Window visibility for launch and reopen checks was verified via Win32 `EnumWindows` + `IsWindowVisible` for the DeskDuck PID (not `Process.MainWindowHandle`, which can return hidden tray/session-end message windows).

## A / B / C comparison (100% scaling)

| Metric | Goal | A (`08b236f`) | B (`6f3d673`) | C (optimized) | B → C | A → C |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Executable size | ≤ 5 MiB | 4,197,888 B (4.00 MiB) | 4,262,912 B (4.07 MiB) | 4,210,688 B (4.02 MiB) | −52,224 B (−1.23%) | +12,800 B (+0.30%) |
| Controls, private working set | 30–40 MB or lower | 55,095,296 B (52.54 MiB) | 55,083,008 B (52.53 MiB) | 6,721,536 B (6.41 MiB) | −48.36 MB (−87.8%) | −48.37 MB (−87.8%) |
| Controls, private commit | — | 58,220,544 B (55.52 MiB) | 58,191,872 B (55.50 MiB) | 9,277,440 B (8.85 MiB) | −48.91 MB (−84.1%) | −48.94 MB (−84.1%) |
| Controls, CPU | 0% | 0.000% | 0.000% | 0.000% | 0.000 pp | 0.000 pp |
| Sessions, private working set | — | 55,185,408 B (52.63 MiB) | 55,234,560 B (52.68 MiB) | 6,877,184 B (6.56 MiB) | −48.36 MB (−87.5%) | −48.31 MB (−87.5%) |
| Sessions, private commit | — | 58,306,560 B (55.61 MiB) | 58,347,520 B (55.64 MiB) | 9,441,280 B (9.00 MiB) | −48.91 MB (−83.8%) | −48.87 MB (−83.8%) |
| Sessions, CPU (5s / 15s) | — | 0.046% / 0.237% | 0.061% / 0.121% | 0.076% / 0.122% | +0.015 / +0.001 pp | +0.030 / −0.115 pp |
| Tray, private working set | ≤ 5 MB | 1,417,216 B (1.35 MiB) | 1,159,168 B (1.11 MiB) | 1,286,144 B (1.23 MiB) | +127 KB | −131 KB |
| Tray, private commit | ≤ 25 MiB | 41,062,400 B (39.16 MiB) | 40,701,952 B (38.82 MiB) | 7,835,648 B (7.47 MiB) | −32.87 MB (−80.7%) | −33.23 MB (−80.9%) |
| Tray, CPU | 0% | 0.000% | 0.000% | 0.000% | 0.000 pp | 0.000 pp |
| OS threads (Open / Tray) | — | — | 33 / 34 | 17 / 18 | −16 threads | — |

All five proposed targets in [#23](https://github.com/yerdnarthc/deskduck/issues/23) are met with wide margin.

## Launch, reopen latency, and page faults

| Build | Cold launch (ms) | Five reopens (ms) | Median reopen (ms) | Page faults per reopen | GDI open / tray |
| --- | ---: | --- | ---: | --- | ---: |
| A (`08b236f`) | 246 | 121, 112, 111, 115, 108 | 112 | — | 55–56 / 48–49 |
| B (`6f3d673`) | 183 | 121, 108, 113, 139, 109 | 113 | — | 55 / 48 |
| C (optimized) | 298 | 33, 31, 30, 37, 41 | 33 | 2,057–2,405 | 55 / 48 |

Median tray reopen latency dropped from **113 ms to 33 ms** (−70.8%, 3.4× faster) because reopening no longer clones a 16 MB RGBA buffer for `window::icon::from_rgba` or rasterizes and CPU-downscales a 2000 × 2000 `tiny-skia` `Pixmap` on every window open. Reopen page faults (~2,350 soft faults) reflect Windows re-faulting trimmed UI and font pages from the standby list after `K32EmptyWorkingSet`.

## 100 open/close cycles after warm-up

After 5 warm-up cycles, DeskDuck C completed 100 verified close-to-tray and single-instance reopen cycles (median reopen 46 ms, min 30 ms, max 76 ms):

| Cycle | Open WS private | Open private commit | Open GDI / USER | Threads | Tray WS private | Tray private commit | Tray GDI |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 4,530,176 B | 10,223,616 B | 55 / 25 | 18 | 204,800 B | 7,917,568 B | 48 |
| 25 | 4,722,688 B | 10,235,904 B | 55 / 25 | 18 | 204,800 B | 8,183,808 B | 48 |
| 50 | 5,074,944 B | 10,977,280 B | 55 / 25 | 18 | 204,800 B | 9,003,008 B | 48 |
| 75 | 4,775,936 B | 10,608,640 B | 55 / 25 | 18 | 208,896 B | 8,245,248 B | 48 |
| 100 | 5,120,000 B | 10,985,472 B | 55 / 25 | 18 | 204,800 B | 8,028,160 B | 48 |

GDI objects (55 open / 48 tray), USER objects (25), and thread count (18) stayed completely flat across all 100 cycles. Tray private commit fluctuated within normal heap reclamation bounds (7.92–9.00 MB, ending at 8.03 MB, +108 KiB net over 100 cycles) with no sustained leak.

## Root causes and per-change attribution

1. **Embedded `icon.png` downscaled from 2000 × 2000 to 128 × 128 (`crates/deskduck-app/assets/icon.png`, `crates/deskduck-app/src/tray.rs`)**:
   - `VirtualQueryEx` on B showed three `16,003,072`-byte (15.26 MiB) private committed regions (45.78 MiB total, 82.6% of private commit): `DeskDuckApp.icon_rgba`, `DeskDuckApp.logo_handle`, and `iced_tiny_skia`'s decoded `Pixmap` while the window was open. Two of those (30.52 MiB) stayed committed in the tray forever.
   - Resizing `assets/icon.png` to 128 × 128 (4,455 bytes PNG; 64 KiB RGBA) and reusing the decode buffer in `decode_png_rgba` eliminated ~45.6 MiB of open commit, ~30.4 MiB of tray commit, ~52 KB of executable size, and ~80 ms of reopen latency. A unit test guards against re-introducing oversized (>256 × 256) embedded icons.
2. **Bounded 2-thread `iced::Executor` (`crates/deskduck-app/src/main.rs`)**:
   - `iced`'s default `thread-pool` executor spawned one worker thread per logical CPU (18 idle threads on this 18-thread host, 33–34 total threads).
   - Replacing it with `TrayExecutor` (`futures_executor::ThreadPool::builder().pool_size(2)`) reduced process thread count from 33/34 to 17/18 (eliminating 16 idle OS threads and their stacks/TLS) with zero new crates added to `Cargo.lock`.
3. **Meter polling and Sessions update deduplication (`crates/deskduck-audio/src/worker.rs`, `crates/deskduck-app/src/sessions.rs`)**:
   - `poll_meters` previously allocated a `Vec` and cloned every `session_id` every 100 ms even when `meter_demand == MeterDemand::Idle`, and emitted `MetersUpdated` at 10 Hz even when no displayed rounded dB changed.
   - `poll_meters` now skips all UI allocations when idle and suppresses `MetersUpdated` when quantized display dB values are unchanged (resetting on demand activation and session changes, while leaving `DuckEngine` precision untouched). `apply_meter_updates_by` uses a zero-allocation linear scan for ≤ 32 sessions instead of allocating a `HashMap` per tick.
4. **Icon cache pruning and cached `Theme` (`crates/deskduck-app/src/app_icons.rs`, `crates/deskduck-app/src/app.rs`)**:
   - `AppIconCache::retain_paths` evicts departed executable paths on `SessionsChanged`, and icon extraction via `SHGetFileInfoW` is deferred while the window is closed to tray.
   - `DeskDuckApp` caches `theme::gruvbox_theme()` once at boot instead of allocating a new `Theme` on every event/frame.

## Remaining limitations and notes

- Remaining open private commit (~8.85 MiB) is dominated by the `softbuffer` / `tiny-skia` framebuffer (~1.43 MiB at 520 × 720 × 4) and `cosmic-text` / Win32 process heaps (~1 MiB blocks). Remaining tray private commit (~7.47 MiB) is well below the 25 MiB target.
- Automated measurements ran at 100% display scaling to avoid mutating the user's Windows DPI settings; 125%/150% visual checks and live audio ducking during UI activity remain manual Windows release checks.
