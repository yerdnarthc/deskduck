# Rust Project Posture

Recorded configuration for engineering skills working in this repository. This file wins over skill defaults.

## Posture

- **Edition:** `2024`
- **MSRV:** `1.85` (kept in sync across `Cargo.toml` `rust-version` and `clippy.toml` `msrv`)
- **Async runtime:** None in `deskduck-core` / `deskduck-audio` (dedicated MTA COM thread for WASAPI); `iced` daemon in `deskduck-app`
- **`no_std`:** `std` (Windows desktop application, `win-x64`)
- **Unsafe policy:** Allowed with review at workspace level (`unsafe_op_in_unsafe_fn`, `undocumented_unsafe_blocks`, `multiple_unsafe_ops_per_block`, `missing_safety_doc` denied); `deskduck-core` is `#![forbid(unsafe_code)]`

## Workspace crates

- `crates/deskduck-core` — pure safe domain logic, settings persistence, deterministic ducking engine
- `crates/deskduck-audio` — Windows Core Audio (WASAPI) session monitoring and volume control (COM FFI)
- `crates/deskduck-app` — `iced` 0-window tray daemon binary (`deskduck`)

## Verification commands

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
```

When diagnosing clippy failures under `rtk`, use `rtk bypass cargo clippy --workspace --all-targets` so error lines are not condensed away.

Optional supply-chain check: `cargo audit`. (`cargo hack`, `cargo udeps`, and `cargo miri` are not currently configured.) After adding or reorganizing modules across tickets, run `codegraph sync` to keep the local `.codegraph/` index fresh.

## Pre-commit hook

Local commits can run `.githooks/pre-commit` (checks staged `.rs` formatting with `rustfmt --check` and lints with `cargo clippy --workspace --all-targets -- --no-deps`; reports and stops without rewriting files).

Enable once per clone:

```powershell
git config core.hooksPath .githooks
```

Bypass for WIP commits or emergencies with `git commit --no-verify`. CI remains the real gate.
