# Phase 3 — Live Gaming Intelligence

## What is implemented

The Game Performance view uses Tauri commands backed by Rust services. The gaming monitor combines the existing OS system snapshot, GPU adapter, process enumeration, SQLite sessions, sampled performance history, and measured insights. It refreshes on the configured interval and retains explicit loading, browser-preview, and error states.

The monitor reads CPU model and logical/physical core counts where available, overall and per-core CPU utilization, RAM, storage volumes, OS/device information, network-interface byte counters, accessible process paths and resource readings, and GPU information. NVIDIA `nvidia-smi` telemetry is queried no more often than every 10 seconds. GPU telemetry statuses distinguish available, unsupported, unavailable, and permission-denied states; a GPU metric remains null when it cannot be measured. Shared GPU memory is not inferred from system RAM.

Network rates are calculated from changes in OS-reported interface byte counters. A rate is unavailable until two valid samples exist or after a counter reset. The current adapter does not report interface link state. Rates are host-wide, and the dashboard does not claim per-game network attribution.

## Game identification and session semantics

Process enumeration is read-only and uses `sysinfo`. ELQYRO matches accessible executable paths against discovered game executable paths, then against a game's installation directory. Exact executable matches take priority. Known launchers are excluded from directory fallback. Unknown processes remain applications; they are not automatically labeled as games. No command lines, protected game memory, injection, or process control are used.

When executable-path access is unavailable, the process is not identified as a new game. An active session is kept open only when an inaccessible process has the same process ID and start timestamp as an identity already recorded for that game. The process-path-unavailable count is shown separately.

Sessions are grouped by game so multiple simultaneous instances do not double-count elapsed time. Start time uses the OS process start timestamp when available and valid; otherwise it starts at first observation. When the process disappears during normal polling, ELQYRO records an observed exit at that poll time, so the exact exit is bounded by the polling interval. When the app restarts, a still-matching PID, start timestamp, and executable identity can recover an active session. If the process is gone or cannot be matched after restart, the session is marked tracking-interrupted and ends at its last observed timestamp; time while ELQYRO was not observing is excluded.

Recent-session and playtime totals are based only on persisted observations. No historical playtime is imported or fabricated. A game removed from the discovered library may no longer be eligible for process matching, although its saved session records remain in SQLite.

## Performance history and insights

Sampling and polling intervals are stored in SQLite and validated: polling is 2–10 seconds, history sampling is 5–60 seconds, and history sampling cannot be faster than polling. Defaults are 3-second polling and 10-second history sampling. The database retains at most 20,160 samples and prunes samples older than 7 days, whichever limit is reached first. Sampling failures remain null rather than becoming zero. The dashboard identifies when the retained collection began.

Insights are informational and derived from measured values. They can describe high sustained CPU use, memory use, low available storage, actual high GPU temperature, or high GPU load. High GPU utilization is not automatically considered a problem, and ELQYRO does not claim a bottleneck without sufficient evidence. Suggested actions do not execute system changes or terminate processes.

Game start/end events appear as in-app notices only when Notifications are enabled in application preferences. They are not native operating-system notifications. Notices are generated from observed process/session transitions and are not repeated on every poll.

## Known limitations

- GPU identification and telemetry depend on platform and driver support. NVIDIA live telemetry requires `nvidia-smi`; Windows display adapters may be identified without live metrics. macOS GPU identification and telemetry are not implemented. Unsupported values remain unavailable.
- Shared GPU memory, FPS, frame time, per-game network throughput, and network connection state are not currently measured.
- Process executable paths may be unavailable for protected or transient processes. These are counted, not guessed to be games.
- Install-directory matching can match a helper executable inside a discovered game's folder.
- A polling-based tracker cannot know the exact process exit instant. Restart gaps are deliberately excluded from tracked playtime.
- The polling and history settings are currently global application preferences; there is no per-game sampling policy.
- In-app notices depend on the application being open. No operating-system notification permission or background service is used.
- Performance insights are advisory and do not modify settings.

## Run and verify

From the repository root in PowerShell:

```powershell
npm install
npm run tauri dev
```

Vite remains configured at `http://localhost:8443/`. Browser-only preview can be started with `npm run dev`, but device telemetry and process detection are intentionally desktop-only.

Run the relevant checks with:

```powershell
npx tsc --noEmit
npm run test:frontend
npm run build
cargo +1.92.0 fmt --manifest-path src-tauri\Cargo.toml -- --check
cargo +1.92.0 check --manifest-path src-tauri\Cargo.toml
cargo +1.92.0 test --manifest-path src-tauri\Cargo.toml
cargo +1.92.0 clippy --manifest-path src-tauri\Cargo.toml --all-targets -- -D warnings
git diff --check
```

`cargo +1.92.0` assumes the Rust 1.92 toolchain and the target's native build prerequisites are installed. Replace it with `cargo` when using a compatible active toolchain.
