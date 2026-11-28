<div align="center">
  <img src="docs/assets/envori-logo.svg" alt="Envori Logo" width="96" height="96">
  <h1>Envori</h1>
  <p><strong>Safely pack, AES-256 encrypt, diff, and restore <code>.env</code> files across monorepos.</strong></p>
  <p>Native Rust &amp; Slint desktop utility for Windows, macOS, and Linux &mdash; 100% local <code>.env</code> processing, zero telemetry, built-in SHA-256 verified updates, and free under the MIT License.</p>

  <p>
    <a href="https://github.com/dimenshade-official/envori/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/dimenshade-official/envori/ci.yml?branch=main&label=CI" alt="CI Status"></a>
    <a href="https://github.com/dimenshade-official/envori/releases"><img src="https://img.shields.io/github/v/release/dimenshade-official/envori?include_prereleases&label=Release" alt="Latest Release"></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-emerald.svg" alt="MIT License"></a>
    <img src="https://img.shields.io/badge/Built%20with-Rust%20%2B%20Slint-indigo.svg" alt="Built with Rust and Slint">
    <img src="https://img.shields.io/badge/Encryption-AES--256%20AE--2-blue.svg" alt="AES-256 Encryption">
  </p>

  <p>
    <a href="https://dimenshade-official.github.io/envori/">Product Website</a> &middot;
    <a href="#downloads">Downloads</a> &middot;
    <a href="#features">Features</a> &middot;
    <a href="#security-architecture">Security</a> &middot;
    <a href="#build-from-source">Build from Source</a>
  </p>
</div>

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/03_pack_dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/05_pack_light.png">
  <img src="docs/assets/03_pack_dark.png" alt="Envori Desktop Application — Smart Pack, Masked Quick Peek, and AES-256 Passphrase" width="1040">
</picture>

---

## Overview

Moving `.env` configurations between workstations, monorepo branches, or fresh OS installs is error-prone: nested microservices store dozens of variants (`.env`, `.env.local`, `.dev.env`, `.env.uat`, `.env.production`) that are intentionally excluded from Git.

**Envori** solves this safely on your own hardware without touching any remote server:

- Recursively discovers `.env*` files while skipping dependency and build folders (`node_modules`, `.git`, `target`, `dist`, `build`, `.venv`, `.envori-backups`).
- Shows a **Secret-Masked Quick Peek** before archiving.
- Optionally encrypts the entire `.zip` (including `env_manifest.json` and `README_ENV_PATHS.txt`) with standard **WinZip AE-2 AES-256** encryption.
- Displays exact **character-level key/value diffs** against existing files before restoring, and creates an automatic `.envori-backups/` **rollback snapshot zip** before overwriting.

> **100% Free Open Source:** Previously envisioned "Pro" security features — AES-256 archive encryption, automatic pre-overwrite backup snapshots, real-time filesystem sync, and multi-OS native installers — are unlocked free for everyone under the MIT License.

---

## Screenshots

| Workflow | Preview |
| --- | --- |
| **AES-256 Archive Unlock**<br>Inline passphrase unlock prompt before reading diffs or touching files on disk. | <img src="docs/assets/13_restore_locked_dark.png" alt="AES-256 Encrypted Archive Unlock" width="460"> |
| **Character-Level Value Diff & Auto-Backup**<br>See exact changed substrings (`- now` vs `+ zip`), mask secrets by default, and keep auto-backups enabled. | <img src="docs/assets/11_restore_diff_visible_dark.png" alt="Character Diff Preview" width="460"> |
| **Package Created & File Drop Clipboard**<br>Copy the generated directory tree, copy path, or copy the `.zip` archive itself as an OS file object. | <img src="docs/assets/04_success_dark.png" alt="Package Created with AES-256 badge" width="460"> |
| **Bilingual EN / TH & Tools Popover**<br>Switch System/Light/Dark themes, English/Thai UI, and OS notifications without leaving the workspace. | <img src="docs/assets/12_pack_thai_dark.png" alt="Thai Localization and Tools Menu" width="460"> |

---

<h2 id="features">Features</h2>

### Smart Collect & Filter (Pack)
- **Dropdown Variant & Repo Filters:** Designed for monorepos with dozens or hundreds of nested folders, complete with live folder search inside the Repo dropdown.
- **Safe Key-Only Search (`Ctrl+F` / `Cmd+F`):** Search matches file paths, folder names, and `.env` variable **key names** (e.g. `STRIPE`, `DATABASE_URL`) without ever indexing or exposing raw secret values.
- **Keyboard-First Workflow:** Navigate rows with `Up` / `Down` / `PageUp` / `PageDown` / `Home` / `End`, toggle selection with `Space` / `Enter`, and focus search immediately with `Ctrl+F` (`Cmd+F` on macOS).
- **OS Drag & Drop + File Drop Clipboard:** Drop any folder or `.zip` onto the window; after packing, copy the actual `.zip` file to the OS clipboard (`CF_HDROP` on Windows, `POSIX file` Pasteboard on macOS, `text/uri-list` on Linux) ready for `Ctrl+V` / `Cmd+V`.

### AES-256 Encrypted Archives (Included Free)
- **Pack With Passphrase:** Enter an optional passphrase in the Pack footer to encrypt every `.env`, `README_ENV_PATHS.txt`, and `env_manifest.json` using **WinZip AE-2 AES-256** (PBKDF2 + HMAC-SHA1).
- **Standard Format:** Compatible with standard tools (`7-Zip`, modern unzippers) and seamlessly unlocked inside Envori Restore.
- **Atomic Validation:** Wrong passphrases never partially extract or modify any file on disk.

### Safe Restore, Value Diffs & Auto-Backup
- **New vs Existing Conflict Badges:** Instantly filter between `All`, `New`, `Exists`, or `None`.
- **Character-Level Value Diff:** Highlights changed columns (`- now` / `+ zip`), added keys, and removed keys. Secrets remain masked as character lengths unless explicitly toggled to **Visible**.
- **Auto-Backup Before Overwrite:** When `Overwrite existing` and `Auto-backup` are active, existing `.env` files are archived into `<target>/.envori-backups/envori-backup-YYYYMMDD-HHMMSS.zip` before replacement.
- **Zip Traversal Protection:** Blocks `..`, rooted paths, and unsafe prefixes before reading or writing.

### Real-Time Sync, Bilingual UI & Compatibility
- **Native OS File Watchers:** Uses `ReadDirectoryChangesW` (Windows), `FSEvents` (macOS), and `inotify` (Linux) with metadata fingerprinting so edited, deleted, or newly created `.env` files update live.
- **One-Click In-App Self-Update:** Checks GitHub Releases asynchronously, verifies the downloaded package against `SHA256SUMS.txt`, swaps the executable or `.app` bundle cleanly, and restarts without re-downloading an installer.
- **Bilingual EN / TH UI:** English default with instant switching to Thai (`Kanit`, `Noto Sans Thai`, and `JetBrains Mono` fonts bundled directly in the binary).
- **Zero-GPU Server Support (`--software`):** Works smoothly inside VMs, headless sessions, and Windows Server environments lacking hardware OpenGL/DX12 drivers.

---

<h2 id="downloads">Downloads</h2>

Pre-built binaries and native installers are compiled cleanly via GitHub Actions on official Windows, macOS, and Linux runners. Download from [GitHub Releases](https://github.com/dimenshade-official/envori/releases/latest):

| Platform | Artifacts | Architecture | Signing / Provenance |
| --- | --- | --- | --- |
| **Windows** | `Envori-Setup-windows-x86_64.exe` (Inno Setup)<br>`Envori-windows-x86_64-portable.zip` | x86_64 (Windows 10/11 & Server) | SHA-256 + GitHub Sigstore Build Provenance |
| **macOS** | `Envori-macos-universal.dmg`<br>`Envori-macos-universal.zip` | Universal (`arm64` Apple Silicon + `x86_64` Intel) | Ad-hoc `codesign -s -` + SHA-256 + GitHub Sigstore Provenance |
| **Linux** | `envori_<ver>_amd64.deb`<br>`Envori-linux-x86_64.tar.gz` | x86_64 (Wayland & X11) | SHA-256 + GitHub Sigstore Build Provenance |

### Verifying Free Signed Builds & Opening on macOS / Windows

Because Envori is a free open-source release distributed without paid commercial certificates (no paid Apple Developer ID or paid Authenticode OV/EV certificate):

1. **Verify Cryptographic Provenance & SHA-256:**
   ```bash
   # Verify GitHub Sigstore Build Provenance attestation
   gh attestation verify Envori-macos-universal.dmg --owner dimenshade-official

   # Or verify checksums directly
   sha256sum -c SHA256SUMS.txt --ignore-missing
   ```
2. **macOS First Launch (Ad-Hoc Signed Universal App):**
   Drag `Envori.app` to `Applications`. If macOS Gatekeeper prevents opening an unsigned/ad-hoc binary downloaded from a browser, inspect provenance above and run:
   ```bash
   xattr -cr /Applications/Envori.app
   ```
   *(Or right-click `Envori.app` -> **Open** / System Settings -> **Privacy & Security -> Open Anyway**.)*
3. **Windows SmartScreen:**
   If SmartScreen displays `"Windows protected your PC"` on new releases before reputation builds up, click **More info -> Run anyway** after verifying provenance (`gh attestation verify`). Maintainers can also enroll the public OSS repository with [SignPath Foundation](https://signpath.org/projects/) for free open-source Windows code signing.
4. **Windows Server / Legacy GPU fallback:**
   ```powershell
   envori.exe --software
   ```

---

<h2 id="security-architecture">Security Architecture</h2>

### How Secret Masking Works
When **Masked** mode is enabled (default), Envori classifies variables heuristically without network calls:
- **Never masked:** Comments (`# ...`), empty lines, boolean/numeric literals (`true`, `3000`), explicitly benign keys (`NODE_ENV`, `APP_ENV`, `PORT`, `HOST`, `REGION`, `LOG_LEVEL`, `TZ`), non-secret public prefixes (`NEXT_PUBLIC_*`, `VITE_*`, `PUBLIC_*`).
- **Always masked (`••••••••••••`):** Sensitive key patterns (`*SECRET*`, `*TOKEN*`, `*PASSWORD*`, `*PASS*`, `*KEY*`, `*AUTH*`, `*CREDENTIAL*`, `*PRIVATE*`, `*DSN*`, `*WEBHOOK*`, `*COOKIE*`, `*JWT*`, `*DATABASE_URL*`), connection strings with embedded credentials (`://user:pass@`), known token prefixes (`sk_live_`, `ghp_`, `glpat-`, `AKIA`, `AIza`, `eyJ` JWTs), PEM headers, and high-entropy long literals.

### Automated Security Gates
- Static Rust memory safety (`#![forbid(unsafe_code)]` outside isolated Win32 FFI clipboard calls in `src/platform.rs`).
- Verified against known CVEs (`cargo-audit`), dependency license policies (`cargo-deny`), vulnerability scanning (`Trivy`), and accidental secret commits (`Gitleaks`).

---

<h2 id="build-from-source">Build from Source & Local CI</h2>

### Prerequisites
- **Rust** (stable toolchain with `rustfmt` and `clippy`)
- **Linux additional packages** (Wayland/XKB/Fontconfig):
  ```bash
  sudo apt-get update && sudo apt-get install -y \
    pkg-config libssl-dev libxkbcommon-dev libwayland-dev libfontconfig1-dev
  ```

### Build & Run
```bash
# Run test suite
cargo test --locked

# Build optimized native binary
cargo build --release --locked

# Launch
./target/release/envori
```

### Local Docker CI Gate (Windows PowerShell + Docker Desktop)
Reproduces the full Linux CI, dependency audit, Trivy scan, and Gitleaks check locally:
```powershell
.\run-ci.ps1
```

---

## Project Layout

```text
envori/
├── src/
│   ├── core.rs          # Env scanner, safe key search, heuristics, AES-256 pack/restore, backup & diffs
│   ├── platform.rs      # Windows/macOS/Linux clipboard (text + file drop), Reveal in Explorer/Finder, OS toast
│   ├── updater.rs       # In-app GitHub Releases updater with SHA-256 verification and atomic swap
│   ├── lib.rs           # Library exports & Slint include_modules!
│   └── main.rs          # App state, notify real-time FS watcher, drag & drop, UI & update callbacks
├── ui/
│   ├── app.slint        # Main multi-screen desktop UI + Tools popover + inline AES-256 unlock
│   ├── components.slint # Design tokens, I18n (EN/TH + macOS/Linux labels), keyboard nav list, EnvInput
│   ├── envori-logo.svg  # Application vector brand icon
│   └── fonts/           # Embedded Kanit, Noto Sans Thai, JetBrains Mono
├── packaging/
│   ├── windows/         # Inno Setup installer script (envori.iss)
│   ├── macos/           # Bundle Info.plist for universal .app/.dmg
│   ├── linux/           # Freedesktop .desktop entry
│   └── icons/           # 1024px/512px/256px PNG & multi-res .ico embedded via winresource & bundles
├── docs/                # GitHub Pages landing site (TablePlus + Envdrop inspired)
├── .github/workflows/   # ci.yml (Win/macOS/Linux + Security) & release.yml (Installers + Attestations)
└── docker-compose.yml   # Local reproducible CI + Trivy + Gitleaks containers
```

---

## License & Attribution

- Created and maintained by **Voraprot Seesod** ([@dimenshade-official](https://github.com/dimenshade-official)).
- Released under the [MIT License](LICENSE).
- Built with **Rust** and the **[Slint](https://slint.dev)** UI framework (distributed under the Slint Royalty-Free license).
