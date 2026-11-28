# Local Docker CI Pipeline for Envori
$ErrorActionPreference = "Stop"

function Invoke-Stage($Name, $Service) {
    Write-Host "`n[Pipeline] $Name..." -ForegroundColor Cyan
    docker compose run --rm $Service
    if ($LASTEXITCODE -ne 0) {
        throw "Stage '$Name' ($Service) failed with exit code $LASTEXITCODE."
    }
}

Invoke-Stage "1. Running Rust Quality & Security Gates (fmt, clippy, test, audit, deny)" "rust-ci"
Invoke-Stage "2. Running Trivy Filesystem & Dependency Scan" "trivy"
Invoke-Stage "3. Running Gitleaks Secret Scan" "gitleaks"

Write-Host "`n[Pipeline] All local CI checks PASSED!" -ForegroundColor Green
