# Windows release verification

Tested on Windows x64 on 2026-12-12 for [issue #15](https://github.com/yerdnarthc/deskduck/issues/15). These results describe one machine. The release profile, audio driver and activity in other apps can affect measurements.

## Packaging and tray idle

Built with `cargo build --release` and launched a copy of `target\release\DeskDuck.exe` from a directory containing only the executable. The local self-contained .NET publish identified itself as `1.0.1-beta+d6f8c25…`, matching the tag.

| Artifact | Bytes |
| --- | ---: |
| v1.0.1-beta, self-contained x64 | 175,166,288 |
| Rust x64, optimized | 4,197,888 |

The Rust executable is 97.6% smaller. The running process read settings from a separate test profile under `%APPDATA%\DeskDuck`.

With **Session activity** selected, no active trigger and the main window closed, Task Manager initially showed 36.1 MB and 0% CPU. After adding a one-time working set trim on window close, the tester observed 3.1 MB in Task Manager. Windows performance counters separately showed 0% CPU and 3,964,928 bytes of private working set. Private committed memory remained around 40 MiB. The trim lets Windows evict resident pages from the whole process. Reopening or handling audio events can bring them back.

To repeat, exit any existing instance, start the release, close the main window and wait for activity to settle. In Task Manager, compare **Memory** and **CPU** for the same process before and after reopening and closing the window. Keep the Sessions tab closed during idle measurements.

## Volume and device checks

Two temporary apps played silent streams on the default output. One reported its own Windows session volume. The other acted as the trigger in Activity mode. The duck factor was 25%. Use disposable sessions when repeating crash tests.

| Action | Observed result |
| --- | --- |
| Start and stop the trigger | 80% → 20% → 80% |
| Kill DeskDuck at 20%, stop the trigger, then relaunch | The saved 80% was restored and the pending record cleared |
| Close the target at 20%, stop the trigger, then reopen the target | The log recorded a return at 20% and restoration to 80% |
| Close the ducked target, stop the trigger and DeskDuck, set the returning target to 45%, then relaunch DeskDuck | The log recorded the manual 45% and left it alone despite a pending 55% |
| Disconnect and reconnect the headset with streams reopening on the default endpoint | Four switches between headset and speakers kept the target at 11.25%. The trigger returned during Hold each time. Stopping it restored 45% |
| Repeat with streams that stay inactive after device loss | DeskDuck released the duck after Hold |
| Send `WM_QUERYENDSESSION` and confirmed `WM_ENDSESSION` to the test process's hidden session listener while ducked | Both tray and visible-window runs restored 11.25% to 45% and cleared the pending record. The tray process was still present at five seconds and later exited after another launch signal. The visible-window run exited within five seconds |
| Sign out of Windows while Spotify is ducked, then sign back in | The tester confirmed that Windows Volume Mixer showed Spotify back at its original 80% |

## Desktop and compatibility

- The title bar and tray menu were dark. Sessions showed executable icons. Across five reopen cycles, the process reached 55 GDI objects with the window open and returned to 48 after closing.
- A second launch reopened the existing instance from the tray and exited successfully. With DeskDuck already open behind another app, the tester confirmed that launching it again brought the existing window to the foreground and gave it keyboard focus. Task Manager showed a single DeskDuck process.
- A 40 px upward drag moved Attack from 100 to 1,100 ms. One wheel step added 10 ms and Page Up added 500 ms. The tester confirmed finer Shift-drag control. Double-click restored 100 ms in the UI and in the saved JSON.
- Alongside the [settings parity tests](../crates/deskduck-core/tests/settings_parity.rs), the standalone release loaded a byte-for-byte copy of the [v1.0.1-beta fixture](../crates/deskduck-core/tests/fixtures/settings_v1_0_1_beta.json) in an isolated profile. Changing Attack from 100 to 110 ms changed only that field. After resetting Attack and restarting, all 11 JSON fields matched the fixture. Controls showed the saved values and Log confirmed the pending 85% Spotify restore. Spotify stayed closed during the test. The original settings file's SHA-256 hash was unchanged.

See the [workspace checks](agents/rust.md#verification-commands), [build instructions](../README.md#build-from-source), and post-redesign optimization measurements in [issue #23](issue-23.md).
