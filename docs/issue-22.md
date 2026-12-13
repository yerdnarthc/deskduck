# DeskDuck interface verification for [#22](https://github.com/yerdnarthc/deskduck/issues/22)

## Final release verification after Help, 13 December 2026

This run compares the saved #15 release A (`08b236f`, 4,197,888 bytes) with release B (`6f3d673`, 4,262,912 bytes), which includes Help navigation, keyboard scrolling and the focus-ring repaint fix. B is 65,024 bytes (1.55%) larger than A. Both ran on Windows build 26200 with 18 logical processors, isolated profiles, Spotify as the music app and Session activity. Each pair showed the same three live sessions (Spotify, Brave and System). The pre-Help run follows below.

### Measurements

A ran before B at each scale. Windows reported 96, 120 and 144 DPI. The 520 × 720 logical client area measured 520 × 720, 650 × 900 and 780 × 1080 physical pixels. For each measured view, the script waited three seconds, then took five memory samples one second apart from `Win32_PerfRawData_PerfProc_Process`. The table gives median bytes and CPU time divided by elapsed wall time and logical processor count. Sessions was open with 10 Hz metering. Tray readings were taken after closing the window from Controls.

| Scale | View | A private working set | B private working set | A private commit | B private commit | A CPU | B CPU |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 100% | Controls | 55,095,296 | 55,083,008 | 58,220,544 | 58,191,872 | 0.000% | 0.000% |
| 100% | Sessions | 55,185,408 | 55,234,560 | 58,306,560 | 58,347,520 | 0.046% | 0.061% |
| 100% | Tray | 1,417,216 | 1,159,168 | 41,062,400 | 40,701,952 | 0.000% | 0.000% |
| 125% | Controls | 55,980,032 | 55,988,224 | 59,195,392 | 59,191,296 | 0.000% | 0.000% |
| 125% | Sessions | 56,115,200 | 56,131,584 | 59,330,560 | 59,338,752 | 0.031% | 0.199% |
| 125% | Tray | 1,482,752 | 1,376,256 | 41,271,296 | 40,550,400 | 0.000% | 0.000% |
| 150% | Controls | 57,249,792 | 57,421,824 | 60,706,816 | 60,702,720 | 0.000% | 0.000% |
| 150% | Sessions | 57,389,056 | 57,430,016 | 60,710,912 | 60,710,912 | 0.000% | 0.093% |
| 150% | Tray | 1,552,384 | 1,654,784 | 40,583,168 | 40,341,504 | 0.000% | 0.000% |

The largest working-set increase was 168 KiB in Controls at 150%. The largest private commit increase was 40 KiB in Sessions at 100%. Tray private commit was lower on B at every scale. Resident tray memory varied with the trim on close. Controls and tray CPU rounded to zero throughout. The widest short Sessions gap was 0.168 percentage points at 125%. A separate 15-second sample at 100% measured 0.237% for A and 0.121% for B, so the shorter samples do not establish a consistent CPU difference.

### Launch and single-instance handoff

First launch measures process start to the first main window handle with file caches intact. Reopen measures the time from launching a second process to the original process owning a visible DeskDuck window. Each cycle verified that the window was hidden before relaunch, that the new process exited and that the window could return to the tray again. GDI columns show observed counts across five cycles.

| Scale | Build | First launch (ms) | Five reopens (ms) | Median reopen (ms) | GDI open / tray |
| --- | --- | ---: | --- | ---: | ---: |
| 100% | A | 246 | 121, 112, 111, 115, 108 | 112 | 55–56 / 48–49 |
| 100% | B | 183 | 121, 108, 113, 139, 109 | 113 | 55 / 48 |
| 125% | A | 214 | 120, 124, 139, 109, 123 | 123 | 55 / 48 |
| 125% | B | 184 | 119, 123, 122, 109, 125 | 122 | 55 / 48 |
| 150% | A | 213 | 129, 124, 139, 132, 124 | 129 | 55 / 48 |
| 150% | B | 212 | 116, 200, 127, 122, 130 | 127 | 55 / 48 |

All 30 reopens returned to the original PID. B maintained 55 open and 48 tray GDI objects across every cycle. One B reopen at 150% took 200 ms. The other four at that scale took 116–130 ms.

### Native Windows checks for B

- Inspected Controls, Sessions, Log and Help at 100%, 125% and 150%. All three timing controls were visible at the default size.
- At 380 × 560 logical pixels, keyboard focus brought Attack into view, Arrow Up changed it from 100 to 105 ms, and Shift+Tab returned to the Music app field. Ctrl+Tab and Ctrl+Shift+Tab switched tabs.
- A 40 logical pixel upward Attack drag added 1,000 ms, the same Shift-drag added 250 ms, the wheel added 10 ms and double-click restored 100 ms. Verified the saved value after each gesture at all three scales.
- When the music app also appeared as the only trigger under different capitalization, Controls showed **Select a trigger app**, Sessions showed **Choose trigger apps**, and **Edit triggers** returned to Controls.
- At the minimum size, Help topic buttons wrapped and stayed visible. Tab and Shift+Tab moved focus across rows, Enter and Space opened topics, and Ctrl+2 opened Detection & timing. Page Up and Page Down scrolled, Home and End reached the edges, and Ctrl+Tab and Ctrl+Shift+Tab switched out of and back to Help.
- At each scale, compared the Help header and topic navigation before and after 60 Tab presses that returned focus to its starting control. No pixels changed in that area at any of the three scales.
- Restored Windows to 100% scaling and restarted DeskDuck with the regular profile.

The release build, formatting, Clippy with warnings denied and all 93 workspace tests passed.

## Pre-Help release verification, 13 December 2026

The final comparison uses the saved #15 release A (`08b236f`, 4,197,888 bytes) and release B (`1f77992`, 4,249,600 bytes). B grew by 51,712 bytes (1.23%). Both ran on Windows build 26200 with 18 logical processors. Each build used isolated default settings, Spotify as the music app, Session activity and three live sessions (Spotify, Brave and System). The earlier five-session runs below document intermediate layouts. Compare A with B within each new scale pair.

Windows reported 96, 120 and 144 DPI for the 520 × 720 logical client area. Physical dimensions were 520 × 720, 650 × 900 and 780 × 1080. At each scale A ran first, then B. For each view, allow three seconds to settle and take five samples one second apart from `Win32_PerfRawData_PerfProc_Process` by PID. Memory columns give median bytes. CPU is the process CPU time delta divided by elapsed wall time and logical processor count. Visit Controls, Sessions with 10 Hz metering, Log and Help, then close from Controls to the tray. Measure the tray before cycling.

| Scale | View | A private working set | B private working set | A private commit | B private commit | A CPU | B CPU |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 100% | Controls | 54,984,704 | 55,001,088 | 58,085,376 | 58,101,760 | 0.000% | 0.000% |
| 100% | Sessions | 55,095,296 | 55,160,832 | 58,204,160 | 58,273,792 | 0.031% | 0.154% |
| 100% | Tray | 1,118,208 | 1,519,616 | 40,996,864 | 41,754,624 | 0.000% | 0.000% |
| 125% | Controls | 56,049,664 | 56,160,256 | 59,457,536 | 59,371,520 | 0.000% | 0.000% |
| 125% | Sessions | 56,180,736 | 56,283,136 | 59,584,512 | 59,502,592 | 0.185% | 0.139% |
| 125% | Tray | 1,523,712 | 1,368,064 | 41,447,424 | 41,508,864 | 0.000% | 0.000% |
| 150% | Controls | 57,204,736 | 57,417,728 | 60,694,528 | 60,702,720 | 0.000% | 0.000% |
| 150% | Sessions | 57,307,136 | 57,520,128 | 60,694,528 | 60,809,216 | 0.153% | 0.108% |
| 150% | Tray | 1,331,200 | 1,409,024 | 40,976,384 | 41,512,960 | 0.000% | 0.000% |

The largest increase in private working set with a window open was 208 KiB at 150%. The largest increase in private commit was 740 KiB in the tray at 100%. The trim on close makes resident tray memory sensitive to sampling time. Controls and tray CPU rounded to zero across all six runs. Sessions CPU varied most at 100%. A separate 15-second sample at 100% gave 0.110% for both builds, so the short-run CPU gap did not repeat. Track longer runs and repeated tray trims in the optimization ticket.

### Launch and single-instance handoff

First launch measures process start to the first nonzero main window handle, polling every 10 ms with file caches intact. GDI counts come from the measurement run above and held steady across its five cycles. The initial run included a transient launcher PID at 125% for A and separate outliers of 832 ms for A at 150% and 827 ms for B at 125%. The repeat below times five launches per build and scale from Start-Process until a visible DeskDuck window belongs to the original PID. It checks the window disappeared before each launch and the second process exited afterward. The visibility check has a different endpoint from the historical handle timings.

| Scale | Build | First launch (ms) | Five verified reopens (ms) | GDI open / tray |
| --- | --- | ---: | --- | ---: |
| 100% | A | 268 | 121, 126, 125, 125, 138 | 56 / 49 |
| 100% | B | 197 | 140, 128, 130, 109, 126 | 55 / 48 |
| 125% | A | 179 | 108, 108, 123, 122, 110 | 55 / 48 |
| 125% | B | 177 | 125, 121, 123, 123, 124 | 55 / 48 |
| 150% | A | 194 | 145, 111, 124, 124, 123 | 55 / 48 |
| 150% | B | 192 | 124, 125, 110, 127, 130 | 55 / 48 |

All 30 verified reopens returned to the original process. B’s median reopen times were 128, 123 and 125 ms at 100%, 125% and 150% respectively. Neither slow timing recurred.

### Windows interaction checks for B at all three scales

- Inspected all four tabs at each scale. B showed all three timing values at default size. A needed scrolling to reach them.
- At 380 × 560 logical pixels, Tab brought the Attack focus outline into view. Arrow Up moved 100 to 105 ms. Shift+Tab returned to the music field. Ctrl+Tab and Ctrl+Shift+Tab switched between Controls and Sessions.
- In a separate Audio level profile, a 40 logical pixel upward drag moved Attack from 100 to 1,100 ms. Shift-drag added 250 ms, the wheel added 10 ms and double-click restored 100 ms. Verified saved values at each scale.
- With a silent music session also listed as the sole trigger under different capitalization, Controls showed **Select a trigger app**, Sessions showed **Choose trigger apps**, and **Edit triggers** returned to Controls at every scale.
- Restored Windows scaling to 100% after the checks and confirmed the restarted app reported 96 DPI.

The release build, formatting check and workspace Clippy with warnings denied passed. All 93 workspace tests passed with all features enabled.

## Earlier baseline A

Built unchanged `08b236f` with `cargo build --release`. Windows build 26200, 100% scaling, 520 × 720 client area, five live sessions, isolated default settings, Spotify target, Session activity, no active triggers. The Sessions tab polls meters at 10 Hz.

[Controls](screenshots/issue-22/Acontrols.png) · [Sessions](screenshots/issue-22/Asessions.png) · [Log](screenshots/issue-22/Alog.png) · [Help](screenshots/issue-22/Ahelp.png)

After three seconds settling per view, sample the process by PID five times one second apart with Win32_PerfRawData_PerfProc_Process. Report medians in bytes for WorkingSetPrivate and PrivateBytes. CPU is the change in process CPU time divided by elapsed time and logical processor count. Close from Controls after visiting Sessions, Log and Help. Working set varies after the tray trim.

| View | Private working set | Private commit | CPU |
| --- | ---: | ---: | ---: |
| Controls | 55,107,584 | 58,261,504 | 0% |
| Sessions | 53,075,968 | 58,466,304 | 0.16% |
| Tray | 290,816 | 40,677,376 | 0% |

The executable was 4,197,888 bytes. First process launch took 274 ms. Time from Start-Process to the first nonzero MainWindowHandle, polling every 10 ms, includes shell overhead and excludes first paint. File caches were left intact. Five launches from the tray took 37, 37, 37, 37 and 36 ms. GetGuiResources returned 55 GDI objects open and 48 closed before and throughout the five cycles. A preliminary run stayed on Controls during simulated tab clicks. Reopened and verified the other views with pointer clicks before recording their results.

## Layout decision

The original 129 px header and navigation plus three framed groups put Duck to and timing below the fold. Tightening the vertical stack alone retains one row per trigger. Side-by-side target and trigger panels squeeze the input and buttons at 380 px. Keep a single reading order, pair trigger choices, and put detection options on one line. Let long lists extend the page without a second scrollbar.

## Earlier redesign B

Build `3219616` (originally `7c7c5eb` before the commit message change). Same release command, machine, settings, five sessions, window size and sampling procedure. The Windows client captures show [Controls](screenshots/issue-22/Bcontrols.png), [Sessions](screenshots/issue-22/Bsessions.png), [Log](screenshots/issue-22/Blog.png) and [Help](screenshots/issue-22/Bhelp.png).

| View | Private working set | Private commit | CPU |
| --- | ---: | ---: | ---: |
| Controls | 54,984,704 | 58,101,760 | 0% |
| Sessions after five cycles | 53,088,256 | 59,559,936 | 0.03% |
| Tray after Sessions | 790,528 | 40,599,552 | 0% |

The executable shrank by 8,192 bytes to 4,189,696. First launch took 279 ms, within one polling interval of A. Reopening kept the same PID. All five reopen times were 37 ms. GDI counts held at 55 open and 48 closed.

On the first pass before cycling, Sessions measured 55,148,544 resident, 58,269,696 committed and 0.12% CPU. Tray measured 1,482,752 resident, 40,968,192 committed and 0% CPU. Repeating after five cycles as in A reduced the apparent Sessions resident increase from about 2 MiB to 12 KiB. Commit rose by 1.04 MiB compared with A in that view and returned slightly below A in the tray. Recheck allocation variability over longer runs in the optimization ticket. The short samples cannot establish a CPU improvement or a leak.

## Earlier interaction checks

- Windows at 100% showed the full Controls page at 520 × 720 in both detection modes. At 380 × 560, Tab scrolled to the outlined Attack knob and Shift+Tab returned to the music field. Arrow Up changed Attack from 100 to 105 ms. Ctrl+Tab opened Sessions, Ctrl+Shift+Tab returned to Controls, and Escape dismissed Pick app. Long process names wrapped clear of PID.
- Dragging Attack up 40 px added 1,000 ms. Shift-dragging the same distance added 250 ms. The wheel moved 1,350 to 1,360 ms and double-click restored 100 ms. Checked the saved values in a separate APPDATA directory. The master switch changed the state label and indicator.
- A temporary release build set iced scale factors of 1.25 and 1.5 on the 100% display. Inspected Controls at 650 × 900 and 780 × 1080 and Sessions at 475 × 700 and 570 × 840. The override was removed before measuring B. The subsequent native checks used the unmodified release built after extending the trigger hit areas.
- Changed Windows display scaling from 100% to 125% and 150% with Controls open. GetDpiForWindow reported 120 and 144 DPI. All timing values stayed visible. Restored 100% and confirmed 96 DPI. Clicking a checkbox and clicking inside the padding beside another checkbox each removed exactly one configured offline trigger.
- Two disposable apps played silent streams on the default device. With DuckMusic22 at 80%, starting DuckTrigger22 lowered the session to 20%. Stopping the trigger restored 80%. The independent session readings matched the [ducked](screenshots/issue-22/ducked.png) and [restored](screenshots/issue-22/restored.png) views.

## Earlier follow-up after review

The final change extended the pointer target to the padding around each trigger without changing the layout. The executable was 4,189,184 bytes. First launch took 288 ms. Repeated the five-sample checks with the same counters at 100%.

| View | Private working set | Private commit | CPU |
| --- | ---: | ---: | ---: |
| Controls | 55,377,920 | 58,613,760 | 0.10% |
| After Ctrl+Tab | 55,431,168 | 58,617,856 | 0.13% |
| Tray | 937,984 | 40,714,240 | 0% |

The final sampling run lost window capture, so the Ctrl+Tab sample lacks visual confirmation. One reopen retained the PID and took 134 ms with the measurement helper started separately. The helper could no longer target the reopened window reliably. Use the matched five-cycle A and B runs above for timing comparisons. The final check confirmed 55 GDI objects open and 48 closed.
