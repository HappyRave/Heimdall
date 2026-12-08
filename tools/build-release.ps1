param(
  [switch]$Unsigned
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
# Restored at the end: the script runs in the caller's session.
$callerKey = $env:TAURI_SIGNING_PRIVATE_KEY

try {
  $pkgVersion = (Get-Content -Raw "package.json" | ConvertFrom-Json).version
  $tauriVersion = (Get-Content -Raw "src-tauri/tauri.conf.json" | ConvertFrom-Json).version
  $cargoText = Get-Content -Raw "src-tauri/Cargo.toml"
  if ($cargoText -match '(?m)^version\s*=\s*"([^"]+)"') {
    $cargoVersion = $matches[1]
  } else {
    throw "Could not read version from src-tauri/Cargo.toml"
  }

  if ($pkgVersion -ne $tauriVersion -or $pkgVersion -ne $cargoVersion) {
    throw "Version mismatch: package.json=$pkgVersion, tauri.conf.json=$tauriVersion, Cargo.toml=$cargoVersion"
  }
  Write-Host "Building Heimdall v$pkgVersion..."

  # PyInstaller is pinned in sidecar/requirements.txt, installed into the project's .venv.
  $pyinstaller = Join-Path $root ".venv\Scripts\pyinstaller.exe"
  if (-not (Test-Path $pyinstaller)) {
    throw "Missing $pyinstaller (run: .\.venv\Scripts\pip install -r sidecar\requirements.txt)"
  }

  if (Test-Path "sidecar/build") { Remove-Item -Recurse -Force "sidecar/build" }
  if (Test-Path "sidecar/dist") { Remove-Item -Recurse -Force "sidecar/dist" }

  Push-Location "sidecar"
  try {
    & $pyinstaller --noconfirm --clean polestar-sidecar.spec
    if ($LASTEXITCODE -ne 0) { throw "PyInstaller build failed" }
  } finally {
    Pop-Location
  }

  $sidecarExe = Join-Path $root "sidecar\dist\polestar-sidecar\polestar-sidecar.exe"
  if (-not (Test-Path $sidecarExe)) {
    throw "Missing frozen sidecar at $sidecarExe"
  }

  $staleSidecar = Join-Path $root "src-tauri\target\release\sidecar"
  if (Test-Path $staleSidecar) {
    Remove-Item -Recurse -Force $staleSidecar
  }

  $tauriArgs = @("tauri", "build", "--config", "src-tauri/tauri.release.conf.json")
  if ($Unsigned) {
    # A file, not inline JSON: Windows PowerShell strips the quotes from it on the way to pnpm.
    $tauriArgs += @("--config", "src-tauri/tauri.unsigned.conf.json")
  } elseif (-not $env:TAURI_SIGNING_PRIVATE_KEY) {
    $defaultKey = Join-Path $env:USERPROFILE ".tauri\heimdall.key"
    if (Test-Path $defaultKey) {
      $env:TAURI_SIGNING_PRIVATE_KEY = $defaultKey
    } else {
      throw "TAURI_SIGNING_PRIVATE_KEY is not set and $defaultKey was not found (pass -Unsigned to build without signing)"
    }
  }

  & pnpm @tauriArgs
  if ($LASTEXITCODE -ne 0) { throw "tauri build failed" }
} finally {
  $env:TAURI_SIGNING_PRIVATE_KEY = $callerKey
  Pop-Location
}
