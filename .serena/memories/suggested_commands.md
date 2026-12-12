# PowerShell at repo root
- Run the tray daemon with `cargo run -p deskduck-app --bin deskduck`.
- Build with `cargo build --release -p deskduck-app`, launch with `.\target\release\deskduck.exe`.
- For C# parity, locate files with `git ls-tree -r --name-only v1.0.1-beta -- DeskDuck`, then use `git show v1.0.1-beta:DeskDuck/<path>`. Working-tree DeskDuck/ holds ignored artifacts.
- Optional local hook setup once per clone via `git config core.hooksPath .githooks`.
- See `mem:task_completion` for test, formatting and lint commands.