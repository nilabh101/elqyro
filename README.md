# ELQYRO

ELQYRO is a Windows-first native desktop foundation for an entertainment operating system. The existing React interface is served by Vite and packaged with Tauri 2. Hardware, process, and library information are read locally by Rust; browser preview never substitutes sample device, application, or game data.

## Requirements

- Node.js 20.19+ (or 22.12+) and npm
- Rust 1.92+ with the Windows MSVC target and a C++ build toolchain on Windows
- WebView2 Runtime on Windows
- Xcode command-line tools on macOS

## Setup and run

```powershell
npm install
npm run tauri dev
```

Tauri uses the Vite development server at `http://localhost:8443/`. To run only the browser preview:

```powershell
npm run dev
```

The browser preview intentionally shows “Open the ELQYRO desktop application to access device telemetry.”

## Build and verification

```powershell
npm run build
npx tsc --noEmit
npm run test:frontend
cargo +1.92.0 check --manifest-path src-tauri\Cargo.toml
cargo +1.92.0 fmt --manifest-path src-tauri\Cargo.toml -- --check
cargo +1.92.0 test --manifest-path src-tauri\Cargo.toml
cargo +1.92.0 clippy --manifest-path src-tauri\Cargo.toml --all-targets -- -D warnings
npm run tauri build
```

`cargo +1.92.0` may be replaced by `cargo` when the active Rust toolchain is 1.92 or newer and has the platform standard library installed. On macOS, use `src-tauri/Cargo.toml` as the manifest path.

## Device information and limitations

The desktop app exposes `get_system_snapshot`, `get_platform_info`, and `get_gpu_information` through typed Tauri commands. CPU, memory, OS, disk, and network interface counters come from the operating system via `sysinfo`. Windows GPU identification uses the display adapter API and driver registry; NVIDIA live metrics use a fixed `nvidia-smi` query with a two-second timeout. Unsupported values are returned as `null` or an explicit unavailable reason. Network counters are cumulative bytes, not transfer speeds.

Installed applications, supported games, favorites, selected game folders, user preferences, Smart Mode launch-group configurations, game sessions, and sampled performance history are stored in a local SQLite database. Launches are restricted to verified library item IDs and executable paths; a successful result means the OS started a process, not that the application finished loading. Smart Modes only launch selected verified apps/games and do not change operating-system settings.

The Game Performance view samples CPU, RAM, GPU values where supported, storage, and network throughput; detects known game processes; tracks observed sessions; and displays measured, informational insights. See [Phase 3 live gaming intelligence](docs/PHASE-3-LIVE-GAMING-INTELLIGENCE.md) for session semantics, supported metrics, retention, and limitations.

Stream Studio connects to a running OBS Studio WebSocket v5 server for real stream, recording, scene, source, and OBS audio controls. Configure OBS and review connection/security limitations in [Phase 4 Stream Studio](docs/PHASE-4-STREAM-STUDIO.md).

Game detection matches accessible process executable paths to discovered game executables or installation directories. It does not inspect protected processes or game memory; launchers alone are not considered games, and install-directory matching can include helper executables. Session start uses OS process start time where available, otherwise first observation. Multiple matching processes for one game are grouped into one session. Normal exit time is only known within the polling interval. When the app restarts, a still-identifiable process can recover its active session; a missing process closes at its last observed time so unobserved downtime is not counted. If a process remains visible but its executable path is inaccessible, a matching process ID and start time prevent a false session exit.

Windows Start Menu shortcuts are listed without resolving their targets; custom game folders can include non-game helper executables. Xbox/Microsoft Store discovery, macOS Epic/Riot discovery, FPS/frame-time telemetry, shared GPU-memory measurement, GPU telemetry outside the supported NVIDIA path, OS-level notifications, screen recording, account authentication, AI, and system-setting automation are not implemented. In-app event notices are controlled by the existing Notifications preference. See [Phase 1 device intelligence](docs/PHASE-1-DEVICE-INTELLIGENCE.md) and [Phase 2 device integration](docs/PHASE-2-DEVICE-INTEGRATION.md) for earlier-phase support.

Tauri capabilities are limited to the main window, specific window controls, the file/directory picker, and Tauri core defaults. No shell plugin, arbitrary command API, credentials, or local machine identifiers are embedded in the frontend.
