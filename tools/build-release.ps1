param(
  [switch]$Unsigned
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root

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

  $venvPy = Join-Path $root ".venv\Scripts\python.exe"
  $venvPyInstaller = Join-Path $root ".venv\Scripts\pyinstaller.exe"
  if (Test-Path $venvPy) {
    $python = $venvPy
    $pyinstaller = $venvPyInstaller
  } else {
    $python = (Get-Command python).Source
    $pyinstaller = (Get-Command pyinstaller -ErrorAction SilentlyContinue).Source
  }

  if (-not $pyinstaller -or -not (Test-Path $pyinstaller)) {
    Write-Host "Installing PyInstaller..."
    & $python -m pip install pyinstaller
    if ($LASTEXITCODE -ne 0) { throw "pip install pyinstaller failed" }
    $pyinstaller = if (Test-Path $venvPyInstaller) { $venvPyInstaller } else { (Get-Command pyinstaller).Source }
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
    $tauriArgs += @("--config", '{"bundle":{"createUpdaterArtifacts":false}}')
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
  Pop-Location
}
