# Changelog

All notable changes to DeskDuck will be documented in this file.

## [2.0.0-beta] - 2026-12-13

### Features

- *(workspace)* Scaffold Rust workspace and deskduck-core AppSettings parity (#8)
- *(core)* Port DuckEngine state machine and fake-clock test suite (#9)
- *(audio)* Implement unified WASAPI audio engine and monitor CLI
- *(app)* Implement headless iced::daemon shell, single-instance, tray, and WM_ENDSESSION (#11)
- *(app)* Implement Gruvbox Dark theme, Jost/Iosevka fonts, Status Hero & Controls tab (#12)
- *(app)* Implement Sessions, Log, and Help tabs with adaptive meter demand
- *(app)* Add live Attack, Hold and Release rotary knobs (#14)
- *(app)* Flatten Controls and show timing at the default window size (#22)
- *(app)* Keep the ducking switch visible across tabs and refine control spacing (#22)
- *(app)* Add keyboard control for auto ducking and clarify release levels (#22)
- *(app)* Keep the header compact and show selected triggers first (#22)
- *(app)* Summarize playback and detection in Sessions (#22)
- *(app)* Prioritize music and triggers and adapt Sessions to narrow windows (#22)
- *(help)* Add topic navigation and clarify detection and timing (#22)
- *(help)* Add keyboard navigation and clear focus outlines (#22)

### Bug Fixes

- *(core)* Remove post-1.85 let-chains and tighten lint/agent guardrails
- *(core)* Address rust-code-review findings and expand edge-case tests
- *(audio)* Address rust-code-review findings
- *(audio,core)* Polish Releasing reason text and monitor meter labels
- *(app)* Address rust-code-review findings for session_end and tray fallback
- *(app)* Address rust-code-review findings (nested scroll, clones, help tooltip)
- *(app)* Remove translucent hero shadow to avoid iced_tiny_skia unclipped-shadow bug
- *(app)* Apply rust-code-review findings (slider I/O, icon negative cache, trigger targets, tests)
- *(app)* Initialize COM before SHGetFileInfoW to prevent CI access violation
- *(app)* Apply rust-code-review findings (column alignment, borrowed rows, post-open log scroll)
- Apply rust-code-review findings (DUCKING badge, no-wrap numeric cells, log casing)
- *(app)* Honor knob endpoints for off-grid saved timings
- *(app)* Scroll focused controls into view on the same redraw
- *(app)* Make the full trigger choice clickable and verify Windows scaling (#22)
- *(app)* Show confirmed session volume and explain when Test Duck is unavailable (#22)
- *(app)* Improve contrast for unchecked boxes and unfilled slider tracks (#22)
- *(app)* Show switch and knob focus rings only during keyboard navigation (#22)
- *(app)* Enable keyboard paging and correct session meter and trigger feedback (#22)
- *(app)* Refresh trigger attribution and reconcile case-only target edits (#22)
- *(app)* Report music volume and ducking per session (#22)
- *(app)* Prompt for a trigger when only the music app is configured (#22)

### Performance

- *(app)* Trim tray working set and verify standalone Windows release (#15)
- Optimize memory footprint, executor threads, and meter lifecycle (#23)

### Refactor

- *(app)* Centralize session row text colors and test contrast (#22)

### Documentation

- Add new app screenshots for release v1.0.1-beta and update README to reflect the release
- *(audio)* Add headless monitor CLI usage guide
- Guide agent tool selection and share DeskDuck Serena memories
- Document DeskDuck feature branch naming
- Record verified foreground handoff for #15
- Verify untouched beta settings in the standalone release (#15)
- Record Spotify volume restoration after Windows sign-out (#15)
- *(help)* Clarify first test and troubleshooting (#22)
- *(readme)* Polish v2.0.0-beta README and refresh release screenshots
- *(readme)* Refine wording and tighten feature pitch
- *(readme)* Add emojis to Features section
- *(readme)* Add TOC, quick links, Built With, and acknowledgments
- *(readme)* Embed v2.0.0-beta demo video

### Styling

- Use plain CLI log format and tighten Help copy
- *(app)* Flatten the Music app field and checkboxes (#22)
- *(help)* Refine heading hierarchy and indentation (#22)
- Move TrayExecutor below imports after review

### Miscellaneous Tasks

- *(rust)* Add GitHub Actions workflow and local pre-commit hook
- *(app)* Subset official Iosevka v34.9.2 Regular and Bold fonts
- *(app)* Pair Jost Medium/Bold with Iosevka Extended and sharpen small UI text
- *(release)* Configure git-cliff and bump version to 2.0.0-beta

## [1.0.1-beta] - 2026-09-29

### Features

- Enforce single instance with foreground handoff
- Toggle-first hero hierarchy and stronger press feedback

## [1.0.0-beta] - 2026-09-29

### Features

- Add core models (DuckState, AudioSessionInfo, AppSettings, ProcessNames)
- Add JSON settings service under %AppData%
- Add event-driven audio session monitor
- Add per-session target volume controller
- Add duck engine state machine (attack/hold/release)
- Add main viewmodel, app wiring and main window UI
- Add Level trigger mode with threshold setting
- Poll session peak meters and feed readings to engine
- Add 3 dB hysteresis latching against threshold flicker
- Add mode selector, threshold slider and live dB column
- Allow duck factor down to 1%
- Add FL-style rotary knob control
- Replace timing text boxes with knobs
- Add olive-cream theme dictionary and control styles
- Restructure main window into status/target/trigger/how sections
- Move sessions and log into toggleable tool windows
- Re-accent knobs and sliders to theme
- Vendor Space Mono font, logo and exe icon assets
- Apply moodboard theme (palette, Space Mono, logo, icons)
- Contrasting type scale and looser spacing
- Tint native titlebar and border via DWM
- Show app icons in target and trigger pickers
- Icons in diagnostics rows and closed target box
- Promote Enabled to hero power toggle
- Contextual help window with user guide
- Manual-style user guide in help window
- Close to tray with context menu and status tooltip
- Dark-themed tray context menu
- Persist pending target restore across restarts
- Restore target on exit and persist live capture
- Label ducking mode radio group
- Center main window on open
- Version stamp in bottom-right corner

### Bug Fixes

- Map AudioSessionState enum names to Active/Inactive/Expired
- Make audio teardown exception-safe for shutdown
- Make controller invalidation exception-safe
- Remove StartupUri conflicting with manual window creation
- Update app list in place so combo text survives refresh
- Commit process name (not display label) from target dropdown
- Accessibility pass on new UI
- Resolve dark background and bundle Space Mono correctly
- Render session/log button labels instead of bare counts
- Host GridViewRowPresenter in diagnostics rows
- Breathe between trigger list/radios and knobs/tip
- Amber status dot through hold and release
- Remove section outlines and theme scrollbars dark
- Align help button to header top
- Adjust views width and height
- Set font explicitly on help document
- Hide target app from trigger checklist
- Flat gray hover in tray menu
- Retain pre-duck volume and reconcile on target return
- Persist capture on every fresh duck
- *(ui)* Adjust minheight and maxheight to mainwindow forms
- Resolve designer-time resource and null-image errors
- *(ui)* Adjust labels, texts fontsize, layout margins
- Kill default blue glow in table headers and selections
- Correct app version in .csproj from v1.0.0 to v1.0.0-beta and update MainViewModel to correctly render it

### Documentation

- Add project README with placeholders for assets
- Add docs for app screenshots and demo
- Improve and polish README.md
- Add system tray gif and section to README

### Miscellaneous Tasks

- Initialize WPF .NET 10 project with NAudio 3.1.0

### Other

- Add MIT License to the project
- Add video demo to README

Added a link to the video demonstration in the README.
- Configure single-file publishing


