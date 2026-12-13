# Windows x64
- Cargo workspace, Rust 2024, resolver 2. Keep rust-version in Cargo.toml and msrv in clippy.toml aligned (1.92). CI derives the minimum toolchain from Cargo metadata.
- Workspace dependencies live in root Cargo.toml. Core uses Serde JSON. Audio uses windows and windows-core 0.62, with crossbeam-channel for communication. Neither core nor audio uses an async runtime.
- iced 0.14 daemon uses tiny-skia, thread-pool and image-without-codecs. tray-icon 0.28. Release builds abort on panic.