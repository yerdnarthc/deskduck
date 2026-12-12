# DeskDuck
Windows tray app that lowers a target music app’s volume when trigger apps become active.
- Start in crates/deskduck-app/src/main.rs. For daemon lifetime, tray and rendering constraints see `mem:app/core`.
- For WASAPI ownership and session sampling see `mem:audio/core`. For ducking decisions and settings compatibility see `mem:domain/core`.
- For toolchain constraints see `mem:tech_stack`. For lint and documentation rules see `mem:conventions`.
- For local builds and legacy source lookup see `mem:suggested_commands`. For verification and CI see `mem:task_completion`.
- Follow AGENTS.md. Read docs/agents/issue-tracker.md before using gh. Follow docs/agents/domain.md for glossary terms and ADR conflicts.