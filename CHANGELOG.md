# Changelog

What changed in each version of Heimdall. Install the latest from [Releases](https://github.com/HappyRave/Heimdall/releases/latest), or let the app update itself.

## v0.4.2 · 2026-12-27

### Added

- **Estimated charges** on the History tab: a charge Heimdall didn't see, for example while your PC was off, now shows as a dashed row and counts in the month's energy and cost.
- **Open logs** under Settings → About: Heimdall now keeps a small log of what went wrong, on your PC only and without the car's position or VIN.

### Changed

- Sensors shows the charge limit once, on its slider.

### Fixed

- Longer trips were missing much of their energy and started too late. Past trips and the month's average are corrected too.
- The map no longer leaves out strips of water and buildings.
- The number on the tallest bar of the energy chart is no longer cut off.

## v0.4.1 · 2026-12-08

### Fixed

- When Polestar's servers are slow or down, the popup says so in plain words instead of showing a raw server error.

## v0.4.0 · 2026-12-08

### Changed

- When Polestar stops accepting your saved password, Heimdall signs you out with a notification, instead of failing every refresh.
- The battery temperature cell only shows on cars that report it.
- Trip weather loads all trips at once, so History fills in faster.
- Buttons, toggles and sliders have labels and states for screen readers.

### Fixed

- The tray icon follows the taskbar when you switch only the Windows mode (taskbar) between light and dark.
- A rare freeze when the tray menu updated.
- Settings could be lost if the PC shut down while saving them.
- Switching tabs quickly could open the wrong one, and a slow timer read could undo a change you just made.
- The sign-in error line lost its colour.

## v0.3.2 · 2026-12-07

### Fixed

- The gap below the tabs stays put when you scroll History or Sensors.

## v0.3.1 · 2026-11-30

### Fixed

- Folding the Climate tile's rear seats and timer away no longer jumps at the end.

## v0.3.0 · 2026-11-30

### Added

- **Trips** on the History tab: your last 10 drives with distance, energy, kWh/100 km and outside temperature, a bar comparing each drive with the month's average, and the km driven and average use this month. A drive shows up once the car has parked, and is only as precise as the auto refresh.
- **Trip weather**: a small icon next to each trip's temperature shows the weather where and when it started, from Open-Meteo. Only the start spot, rounded to about 10 km, leaves your PC. Turn it off under Settings → Energy.

## v0.2.1 · 2026-11-29

### Fixed

- Opening Heimdall from the Start menu could freeze the app before the popup appeared.

## v0.2.0 · 2026-11-29

### Added

- **Appearance** settings: **Theme** (System, Light, Dark), **Transparency** (see-through blur, or solid) and **Tray icon** (Ring, Heimdall, Polestar), each with a live preview.
- **Check automatically** for updates can be turned off under Settings → About, which now shows when it last checked.

### Changed

- Starting Heimdall yourself, from the Start menu or a shortcut, opens the popup straight away. Starting with Windows still goes quietly to the tray.
- The map on the Car tab fills the space down to the footer.
- A new refresh icon: two matching sync arrows.
- Auto refresh's *Never* is now called *Manual*.

## v0.1.0 · 2026-11-28

The first release.

### Added

- A Windows installer that sets Heimdall up for your user only, with no administrator rights needed.
- **Signed auto-updates** from GitHub Releases: Heimdall checks for new versions, shows a banner in the popup and an item in the tray menu, and verifies each update's signature before installing it.
- The Heimdall app icon.

### Changed

- The same spacing, margins and control sizes on every tab.

## Prerelease · 2026-11-27 to 28

Heimdall was built and tested on a real Polestar 2 before the first release.

### Added

- **Tray ring**: your charge as a ring around the tray icon, gold with a bolt while charging, red when low and dashed when the car sleeps. Hover it for a summary, right-click it for quick actions.
- **Car** tab: charge, range and charging status, climate with seat and steering-wheel heat, climate timers, lock, flash lights, close windows, and where the car is parked.
- **Map** tab: the car's spot and heading on a map drawn on your PC from OpenFreeMap tiles, with drag, zoom, street names and a Google Maps link.
- **History** tab: energy used each day, charging sessions with peak power and cost, and this month's totals, all kept on your PC.
- **Sensors** tab: charge limit, amp limit and charge timer, a temperature graph, doors and windows, tyre pressures, fluids, lights, the 12V battery, the next service and the odometer.
- **Notifications**: charging finished or stopped early, car left unlocked or open, car health warnings, and climate on.
- Sign-in with your Polestar ID, kept in Windows Credential Manager.
- Smooth animations when the popup opens, tabs switch and numbers refresh.
