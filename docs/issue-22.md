# DeskDuck interface verification for [#22](https://github.com/yerdnarthc/deskduck/issues/22)

## Baseline A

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

## Redesign B

Build `7c7c5eb`. Same release command, machine, settings, five sessions, window size and sampling procedure. The Windows client captures show [Controls](screenshots/issue-22/Bcontrols.png), [Sessions](screenshots/issue-22/Bsessions.png), [Log](screenshots/issue-22/Blog.png) and [Help](screenshots/issue-22/Bhelp.png).

| View | Private working set | Private commit | CPU |
| --- | ---: | ---: | ---: |
| Controls | 54,984,704 | 58,101,760 | 0% |
| Sessions after five cycles | 53,088,256 | 59,559,936 | 0.03% |
| Tray after Sessions | 790,528 | 40,599,552 | 0% |

The executable shrank by 8,192 bytes to 4,189,696. First launch took 279 ms, within one polling interval of A. Reopening kept the same PID. All five reopen times were 37 ms. GDI counts held at 55 open and 48 closed.

On the first pass before cycling, Sessions measured 55,148,544 resident, 58,269,696 committed and 0.12% CPU. Tray measured 1,482,752 resident, 40,968,192 committed and 0% CPU. Repeating after five cycles as in A reduced the apparent Sessions resident increase from about 2 MiB to 12 KiB. Commit rose by 1.04 MiB compared with A in that view and returned slightly below A in the tray. Recheck allocation variability over longer runs in the optimization ticket. The short samples cannot establish a CPU improvement or a leak.

## Interaction checks

- Windows at 100% showed the full Controls page at 520 × 720 in both detection modes. At 380 × 560, Tab scrolled to the outlined Attack knob and Shift+Tab returned to the music field. Arrow Up changed Attack from 100 to 105 ms. Ctrl+Tab opened Sessions, Ctrl+Shift+Tab returned to Controls, and Escape dismissed Pick app. Long process names wrapped clear of PID.
- Dragging Attack up 40 px added 1,000 ms. Shift-dragging the same distance added 250 ms. The wheel moved 1,350 to 1,360 ms and double-click restored 100 ms. Checked the saved values in a separate APPDATA directory. The master switch changed the state label and indicator.
- A temporary release build set iced scale factors of 1.25 and 1.5 on the 100% display. Inspected Controls at 650 × 900 and 780 × 1080 and Sessions at 475 × 700 and 570 × 840. The override was removed before measuring B. The subsequent native checks used the unmodified release built after extending the trigger hit areas.
- Changed Windows display scaling from 100% to 125% and 150% with Controls open. GetDpiForWindow reported 120 and 144 DPI. All timing values stayed visible. Restored 100% and confirmed 96 DPI. Clicking a checkbox and clicking inside the padding beside another checkbox each removed exactly one configured offline trigger.
- Two disposable apps played silent streams on the default device. With DuckMusic22 at 80%, starting DuckTrigger22 lowered the session to 20%. Stopping the trigger restored 80%. The independent session readings matched the [ducked](screenshots/issue-22/ducked.png) and [restored](screenshots/issue-22/restored.png) views.

## Follow-up after review

The final change extended the pointer target to the padding around each trigger without changing the layout. The executable was 4,189,184 bytes. First launch took 288 ms. Repeated the five-sample checks with the same counters at 100%.

| View | Private working set | Private commit | CPU |
| --- | ---: | ---: | ---: |
| Controls | 55,377,920 | 58,613,760 | 0.10% |
| After Ctrl+Tab | 55,431,168 | 58,617,856 | 0.13% |
| Tray | 937,984 | 40,714,240 | 0% |

The final sampling run lost window capture, so the Ctrl+Tab sample lacks visual confirmation. One reopen retained the PID and took 134 ms with the measurement helper started separately. The helper could no longer target the reopened window reliably. Use the matched five-cycle A and B runs above for timing comparisons. The final check confirmed 55 GDI objects open and 48 closed.
