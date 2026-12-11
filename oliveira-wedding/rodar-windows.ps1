# Execute no PowerShell, dentro da pasta oliveira-wedding
$ErrorActionPreference = "Stop"
foreach ($c in "git","node","cargo") { if (-not (Get-Command $c -ErrorAction SilentlyContinue)) { Write-Host "Falta instalar: $c"; exit 1 } }
Push-Location ui; npm install; Pop-Location
cargo install tauri-cli --version "^2" --locked
Push-Location src-tauri
cargo tauri dev
Pop-Location
