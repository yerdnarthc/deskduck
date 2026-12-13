# crates/deskduck-app

- For UI changes and reviews, follow [UI work](../../../AGENTS.md#ui-work) for Impeccable, iced-design and the shared design references.
- main.rs starts the shutdown coordinator and iced daemon. The tray process can run with zero windows. Check shutdown.rs and session_end.rs for exit paths, app.rs for daemon events and UI state.
- Keep shadows transparent to avoid tiny-skia clipping artifacts during scroll and repaint. Align table headers and rows in the same padded container. Keep numeric/status text on one line and pair status colors with text.
- For icon tests initialize COM with paired cleanup before SHGetFileInfoW. Serialize Shell icon and process-wide GDI resource tests with a shared mutex. See docs/agents/rust.md for Win32 callback and handle ownership rules.
