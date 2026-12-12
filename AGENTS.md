# DeskDuck

DeskDuck is a Windows tray app that lowers a music app's volume when a trigger app becomes active.

For a small, local edit such as a typo, read the affected text and check the diff. Load tools, skills and project notes only when they answer a question the task raises.

## Project rules

- Name feature branches `feat/issue-<issue-number>-<feature>`. Use lowercase kebab-case for the feature name, as in `feat/issue-14-rotary-knob`.
- Before changing Rust, read [Rust posture](docs/agents/rust.md) for crate boundaries, MSRV, unsafe rules, Windows and UI conventions.
- Before exploring domain behavior, follow [domain guidance](docs/agents/domain.md) for terminology and architectural decisions.
- Before running `gh`, read [issue tracking](docs/agents/issue-tracker.md). Use `gh` for DeskDuck issues and specs. Use GitHub MCP for pull request and CI context.

## UI work

For UI design, implementation, critique, audits and polish, use [Impeccable](.agents/skills/impeccable/SKILL.md) with [iced-design](.agents/skills/iced-design/SKILL.md). Follow the [iced integration guide](.agents/skills/iced-design/reference/impeccable.md) for native widgets and command overrides.

- Read [PRODUCT.md](PRODUCT.md) for user priorities and [DESIGN.md](DESIGN.md) for the existing visual system. Use Impeccable's Operate mode for app controls.
- Follow [Rust posture](docs/agents/rust.md) for rendering and manual Windows release checks. Skip web hooks, detectors, browser previews and `iced-remote` setup.
- When the design system changes, refresh `DESIGN.md` and [its companion file](.impeccable/design.json) together using the [iced documentation guide](.agents/skills/iced-design/reference/impeccable-design-md.md).

## Choose a tool

- **Serena** for a known symbol, references, diagnostics or a rename. On first use, call `initial_instructions` and confirm DeskDuck is active. For project context, start at `mem:core` and follow only relevant links.
- **Codegraph** for unfamiliar flows, callers across crates or the impact of a change. Use Serena to resolve any remaining symbol questions. Check the current source before editing.
- **Crates.io MCP** for crate versions, features and dependencies. **Context7** for API usage at the version resolved in `Cargo.lock`.
- **Cargo** for local checks. If using Cargo MCP, call `set_working_directory` with the absolute workspace root first. Use the CLI for flags the server lacks.

If a tool is unavailable, use local search, source files and Cargo where possible. For a new machine or missing integration, see [agent setup](docs/agents/setup.md).

## Finish a change

- Check the requested behavior and review the diff. For Rust changes, run the [workspace checks](docs/agents/rust.md#verification-commands). Verify UI changes manually on Windows.
- For docs, check affected links and commands. When a durable project rule changes, follow [memory maintenance](.serena/memories/memory_maintenance.md) and include affected notes in the same change.
- Report what passed, what failed and anything left unverified.
