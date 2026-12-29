# Format, lint, layer rule and tests. Exit code 0 when everything passes.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

function Invoke-Step($name, [string[]]$arguments) {
    Write-Host "== $name"
    & cargo @arguments
    if ($LASTEXITCODE -ne 0) { Write-Host "FAILED: $name" -ForegroundColor Red; exit 1 }
}

Invoke-Step 'Format' @('fmt')
Invoke-Step 'Lint' @('clippy', '--all-targets', '--', '-D', 'warnings')

Write-Host '== Layer rule: core must not use egui'
if (Test-Path src/core) {
    $violations = Get-ChildItem src/core -Filter *.rs | Select-String -Pattern '\b(egui|eframe)\b'
    if ($violations) { $violations; Write-Host 'FAILED: egui used in src/core' -ForegroundColor Red; exit 1 }
}

Invoke-Step 'Test' @('test', '--test', 'suite')
Write-Host 'ALL GOOD' -ForegroundColor Green
