# Envori

**Pack & restore `.env` files across multi-repo projects — with zero path guesswork.**

Envori is a fast, lightweight native desktop application built with **Rust + Slint** that collects `.env` files (`.env`, `.env.*`, `*.env`) from nested repositories into a self-documenting `.zip` archive, and restores them back into their exact relative locations.

## Highlights

- **Ultra-Lightweight Native Binary:** Single ~13 MB executable, fast cold start, low RAM usage, no WebView/browser overhead.
- **Windows Server Ready:** Built-in CPU software rendering support (`--software` or `SLINT_BACKEND=winit-software`) for headless VMs and RDP sessions without a GPU.
- **OS Drag & Drop:** Drop any project folder to Pack, or drop any `.zip` to Restore automatically.
- **Self-Documenting Archives:** Every `.zip` includes `README_ENV_PATHS.txt` (visual directory tree + exact path list) and `env_manifest.json` so recipients never have to ask where files belong.
- **Safe Previews:** Syntax-colored **Quick Peek** masks secret values by default, and **Key Diff Preview** compares incoming vs. existing keys without exposing secret values before overwriting.
- **Instant Share:** Copy the `.zip` file directly to the Windows clipboard (`Ctrl+V` into Slack, Teams, Line, or Discord).
- **Accessible & Adaptive:** Automatic Windows Dark/Light theme detection (`System / Light / Dark`) and AccessKit accessibility support.

## Quick Start

```powershell
# Run tests and strict lints
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Build release executable
cargo build --release

# Launch (GPU/standard)
.\target\release\envori.exe

# Launch on Windows Server without GPU
.\target\release\envori.exe --software

# Open a folder or .zip directly
.\target\release\envori.exe "C:\path\to\project"
```

## Local Docker CI & Security Pipeline

Envori includes a full local Docker CI pipeline (fmt, clippy, tests, `cargo-audit`, `cargo-deny`, Trivy, Gitleaks, and optional SonarQube):

```powershell
.\run-ci.ps1
```

To also run SonarQube locally:

```powershell
docker compose --profile sonar up
```

## License

MIT — see [LICENSE](LICENSE).
