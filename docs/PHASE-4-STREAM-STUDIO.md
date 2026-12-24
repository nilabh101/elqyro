# Phase 4 — Stream Studio

Stream Studio is a native ELQYRO control surface for a running OBS Studio instance using the authenticated OBS WebSocket v5 protocol. It does not start OBS automatically, simulate a connected state, or generate sample stream data. Browser preview clearly reports that OBS control is desktop-only.

## Connect OBS

1. Install and start OBS Studio (version 28 or newer, which includes obs-websocket v5).
2. In OBS, open **Tools → WebSocket Server Settings** and enable the WebSocket server.
3. Keep the default local endpoint `127.0.0.1:4455` unless OBS is configured differently. Enter the port configured in OBS.
4. If OBS authentication is enabled, enter its WebSocket password in ELQYRO. The password is only sent to the native Rust service; optionally save it in the operating-system credential store. It is never stored in ELQYRO's SQLite database or returned to the frontend.
5. Select **Connect**. A connected state is shown only after the OBS WebSocket handshake and authentication succeed.

The default connection is loopback-only. A remote host requires explicit opt-in in the UI. The protocol connection uses `ws://`, not TLS; do not connect over an untrusted network. Prefer the local endpoint. Authentication failures, unavailable endpoints, and connection failures are surfaced as distinct status/error states.

## Available controls and data

- Read the actual OBS connection and version, stream/recording status, current scene, scenes, scene sources, and audio inputs.
- Start/stop streaming and start/stop/pause/resume recording through OBS. ELQYRO asks for confirmation before stream or recording actions and verifies resulting state with OBS before reporting success.
- Switch scenes, change source visibility, and change OBS input mute/volume after confirmation. Mute applies to the OBS source only; it does not claim to mute the physical device or Windows audio.
- Read recording elapsed time, stream elapsed time, dropped/total frames and output bytes where OBS reports them. Bitrate is derived from successive real output-byte samples, so it remains unavailable until two valid samples are available.
- Read OBS input meters when the server sends fresh meter events. Missing or stale meter data is unavailable, not zero.
- After OBS confirms a recording stop, the returned output path may be displayed. OBS does not provide a current recording path through the status response.
- Save profile preferences locally: title, description, platform label, resolution/frame-rate and encoder preferences, and recording preferences. Profiles are descriptive only; saving or selecting one does not change OBS settings or start a broadcast.

Viewer counts, stream keys, live preview imagery, metrics not returned by the connected OBS version, and physical-device audio state are not presented as if known. Stream destination display is limited to a safely extracted host; stream keys and full server URLs are not returned to the UI.

## Data and security

OBS endpoint preferences and stream profiles are stored in the local SQLite database. WebSocket credentials are kept outside SQLite using the operating-system credential store (Windows Credential Manager or macOS Keychain) and are scoped by normalized host and port. Credentials are never hardcoded. Do not enable a remote OBS endpoint unless you understand the plaintext WebSocket transport risk.

All OBS requests are sent by the native backend. The frontend does not receive arbitrary command execution, and there is no shell API. OBS-side settings are not silently changed. ELQYRO does not automatically start streaming or recording, and does not perform hidden screen capture.

## Validation

The automated Rust suite includes isolated protocol tests using a local mock OBS WebSocket server for authentication, request correlation, stream/recording control, scenes, sources, and audio. These mock tests validate protocol behavior only; they are not live OBS data. Frontend tests cover formatting and connection-state presentation.

The live host must have OBS WebSocket enabled to validate real controls. If no compatible server is listening on `127.0.0.1:4455`, ELQYRO reports OBS unavailable and makes no claim that controls succeeded.

