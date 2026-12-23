# Phase 2: Device integration

## Architecture

- React and TypeScript call a narrow set of Tauri commands through `src/library.ts`.
- Rust discovery adapters build typed records and persist them in `elqyro.sqlite` under the operating-system app-data directory.
- The database stores discovered/custom library entries, favorites, selected game directories, UI preferences, Smart Mode configurations, and limited device configuration metadata.
- Launch commands accept a persisted library item ID, not an executable path or shell command from the frontend. The backend resolves the item, validates the canonical executable path, and starts the process directly.
- Tauri capabilities are limited to the main window, its minimize/maximize/close actions, and the native open dialog. No shell plugin or arbitrary command execution is exposed.

## Supported discovery

### Windows applications

- Reads installed-application metadata from the current-user and local-machine uninstall registry views.
- Checks verified `DisplayIcon` paths for executable launch targets.
- Enumerates Start Menu `.lnk` files. Shortcut targets are not resolved, so these entries are informational and cannot be launched.
- Application categories are conservative name-based classifications (creator tools and known launchers); other records remain general applications.
- Application icons are not extracted in this version.

### Games

- Steam library paths and app manifests are parsed from local Steam metadata. Existing install directories are verified; launch uses a verified executable when available or a numeric Steam app ID through a verified Steam executable.
- Windows Epic manifests are read when present; install directories and any relative executable are validated.
- Windows Riot product metadata is read when it matches the supported `product_install` shape. Other metadata layouts are reported as unsupported.
- Xbox/Microsoft Store package locations are not scanned.
- macOS game discovery currently supports Steam only. Epic and Riot discovery are not implemented there.
- Users can select a custom game directory. The scanner searches to depth three and returns up to 500 verified executable candidates. A selected folder may contain helper programs that are not games; review these entries before launching.
- Duplicate discovered entries are collapsed by kind and normalized executable/install path.

### macOS applications

- Scans `/Applications` and `~/Applications` for `.app` bundles and reads their `Info.plist`.
- A launch target is available only when `CFBundleExecutable` resolves to an executable inside the bundle.
- Users can add a custom `.app` bundle through the native picker.

## Launching and Smart Modes

- Launch actions resolve a library ID in SQLite and start a canonical executable. Steam launch arguments are fixed by the backend and use a validated numeric app ID.
- A reported process ID confirms that process creation succeeded; it does not confirm the app/game finished initializing.
- Six Smart Modes (Gaming, Streaming, Movie Night, Music, Recording, and Work to Play) persist selected library IDs. Gaming can include discovered games; modes can also include verified applications.
- A mode opens the selected processes sequentially and reports per-item failures. It does not change power plans, audio devices, network settings, recording settings, or other OS configuration.

## Persistence and privacy

- The SQLite database is local to the current OS user. Entries and selected paths can contain local application names and installation locations.
- Favorites, custom entries/directories, preferences, and mode selections persist across application restarts.
- Hostname is returned only to the frontend from the live system-information command; it is not stored in the library database.
- No remote account or authentication service is connected. The local workspace is not production authentication.
- No screen capture, keylogging, process injection, game-memory reading, or anti-cheat interaction is implemented.
- Logging is local. GPU telemetry uses a fixed `nvidia-smi` query with a two-second timeout; the frontend cannot provide command arguments.

## Device telemetry

- CPU, memory, OS, disk volumes, and network interface byte counters come from `sysinfo`.
- Windows GPU model/driver identification uses Windows display-device and driver registry interfaces.
- NVIDIA telemetry is populated only when the supported `nvidia-smi` executable and metrics are available. Other GPU metrics remain unavailable rather than being estimated.
- macOS GPU identification/telemetry is not implemented. Unsupported values are null or shown as unavailable.
- Network byte counters are cumulative since the OS reset them; they are not throughput measurements.
- The interface displays a `LIVE` badge only after a native system snapshot has succeeded. Browser preview always shows the desktop-only telemetry message.

## Not implemented

- Reliable game-session start/stop tracking, playtime, and last-played values.
- Xbox/Microsoft Store discovery, Start Menu shortcut target resolution, and application icon extraction.
- Epic/Riot game discovery on macOS and GPU identification/telemetry on macOS.
- User accounts, secure sign-in, cloud synchronization, screen recording, AI integrations, and OS-level Smart Mode actions.
- User-managed removal of custom game directories and complete local-data deletion controls.

## Development and verification

Run these commands from the repository root in PowerShell:

```powershell
npm install
npx tsc --noEmit
npm run test:frontend
npm run build
cargo +1.92.0 check --manifest-path src-tauri\Cargo.toml
cargo +1.92.0 fmt --manifest-path src-tauri\Cargo.toml -- --check
cargo +1.92.0 test --manifest-path src-tauri\Cargo.toml
cargo +1.92.0 clippy --manifest-path src-tauri\Cargo.toml --all-targets -- -D warnings
npm run tauri dev
```

On systems where Rust 1.92 is the active toolchain, `cargo` can replace `cargo +1.92.0`. For the browser-only preview, run `npm run dev`; local hardware and installed-library discovery are intentionally unavailable there.

Before treating telemetry as verified on a particular device, compare the displayed CPU, memory, disk, adapter, and driver values with Windows Task Manager/Settings or macOS System Information. Hardware sensor support varies by vendor and driver.
