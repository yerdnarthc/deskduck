# Code Signing Policy

Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

## Signed Artifacts & Build Integrity

The following Windows x64 release artifacts are eligible for code signing:

- `MuscDuck.exe` (installed application binary)
- `MuscDuck-<version>-portable.exe` (standalone portable binary)
- `MuscDuck-<version>-Setup.exe` (Windows Setup Wizard installer)

All signed artifacts are built exclusively from tagged commits via automated GitHub Actions workflows from the public, MIT-licensed [MuscDuck repository](https://github.com/yerdnarthc/muscduck). Each release publishes SHA-256 checksums for its artifacts in `update-manifest.json` so users can verify download integrity.

## Team Roles

| Role | GitHub Account | Responsibility |
| --- | --- | --- |
| Committer | `yerdnarthc` | Authors and merges code changes to the repository |
| Reviewer | `yerdnarthc` | Reviews changes and release readiness before tagging |
| Release Signing Approver | `yerdnarthc` | Approves SignPath signing requests for tagged releases |

Multi-factor authentication (MFA) is enforced on all GitHub and SignPath accounts with repository, release, or signing privileges.

## Privacy Policy

MuscDuck runs locally on Windows and transmits no personal data:

- **Zero telemetry:** MuscDuck collects no telemetry, analytics, user identifiers, usage metrics, or crash reports.
- **No external data transfer:** No audio data, process lists, or personal information ever leaves your machine.
- **Local configuration only:** Settings are stored locally in `%APPDATA%\MuscDuck\settings.json`.
- **Optional in-app update checks (enabled by default):**
  - When enabled, MuscDuck uses Windows' built-in WinHTTP stack to check GitHub Releases 15 seconds after startup and at most once every 24 hours (or on demand via **Help -> Check now**).
  - **Endpoints contacted:** `github.com` (direct `releases/latest/download/update-manifest.json` on stable builds, and release binary downloads when you click **Install Update**) and `api.github.com` (`/repos/yerdnarthc/muscduck/releases?per_page=5` with `If-None-Match` ETag caching on prerelease builds).
  - **Minimal request metadata:** Requests send only standard HTTPS headers with a `MuscDuck/<version>` `User-Agent` (no user identifiers, cookies, or analytics payloads).
  - **Integrity and trust verification:** Every downloaded update is verified against the release's exact SHA-256 digest in `update-manifest.json`, and against Windows Authenticode (`WinVerifyTrust`) whenever the running `MuscDuck.exe` is signed. Any checksum or signature failure deletes the temporary file immediately without executing it.
  - **100% offline opt-out:** Uncheck **Check for updates** in the **Help** tab or set `"CheckForUpdates": false` in `%APPDATA%\MuscDuck\settings.json`. When disabled, MuscDuck makes zero network requests.

## System Changes & Uninstallation

- **Install location:** The Windows Setup Wizard installs per-user by default under `%LocalAppData%\Programs\MuscDuck\` (no UAC elevation required), with an optional All Users install mode.
- **Startup integration:** If you enable "Start with Windows", MuscDuck registers a standard Windows Run entry under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (or `HKLM\Software\Microsoft\Windows\CurrentVersion\Run` for All Users).
- **Clean uninstallation:** MuscDuck can be uninstalled cleanly at any time via Windows **Installed apps** / **Add or remove programs**, removing installed binaries, shortcuts, and startup entries while preserving `%APPDATA%\MuscDuck\settings.json` unless you opt in to removing settings.

## Maintainer Activation Checklist

SignPath signing is pre-wired in `.github/workflows/release.yml` and remains cleanly skipped while `SIGNPATH_ORG_ID` is unset. Once SignPath Foundation approves the repository, signing activates automatically on the next `v*` tag or `workflow_dispatch` run with zero code changes:

1. **SignPath Dashboard & GitHub App**
   - Install the SignPath GitHub App / GitHub Actions connector on `yerdnarthc/muscduck`.
   - Create project slug `muscduck`.
   - Create signing policy slug `release-signing` (assigned to the SignPath Foundation OSS certificate and approver `yerdnarthc`).
   - Configure the project's default artifact configuration for Authenticode PE signing of GitHub Actions `.exe`/`.zip` artifacts.
2. **GitHub Repository Settings**
   - Add repository variable **Settings -> Secrets and variables -> Actions -> Variables**:
     - `SIGNPATH_ORG_ID`: SignPath organization ID (GUID/slug).
   - Add repository secret **Settings -> Secrets and variables -> Actions -> Secrets**:
     - `SIGNPATH_API_TOKEN`: SignPath CI API token scoped to submit signing requests for `muscduck` / `release-signing`.
3. **Post-Approval Verification (Test Tag)**
   - Push a test prerelease tag (or trigger `workflow_dispatch`), approve the two SignPath signing requests (`MuscDuck.exe` first, then `MuscDuck-<version>-Setup.exe`), and verify the downloaded release assets on Windows:

```powershell
signtool verify /pa /v MuscDuck-<version>-portable.exe
signtool verify /pa /v MuscDuck-<version>-Setup.exe
Get-FileHash -Algorithm SHA256 MuscDuck-<version>-portable.exe, MuscDuck-<version>-Setup.exe
```

   - Confirm both binaries pass `signtool verify /pa /v` with the SignPath Foundation certificate and that their SHA-256 digests match `update-manifest.json`.
