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

## Maintainer Activation Checklist

SignPath signing is pre-wired in `.github/workflows/release.yml` and remains cleanly skipped while `SIGNPATH_ORG_ID` is unset. Once SignPath Foundation approves the repository, signing activates automatically on the next `v*` tag or `workflow_dispatch` run with zero code changes:

1. **SignPath Dashboard & GitHub App**
   - Install the SignPath GitHub App / GitHub Actions connector on `yerdnarthc/deskduck`.
   - Create project slug `deskduck`.
   - Create signing policy slug `release-signing` (assigned to the SignPath Foundation OSS certificate and approver `yerdnarthc`).
   - Configure the project's default artifact configuration for Authenticode PE signing of GitHub Actions `.exe`/`.zip` artifacts.
2. **GitHub Repository Settings**
   - Add repository variable **Settings -> Secrets and variables -> Actions -> Variables**:
     - `SIGNPATH_ORG_ID`: SignPath organization ID (GUID/slug).
   - Add repository secret **Settings -> Secrets and variables -> Actions -> Secrets**:
     - `SIGNPATH_API_TOKEN`: SignPath CI API token scoped to submit signing requests for `deskduck` / `release-signing`.
3. **Post-Approval Verification (Test Tag)**
   - Push a test prerelease tag (or trigger `workflow_dispatch`), approve the two SignPath signing requests (`DeskDuck.exe` first, then `DeskDuck-<version>-Setup.exe`), and verify the downloaded release assets on Windows:

```powershell
signtool verify /pa /v DeskDuck-<version>-portable.exe
signtool verify /pa /v DeskDuck-<version>-Setup.exe
Get-FileHash -Algorithm SHA256 DeskDuck-<version>-portable.exe, DeskDuck-<version>-Setup.exe
```

   - Confirm both binaries pass `signtool verify /pa /v` with the SignPath Foundation certificate and that their SHA-256 digests match `update-manifest.json`.
