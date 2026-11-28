# Local Docker CI Pipeline for Envori (replaces Jenkins)
$ErrorActionPreference = "Stop"

Write-Host "`n[Pipeline] 1. Running Rust Quality & Security Gates (fmt, clippy, test, audit, deny)..." -ForegroundColor Cyan
docker compose run --rm rust-ci

Write-Host "`n[Pipeline] 2. Running Trivy Filesystem & Dependency Scan..." -ForegroundColor Cyan
docker compose run --rm trivy

Write-Host "`n[Pipeline] 3. Running Gitleaks Secret Scan..." -ForegroundColor Cyan
docker compose run --rm gitleaks

Write-Host "`n[Pipeline] All local CI checks PASSED!" -ForegroundColor Green
