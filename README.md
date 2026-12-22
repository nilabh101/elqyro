# ELQYRO

ELQYRO is a Windows-first native desktop foundation for an entertainment operating system. The existing React interface is served by Vite and packaged with Tauri 2. Device information is read locally by Rust; browser preview never substitutes sample hardware values.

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

Vite runs on `http://127.0.0.1:8443` for the Tauri development app. To run only the browser preview:

```powershell
npm run dev
```

The browser preview intentionally shows “Open the ELQYRO desktop application to access device telemetry.”

## Build and verification

```powershell
npm run build
npx tsc --noEmit
npm run test:frontend
cargo +1.92.0 fmt --manifest-path src-tauri\Cargo.toml -- --check
cargo +1.92.0 test --manifest-path src-tauri\Cargo.toml
cargo +1.92.0 clippy --manifest-path src-tauri\Cargo.toml --all-targets -- -D warnings
npm run tauri build
```

`cargo +1.92.0` may be replaced by `cargo` when the active Rust toolchain is 1.92 or newer and has the platform standard library installed. On macOS, use `src-tauri/Cargo.toml` as the manifest path.

## Device information and limitations

The desktop app exposes `get_system_snapshot`, `get_platform_info`, and `get_gpu_information` through typed Tauri commands. CPU, memory, OS, and disk values come from the operating system via `sysinfo`. Windows GPU identification uses the display adapter API and driver registry; NVIDIA live metrics use a fixed `nvidia-smi` query with a two-second timeout. Unsupported values are returned as `null` or an explicit unavailable reason.

The app does not discover installed games or applications, collect playtime, launch software, automate settings, or authenticate users in this build. Those areas remain empty or labeled Coming Soon. See [Phase 1 device intelligence](docs/PHASE-1-DEVICE-INTELLIGENCE.md) for the contract and platform limitations.

Tauri capabilities are limited to the main window and Tauri core defaults. No shell plugin, arbitrary command API, credentials, or local machine identifiers are embedded in the frontend.
