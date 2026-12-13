# Set up a DeskDuck checkout

Start in PowerShell at the repository root on Windows x64. Install only the tools you plan to use. Keep credentials, absolute machine paths and MCP client settings outside the repository.

## Rust development

Install Git, rustup, Visual Studio Build Tools with **Desktop development with C++**, and the Windows SDK. With the stable MSVC toolchain active, run

```powershell
rustup show active-toolchain
rustup component add rustfmt clippy rust-analyzer
cargo metadata --format-version 1 --no-deps
```

Confirm Cargo lists the core, audio and app crates. See [Rust posture](rust.md) for the minimum compiler version, workspace checks and optional Git hook. For issues, read [issue tracking](issue-tracker.md) before checking GitHub CLI authentication with `gh auth status`.

## Local MCP servers

Use `Get-Command` to find existing binaries before installing anything. Register each chosen launch command as a stdio server in your client, with the checkout root as its working directory. If the desktop app cannot find a command, use the executable path returned by `Get-Command`.

| Server | Install if missing | Launch |
| --- | --- | --- |
| [Serena](https://github.com/oraios/serena) | `uv tool install -p 3.13 serena-agent` | `serena start-mcp-server --context ide --project-from-cwd` |
| [Codegraph](https://github.com/colbymchenry/codegraph) | `npm install -g @colbymchenry/codegraph` | `codegraph serve --mcp` |
| [Cargo MCP](https://github.com/jbr/cargo-mcp) | `cargo install cargo-mcp` | `cargo-mcp serve` with `CARGO_MCP_DEFAULT_TOOLCHAIN=stable` |
| [Crates.io MCP](https://github.com/joshrotenberg/cratesio-mcp) | `cargo install cratesio-mcp` | `cratesio-mcp --transport stdio` |

For Codegraph, run `codegraph init --local-only` once in a fresh checkout. Use `codegraph sync` to refresh an existing index and `codegraph status` to inspect it.

Serena uses rust-analyzer directly. The tracked project configuration and [memories](../../.serena/memories/core.md) travel with the clone. If Serena reports missing onboarding, check the active checkout and memory files before creating any notes.

## Remote MCP servers

For the same remote connections used in Codex, register these HTTP endpoints in your user settings.

| Server | URL | Authentication |
| --- | --- | --- |
| GitHub | `https://api.githubcopilot.com/mcp/` | Set `bearer_token_env_var` to the variable name `GITHUB_TOKEN`. Make the token available to the client before launch. |
| Context7 | `https://mcp.context7.com/mcp/oauth` | Use the client's OAuth sign-in. |

## Verify in a fresh session

In Codex, `codex mcp list` shows registrations. Test the connections you enabled from the agent itself.

| Connection | Read-only check |
| --- | --- |
| Serena | Call `initial_instructions`, confirm DeskDuck and Rust, then read `mem:core` and find `DuckEngine` in `deskduck-core`. |
| Codegraph | Explore `DuckEngine` and compare its definition and callers with the checkout. |
| Cargo MCP | Call `set_working_directory` with the absolute checkout root, then `cargo_fmt_check`. |
| Crates.io MCP | Call `get_crate_info` for `serde`. |
| GitHub MCP | Authenticate through the client and confirm the account can read `yerdnarthc/deskduck`. |
| Context7 | Authenticate through the client, resolve Serde and retrieve a derive example. |

If a connection is unavailable, the [project instructions](../../AGENTS.md) and Markdown files under `.serena/memories/` remain readable from disk. For example, `mem:audio/core` maps to `.serena/memories/audio/core.md`.
