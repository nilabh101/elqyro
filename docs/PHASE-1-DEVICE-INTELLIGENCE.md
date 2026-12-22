# Phase 1: Native Desktop Foundation and Device Intelligence

## Status and scope

This phase adds the Tauri 2 native command boundary and local device telemetry while keeping the existing ELQYRO dashboard layout, dark theme, violet/blue accents, navigation, responsive behavior, and reduced-motion support. Windows is the first GPU target. CPU, memory, OS, and disk information use `sysinfo` and are implemented for its supported desktop platforms.

No sample CPU/GPU models, usage percentages, memory capacities, volumes, installed apps, game history, playtime, or successful device actions are used as fallback data. The browser build explicitly directs users to the desktop app.

## Native command contract

The registered Rust commands are:

- `get_system_snapshot`: OS name/version and hostname when available; CPU model and logical processor count; overall CPU utilization; total, used, and available RAM; disk names, mount points, total/used/available bytes, and per-volume utilization; and a Unix-epoch-millisecond refresh timestamp.
- `get_platform_info`: OS name/version and hostname.
- `get_gpu_information`: identified adapter names, driver version where available, supported telemetry, and an unavailable reason.

Commands serialize camel-cased fields. Unavailable measurements are `null`; zero-capacity calculations return no percentage. Disk and memory amounts are reported in bytes from OS APIs and displayed as binary units (KiB through PiB). CPU utilization is unavailable on the first sample and becomes available on the following poll; this avoids presenting an unmeasured zero as a reading.

The frontend requests a snapshot every 2.5 seconds, prevents overlapping requests, keeps GPU errors separate from system snapshot errors, and clears its timer when the component unmounts. “LIVE” is shown only after a native snapshot has succeeded.

## Windows GPU support

- Adapter identification uses `EnumDisplayDevicesW`; the display-class registry is read (without elevation) for a matching driver version.
- NVIDIA telemetry uses the fixed `%SystemRoot%\System32\nvidia-smi.exe` path and a fixed query for GPU name, driver, utilization, dedicated memory, and temperature. It is not invoked through a frontend shell API, has no user-controlled arguments, and is stopped after a two-second timeout.
- If NVIDIA telemetry is absent or reports unsupported values, those fields remain `null`. Adapter identification is distinct from live telemetry.
- AMD/Intel adapters may be identified and their driver version may be available from the Windows registry, but utilization, dedicated-memory telemetry, and temperature are not currently implemented for those vendors.
- macOS has no GPU adapter or live GPU telemetry implementation in this phase. Its CPU, memory, OS, and disk reporting uses the cross-platform `sysinfo` service.

GPU usage and temperature depend on installed driver support. Basic adapter identification does not require administrator privileges. A missing driver entry, restricted registry access, missing `nvidia-smi`, unsupported sensor, or command timeout is reported as unavailable instead of guessed.

## Security and privacy

- Frontend code can invoke only the named Tauri commands; no arbitrary command execution or shell plugin is enabled.
- The default capability is scoped to the `main` window and Tauri core defaults.
- A restrictive content security policy is configured. Google Fonts remains allowed because the existing design imports it.
- The NVIDIA subprocess executable and arguments are fixed in Rust; input from the frontend cannot affect them.
- Hardware data is read locally and returned to the dashboard. No telemetry upload, remote account service, or secret is configured.
- The hostname is only presented in the device detail view and is not included in logs.

## Prototype behavior removed or disabled

- Seeded hardware, games, applications, profile, usage history, and activity have been removed.
- Game/application installation status is not automatically detected. Optional manual entries are session-local and labeled unverified.
- Launch buttons are disabled or report Coming Soon. No process is started or stopped.
- Smart Modes, AI, authentication, and game/application discovery are not implemented and do not claim success.

## Development and verification commands

Run from the repository root:

```powershell
npm install
npm run tauri dev
npm run build
npx tsc --noEmit
npm run test:frontend
cargo +1.92.0 fmt --manifest-path src-tauri\Cargo.toml -- --check
cargo +1.92.0 test --manifest-path src-tauri\Cargo.toml
cargo +1.92.0 clippy --manifest-path src-tauri\Cargo.toml --all-targets -- -D warnings
npm run tauri build
```

The frontend preview can be started without Tauri using `npm run dev`. It must show the browser-only unavailable message and must not show any hardware values.

## Verification notes and remaining checks

- Frontend production build and frontend state/formatting tests are included in this phase.
- Rust tests cover safe percentage calculations, actual OS snapshot invariants, camel-case serialization, GPU `null` serialization, and NVIDIA CSV parsing/range checks.
- Clippy is run with warnings denied.
- A real NVIDIA telemetry query was available on the development Windows machine; values are refreshed at runtime and are not stored in source or documentation.
- A direct Task Manager/Settings comparison and interactive GPU Device Manager comparison require a user-visible desktop session. If those are unavailable in the build environment, verify live values on the target Windows installation before treating Phase 1 as fully certified.
- The Tauri dev app requires a functioning Rust MSVC toolchain, Windows build tools, WebView2 Runtime, and sufficient disk space for Cargo artifacts.
