# Workspace rules
- Follow the feature branch naming rule in `AGENTS.md` when starting an issue.
- docs/agents/rust.md takes precedence over skill defaults. Check root Cargo.toml, clippy.toml and rustfmt.toml.
- Use two-variant enums for flags in function signatures. Boolean parameter limit is zero. Prefer #[expect(..., reason = "...")] for justified lint exceptions.
- Production unwrap/expect denied. Tests have exemptions. Document unsafe contracts and justify each unsafe block with a safety comment. Separate unsafe operations even in unsafe functions.
- Log format `<tag>: <lowercase message>` in ASCII without a trailing period. Avoid em dashes in UI and Help.