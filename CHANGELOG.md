# Changelog

All notable changes to MuscDuck will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.0.0-beta.4] - 2026-12-14

### Added
- Add circular progress ring inside update download button by @yerdnarthc
- Address code review notes for handoff by @yerdnarthc
- Add audio-restoring silent installer and portable self-replace handoff by @yerdnarthc
- Add verified update download with SHA-256 and Authenticode guard by @yerdnarthc
- Address code review notes by @yerdnarthc
- Add background and manual update discovery by @yerdnarthc

### Changed
- Switch git-cliff to github-keepachangelog template by @yerdnarthc
- Document optional GitHub Releases update checks and opt-out by @yerdnarthc
- Guard Ready button activation and reuse download buffer by @yerdnarthc
- Show plain update-check errors in Help while keeping diagnostics in Log by @yerdnarthc
- Distill update banner to flat borderless strip by @yerdnarthc
- Polish update banner layout and hierarchy by @yerdnarthc

### Fixed
- Spawn silent installer before exit so Inno Setup relaunches by @yerdnarthc

### Removed
- Remove tooltip em-dash and use app icon in tray notification by @yerdnarthc

## [2.0.0-beta.3] - 2026-12-13

### Changed
- Reformat README features and remove em-dashes by @yerdnarthc
- Bump version to 2.0.0-beta.3 by @yerdnarthc
- Update README demo video for MuscDuck by @yerdnarthc
- Refresh README screenshots for MuscDuck by @yerdnarthc
- Rename DeskDuck to MuscDuck across workspace, installer, CI, and docs by @yerdnarthc

### Fixed
- Fix post-rename DeskDuck references and links by @yerdnarthc

## [2.0.0-beta.2] - 2026-12-13

### Added
- Add GitHub Actions release workflow and update manifest generator by @yerdnarthc
- Add SignPath code signing policy and installer README guidance by @yerdnarthc
- Add Inno Setup wizard and Restart Manager support by @yerdnarthc

### Changed
- Bump version to 2.0.0-beta.2 by @yerdnarthc
- Integrate gated two-stage SignPath code signing by @yerdnarthc
- Untrack local agent artifacts and remove unused v1 tray gif by @yerdnarthc

### Fixed
- Point publisher and support URLs to yerdnarthc/deskduck by @yerdnarthc
- Relaunch via ExecAsOriginalUser on silent upgrade fallback by @yerdnarthc
- Set PE FileDescription to DeskDuck for Task Manager by @yerdnarthc
- Embed DeskDuck icon and version metadata in Windows executable by @yerdnarthc

## [2.0.0-beta] - 2026-12-13

### Added
- Add TOC, quick links, Built With, and acknowledgments by @yerdnarthc
- Add emojis to Features section by @yerdnarthc
- Add keyboard navigation and clear focus outlines by @yerdnarthc
- Add topic navigation and clarify detection and timing by @yerdnarthc
- Add keyboard control for auto ducking and clarify release levels by @yerdnarthc
- Add live Attack, Hold and Release rotary knobs by @yerdnarthc
- Address rust-code-review findings (nested scroll, clones, help tooltip) by @yerdnarthc
- Address rust-code-review findings for session_end and tray fallback by @yerdnarthc
- Add headless monitor CLI usage guide by @yerdnarthc
- Address rust-code-review findings by @yerdnarthc
- Address rust-code-review findings and expand edge-case tests by @yerdnarthc
- Add GitHub Actions workflow and local pre-commit hook by @yerdnarthc
- Add new app screenshots for release v1.0.1-beta and update README to reflect the release by @yerdnarthc

### Changed
- Generate CHANGELOG.md for v2.0.0-beta by @yerdnarthc
- Embed v2.0.0-beta demo video by @yerdnarthc
- Refine wording and tighten feature pitch by @yerdnarthc
- Polish v2.0.0-beta README and refresh release screenshots by @yerdnarthc
- Configure git-cliff and bump version to 2.0.0-beta by @yerdnarthc
- Move TrayExecutor below imports after review by @yerdnarthc
- Optimize memory footprint, executor threads, and meter lifecycle by @yerdnarthc
- Refine heading hierarchy and indentation by @yerdnarthc
- Clarify first test and troubleshooting by @yerdnarthc
- Flatten the Music app field and checkboxes by @yerdnarthc
- Centralize session row text colors and test contrast by @yerdnarthc
- Prioritize music and triggers and adapt Sessions to narrow windows by @yerdnarthc
- Summarize playback and detection in Sessions by @yerdnarthc
- Keep the header compact and show selected triggers first by @yerdnarthc
- Keep the ducking switch visible across tabs and refine control spacing by @yerdnarthc
- Flatten Controls and show timing at the default window size by @yerdnarthc
- Record Spotify volume restoration after Windows sign-out by @yerdnarthc
- Verify untouched beta settings in the standalone release by @yerdnarthc
- Record verified foreground handoff for #15 by @yerdnarthc
- Trim tray working set and verify standalone Windows release by @yerdnarthc
- Document DeskDuck feature branch naming by @yerdnarthc
- Guide agent tool selection and share DeskDuck Serena memories by @yerdnarthc
- Use plain CLI log format and tighten Help copy by @yerdnarthc
- Implement Sessions, Log, and Help tabs with adaptive meter demand by @yerdnarthc
- Pair Jost Medium/Bold with Iosevka Extended and sharpen small UI text by @yerdnarthc
- Subset official Iosevka v34.9.2 Regular and Bold fonts by @yerdnarthc
- Implement Gruvbox Dark theme, Jost/Iosevka fonts, Status Hero & Controls tab by @yerdnarthc
- Implement headless iced::daemon shell, single-instance, tray, and WM_ENDSESSION by @yerdnarthc
- Implement unified WASAPI audio engine and monitor CLI by @yerdnarthc
- Port DuckEngine state machine and fake-clock test suite by @yerdnarthc
- Scaffold Rust workspace and deskduck-core AppSettings parity by @yerdnarthc

### Fixed
- Prompt for a trigger when only the music app is configured by @yerdnarthc
- Report music volume and ducking per session by @yerdnarthc
- Refresh trigger attribution and reconcile case-only target edits by @yerdnarthc
- Enable keyboard paging and correct session meter and trigger feedback by @yerdnarthc
- Show switch and knob focus rings only during keyboard navigation by @yerdnarthc
- Improve contrast for unchecked boxes and unfilled slider tracks by @yerdnarthc
- Show confirmed session volume and explain when Test Duck is unavailable by @yerdnarthc
- Make the full trigger choice clickable and verify Windows scaling by @yerdnarthc
- Scroll focused controls into view on the same redraw by @yerdnarthc
- Honor knob endpoints for off-grid saved timings by @yerdnarthc
- Apply rust-code-review findings (DUCKING badge, no-wrap numeric cells, log casing) by @yerdnarthc
- Apply rust-code-review findings (column alignment, borrowed rows, post-open log scroll) by @yerdnarthc
- Initialize COM before SHGetFileInfoW to prevent CI access violation by @yerdnarthc
- Apply rust-code-review findings (slider I/O, icon negative cache, trigger targets, tests) by @yerdnarthc
- Polish Releasing reason text and monitor meter labels by @yerdnarthc

### Removed
- Remove translucent hero shadow to avoid iced_tiny_skia unclipped-shadow bug by @yerdnarthc
- Remove post-1.85 let-chains and tighten lint/agent guardrails by @yerdnarthc

## [1.0.1-beta] - 2026-09-29

### Changed
- Toggle-first hero hierarchy and stronger press feedback by @yerdnarthc
- Enforce single instance with foreground handoff by @yerdnarthc

## [1.0.0-beta] - 2026-09-29

### Added
- Add system tray gif and section to README by @yerdnarthc
- Add video demo to README by @yerdnarthc
- Add MIT License to the project by @yerdnarthc
- Add docs for app screenshots and demo by @yerdnarthc
- Add project README with placeholders for assets by @yerdnarthc
- Add olive-cream theme dictionary and control styles by @yerdnarthc
- Add FL-style rotary knob control by @yerdnarthc
- Add mode selector, threshold slider and live dB column by @yerdnarthc
- Add 3 dB hysteresis latching against threshold flicker by @yerdnarthc
- Add Level trigger mode with threshold setting by @yerdnarthc
- Add main viewmodel, app wiring and main window UI by @yerdnarthc
- Add duck engine state machine (attack/hold/release) by @yerdnarthc
- Add per-session target volume controller by @yerdnarthc
- Add event-driven audio session monitor by @yerdnarthc
- Add JSON settings service under %AppData% by @yerdnarthc
- Add core models (DuckState, AudioSessionInfo, AppSettings, ProcessNames) by @yerdnarthc

### Changed
- Configure single-file publishing by @yerdnarthc
- Improve and polish README.md by @yerdnarthc
- Version stamp in bottom-right corner by @yerdnarthc
- Center main window on open by @yerdnarthc
- Label ducking mode radio group by @yerdnarthc
- Restore target on exit and persist live capture by @yerdnarthc
- Persist pending target restore across restarts by @yerdnarthc
- Dark-themed tray context menu by @yerdnarthc
- Close to tray with context menu and status tooltip by @yerdnarthc
- Manual-style user guide in help window by @yerdnarthc
- Contextual help window with user guide by @yerdnarthc
- Promote Enabled to hero power toggle by @yerdnarthc
- Icons in diagnostics rows and closed target box by @yerdnarthc
- Show app icons in target and trigger pickers by @yerdnarthc
- Tint native titlebar and border via DWM by @yerdnarthc
- Contrasting type scale and looser spacing by @yerdnarthc
- Apply moodboard theme (palette, Space Mono, logo, icons) by @yerdnarthc
- Vendor Space Mono font, logo and exe icon assets by @yerdnarthc
- Re-accent knobs and sliders to theme by @yerdnarthc
- Move sessions and log into toggleable tool windows by @yerdnarthc
- Restructure main window into status/target/trigger/how sections by @yerdnarthc
- Replace timing text boxes with knobs by @yerdnarthc
- Allow duck factor down to 1% by @yerdnarthc
- Poll session peak meters and feed readings to engine by @yerdnarthc
- Initialize WPF .NET 10 project with NAudio 3.1.0 by @yerdnarthc

### Fixed
- Correct app version in .csproj from v1.0.0 to v1.0.0-beta and update MainViewModel to correctly render it by @yerdnarthc
- Kill default blue glow in table headers and selections by @yerdnarthc
- Adjust labels, texts fontsize, layout margins by @yerdnarthc
- Resolve designer-time resource and null-image errors by @yerdnarthc
- Adjust minheight and maxheight to mainwindow forms by @yerdnarthc
- Persist capture on every fresh duck by @yerdnarthc
- Retain pre-duck volume and reconcile on target return by @yerdnarthc
- Flat gray hover in tray menu by @yerdnarthc
- Hide target app from trigger checklist by @yerdnarthc
- Set font explicitly on help document by @yerdnarthc
- Adjust views width and height by @yerdnarthc
- Align help button to header top by @yerdnarthc
- Amber status dot through hold and release by @yerdnarthc
- Breathe between trigger list/radios and knobs/tip by @yerdnarthc
- Host GridViewRowPresenter in diagnostics rows by @yerdnarthc
- Render session/log button labels instead of bare counts by @yerdnarthc
- Resolve dark background and bundle Space Mono correctly by @yerdnarthc
- Accessibility pass on new UI by @yerdnarthc
- Commit process name (not display label) from target dropdown by @yerdnarthc
- Update app list in place so combo text survives refresh by @yerdnarthc
- Make controller invalidation exception-safe by @yerdnarthc
- Make audio teardown exception-safe for shutdown by @yerdnarthc
- Map AudioSessionState enum names to Active/Inactive/Expired by @yerdnarthc

### Removed
- Remove section outlines and theme scrollbars dark by @yerdnarthc
- Remove StartupUri conflicting with manual window creation by @yerdnarthc

### New Contributors
* @yerdnarthc made their first contribution

[2.0.0-beta.4]: https://github.com/yerdnarthc/muscduck/compare/v2.0.0-beta.3...v2.0.0-beta.4
[2.0.0-beta.3]: https://github.com/yerdnarthc/muscduck/compare/v2.0.0-beta.2...v2.0.0-beta.3
[2.0.0-beta.2]: https://github.com/yerdnarthc/muscduck/compare/v2.0.0-beta...v2.0.0-beta.2
[2.0.0-beta]: https://github.com/yerdnarthc/muscduck/compare/v1.0.1-beta...v2.0.0-beta
[1.0.1-beta]: https://github.com/yerdnarthc/muscduck/compare/v1.0.0-beta...v1.0.1-beta

<!-- generated by git-cliff -->
