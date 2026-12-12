# Windows verification

- Follow [Rust verification commands](../../docs/agents/rust.md#verification-commands) from the workspace root. The pre-commit hook checks a subset of CI.
- CI also compiles tests on the minimum supported Rust version. For compiler compatibility changes, use the version in Cargo.toml and the MSRV guidance in the Rust guide.
- Verify UI changes manually on Windows with the release executable in `mem:suggested_commands`.
- After module additions or moves, refresh any local Codegraph index with `codegraph sync`. For changes to lasting project rules, follow `mem:memory_maintenance`.
