<div align="center">
  <img src="design/icon.svg" width="84" alt="Heimdall">
  <h1>Heimdall</h1>
  <p>A Windows system-tray companion for the Polestar 2.</p>
  <p>
    <a href="https://happyrave.github.io/Heimdall/">Website &amp; live demo</a> ·
    <a href="https://github.com/HappyRave/Heimdall/releases/latest">Latest release</a> ·
    <a href="CHANGELOG.md">Changelog</a> ·
    <a href="https://github.com/HappyRave/Heimdall/issues">Issues</a>
  </p>
</div>

<p align="center">
  <img src="docs/screenshots/car.png" width="200" alt="Car view">
  <img src="docs/screenshots/map.png" width="200" alt="Map view">
  <img src="docs/screenshots/history.png" width="200" alt="History view">
  <img src="docs/screenshots/sensors.png" width="200" alt="Sensors view">
</p>

## Features

- **System-tray ring & quick actions** — Live state-of-charge arc around the tray icon (`normal`, `charging`, `low`, `offline`) that adapts automatically to light and dark Windows taskbars, with hover summary and a right-click menu for climate, lock, flash, refresh, and updates.
- **Car view** — Battery percentage, range, charging status/power/ETA, climate preconditioning with per-seat and steering-wheel heat presets, recurring climate timers, lock/unlock, flash lights, and close windows.
- **Interactive vector map** — Car position and heading rendered locally from cached [OpenFreeMap](https://openfreemap.org/) vector tiles (`© OpenMapTiles · Data from OpenStreetMap`) with one-click Google Maps handoff and light flash.
- **History** — Local SQLite logging of 7-day energy consumption, AC/DC charging sessions with peak power, trips with kWh/100 km, outside temperature and a weather icon, monthly kWh and km totals, and optional electricity cost estimates.
- **Sensors & health** — Charge limit, amp limit, and charge timer controls; 24h / 7d outside temperature chart and cabin temperature; doors, windows, hood, tailgate, and charge lid state; tyre pressures, fluid & light checks, 12V battery health, service countdown, odometer, and car software version.
- **Windows notifications** — Per-alert toggles for charge complete, charge stopped, car left unlocked or open, vehicle health warnings, climate ready, and app updates.
- **Signed auto-updates** — In-app update checks and installation via GitHub Releases from the popup banner, tray menu, and **Settings → About**.

## Installation

Download `Heimdall_<version>_x64-setup.exe` from [Releases](https://github.com/HappyRave/Heimdall/releases/latest) (Windows 10/11, 64-bit). The NSIS installer writes per-user under `%LOCALAPPDATA%` without requiring administrator rights.

> **SmartScreen note:** The Windows installer is not Authenticode-signed, so Windows SmartScreen may warn on first run (**More info → Run anyway**). In-app updates are Ed25519-signed and verified against the embedded public key before installation.

## Privacy & storage

- Connects directly to Polestar's API via [`unofficial-polestar-api`](https://github.com/pypolestar/polestar_api) — no intermediary server or telemetry.
- Trip weather comes from [Open-Meteo](https://open-meteo.com/) (no account or key). Only each trip's start spot, rounded to 0.1° (about 10 km), is sent. Turn it off under **Settings → Energy → Trip weather**.
- Polestar ID credentials and refresh tokens are stored in Windows Credential Manager (`Heimdall`).
- Settings (`settings.json`), charging/temperature/trip-weather history (`history.sqlite`), and cached map tiles stay locally under the user AppData directory (`dev.max.heimdall`).
- Logs stay there too, at most 2 MB, with the car's position and VIN left out. Open them under **Settings → About → Open logs**.

## Architecture

- **Frontend** — Svelte 5 / SvelteKit static bundle (`src/`).
- **Host** — Tauri v2 / Rust tray lifecycle, SQLite history store, OpenFreeMap vector tile cache, Windows notifications, and updater (`src-tauri/`).
- **Car sidecar** — Python service wrapping `unofficial-polestar-api` over JSON lines, frozen with PyInstaller `--onedir` (`sidecar/`).

## Development

### Prerequisites

- Windows 10 or 11 (64-bit)
- Node.js 22+ and `pnpm`
- Rust (stable toolchain)
- Python 3.12+ (developed on 3.14)

### Setup

```powershell
pnpm install
python -m venv .venv
.\.venv\Scripts\pip install -r sidecar\requirements.txt
```

The requirements pin PyInstaller too, which the release build uses from `.venv`.

### Run & test

```powershell
pnpm tauri dev
```

```powershell
pnpm check
pnpm test
cargo test --manifest-path src-tauri/Cargo.toml
.\.venv\Scripts\pytest sidecar
```

The Rust tests drive a stand-in sidecar script, so they need `python` on `PATH`. `pnpm coverage` reports the frontend's test coverage.

### Local release build

```powershell
.\tools\build-release.ps1 -Unsigned
```

Omit `-Unsigned` to sign updater artifacts with `TAURI_SIGNING_PRIVATE_KEY` (defaults to `$env:USERPROFILE\.tauri\heimdall.key`).

### Website

The project site lives in `site/` (plain HTML, CSS and JS). Its popups are the real Svelte app, built with `pnpm build:demo` into `site/demo/`: that build swaps `src/lib/api.ts` and the Tauri event API for a pretend car (`src/lib/demo/`) and fetches map tiles straight from OpenFreeMap. It also copies `CHANGELOG.md` next to the site, where `changelog.html` renders it. To preview it locally:

```powershell
pnpm build:demo
python -m http.server 8766 --directory site
```

The `Site` workflow (`.github/workflows/pages.yml`) builds and deploys it to GitHub Pages on every push to `main` that touches the site, the app or `CHANGELOG.md`.

## Disclaimer & License

Unofficial community project — not affiliated with or endorsed by Polestar. Map data © [OpenStreetMap](https://www.openstreetmap.org/copyright) contributors via OpenFreeMap / OpenMapTiles.

Released under the MIT License.
