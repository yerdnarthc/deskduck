# Code Signing Policy

Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

## Signed Artifacts & Build Integrity

The following Windows x64 release artifacts are eligible for code signing:

- `DeskDuck.exe` (installed application binary)
- `DeskDuck-<version>-portable.exe` (standalone portable binary)
- `DeskDuck-<version>-Setup.exe` (Windows Setup Wizard installer)

All signed artifacts are built exclusively from tagged commits via automated GitHub Actions workflows from the public, MIT-licensed [DeskDuck repository](https://github.com/yerdnarthc/deskduck). Each release publishes SHA-256 checksums for its artifacts in `update-manifest.json` so users can verify download integrity.

## Team Roles

| Role | GitHub Account | Responsibility |
| --- | --- | --- |
| Committer | `yerdnarthc` | Authors and merges code changes to the repository |
| Reviewer | `yerdnarthc` | Reviews changes and release readiness before tagging |
| Release Signing Approver | `yerdnarthc` | Approves SignPath signing requests for tagged releases |

Multi-factor authentication (MFA) is enforced on all GitHub and SignPath accounts with repository, release, or signing privileges.

## Privacy Policy

DeskDuck runs entirely locally on Windows:

- **Zero telemetry:** DeskDuck collects no telemetry, analytics, usage metrics, or crash reports.
- **No external data transfer:** No audio data, process lists, or personal information ever leaves your machine.
- **Local configuration only:** Settings are stored locally in `%APPDATA%\DeskDuck\settings.json`.
- **Optional future update checks:** If update checking is added in a future release, it will only query GitHub Releases and will be user-toggleable.

## System Changes & Uninstallation

- **Install location:** The Windows Setup Wizard installs per-user by default under `%LocalAppData%\Programs\DeskDuck\` (no UAC elevation required), with an optional All Users install mode.
- **Startup integration:** If you enable "Start with Windows", DeskDuck registers a standard Windows Run entry under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (or `HKLM\Software\Microsoft\Windows\CurrentVersion\Run` for All Users).
- **Clean uninstallation:** DeskDuck can be uninstalled cleanly at any time via Windows **Installed apps** / **Add or remove programs**, removing installed binaries, shortcuts, and startup entries while preserving `%APPDATA%\DeskDuck\settings.json` unless you opt in to removing settings.
