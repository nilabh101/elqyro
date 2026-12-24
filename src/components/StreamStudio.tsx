import { useCallback, useEffect, useMemo, useState } from "react";
import {
  connectObs,
  defaultObsSettings,
  deleteStreamProfile,
  disconnectObs,
  fetchObsConnectionInfo,
  fetchObsSceneSources,
  fetchStreamProfiles,
  fetchStreamStudioSnapshot,
  formatObsDuration,
  formatObsMetric,
  getObsConnectionPresentation,
  pauseObsRecording,
  resumeObsRecording,
  saveStreamProfile,
  setObsInputMuted,
  setObsInputVolume,
  setObsSceneSourceEnabled,
  startObsRecording,
  startObsStream,
  stopObsRecording,
  stopObsStream,
  switchObsScene,
  type ObsAudioInput,
  type ObsConnectionInfo,
  type ObsSceneSource,
  type StreamProfile,
  type StreamStudioSnapshot,
} from "../streamStudio";

const card = "min-w-0 rounded-[14px] border border-line bg-panel p-4";
const input = "min-h-11 w-full rounded-lg border border-line bg-base px-3 text-ink focus-visible:outline-accent disabled:opacity-50";
const primaryButton = "inline-flex min-h-11 items-center justify-center rounded-lg border border-transparent bg-accent px-3.5 font-semibold text-[#100b24] hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-45";
const secondaryButton = "inline-flex min-h-11 items-center justify-center rounded-lg border border-line bg-raised px-3.5 font-semibold hover:bg-card disabled:cursor-not-allowed disabled:opacity-45";
const warnButton = "inline-flex min-h-11 items-center justify-center rounded-lg border border-[#ff657a]/35 bg-[#ff657a]/10 px-3.5 font-semibold text-[#ff95a4] hover:bg-[#ff657a]/20 disabled:cursor-not-allowed disabled:opacity-45";

type DraftProfile = Omit<StreamProfile, "id" | "updatedAtUnixMs">;

const emptyDraft: DraftProfile = {
  name: "",
  title: "",
  description: "",
  targetPlatform: "",
  resolution: "",
  frameRate: 60,
  encoder: "",
  recordingLocation: "",
  recordingFormat: "",
  recordingQuality: "",
  filenamePattern: "",
};

function Metric({
  label,
  value,
  detail,
}: {
  label: string;
  value: string;
  detail: string;
}) {
  return (
    <article className="min-w-0 rounded-xl border border-line bg-card p-3">
      <p className="text-xs font-medium text-dim">{label}</p>
      <p className="mt-1 truncate text-xl font-semibold">{value}</p>
      <p className="mt-1 truncate text-xs text-dim">{detail}</p>
    </article>
  );
}

function AudioMeter({ name, levels }: { name: string; levels: number[] | null }) {
  const meter = levels?.length ? Math.min(1, Math.max(...levels)) : null;
  return (
    <div className="mb-3 grid grid-cols-[auto_1fr_auto] items-center gap-2 text-xs text-dim">
      <span>OBS meter</span>
      <div
        role="img"
        aria-label={`${name} OBS meter ${meter === null ? "unavailable" : `${Math.round(meter * 100)} percent`}`}
        className="h-2 overflow-hidden rounded-full bg-base"
      >
        {meter !== null && (
          <span
            className="block h-full rounded-full bg-mint transition-[width]"
            style={{ width: `${meter * 100}%` }}
          />
        )}
      </div>
      <span>{meter === null ? "Unavailable" : `${Math.round(meter * 100)}%`}</span>
    </div>
  );
}

function VolumeSlider({
  audio,
  value,
  disabled,
  onChange,
  onCommit,
}: {
  audio: ObsAudioInput;
  value: number | null;
  disabled: boolean;
  onChange: (value: number) => void;
  onCommit: () => void;
}) {
  return (
    <div className="mt-3 grid grid-cols-[1fr_auto] items-center gap-3">
      <input
        type="range"
        min="0"
        max="2"
        step="0.01"
        aria-label={`${audio.name} OBS source volume`}
        value={value ?? 0}
        disabled={disabled || value === null}
        onChange={(event) => onChange(Number(event.currentTarget.value))}
        onPointerUp={onCommit}
        onKeyUp={onCommit}
        className="w-full accent-[#a594ff] disabled:opacity-40"
      />
      <span className="min-w-14 text-right text-xs tabular-nums text-dim">
        {value === null ? "Unavailable" : `${Math.round(value * 100)}%`}
      </span>
    </div>
  );
}

export function StreamStudio({ isDesktop }: { isDesktop: boolean }) {
  const [connection, setConnection] = useState<ObsConnectionInfo>(defaultObsSettings);
  const [snapshot, setSnapshot] = useState<StreamStudioSnapshot | null>(null);
  const [profiles, setProfiles] = useState<StreamProfile[]>([]);
  const [draft, setDraft] = useState<DraftProfile>(emptyDraft);
  const [profileId, setProfileId] = useState<string | null>(null);
  const [host, setHost] = useState(defaultObsSettings.host);
  const [port, setPort] = useState(String(defaultObsSettings.port));
  const [password, setPassword] = useState("");
  const [rememberPassword, setRememberPassword] = useState(false);
  const [allowRemote, setAllowRemote] = useState(false);
  const [selectedScene, setSelectedScene] = useState<string | null>(null);
  const [sources, setSources] = useState<ObsSceneSource[] | null>(null);
  const [volumeDrafts, setVolumeDrafts] = useState<Record<string, number>>({});
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const connected = connection.state === "connected";
  const statePresentation = getObsConnectionPresentation(connection.state);

  const refreshSnapshot = useCallback(async () => {
    if (!isDesktop) return;
    setRefreshing(true);
    try {
      const current = await fetchStreamStudioSnapshot();
      setSnapshot(current);
      setConnection(current.connection);
      setSelectedScene((previous) => {
        if (previous && current.scenes?.some((scene) => scene.name === previous)) return previous;
        return current.currentScene ?? current.scenes?.[0]?.name ?? null;
      });
      if (current.sources && current.currentScene) setSources(current.sources);
      if (current.audioInputs) {
        setVolumeDrafts((existing) => {
          const next = { ...existing };
          for (const audio of current.audioInputs ?? []) {
            if (audio.volumeMultiplier !== null) next[audio.name] = audio.volumeMultiplier;
          }
          return next;
        });
      }
    } catch (cause) {
      setError(`Could not read OBS status: ${String(cause)}`);
    } finally {
      setRefreshing(false);
      setLoading(false);
    }
  }, [isDesktop]);

  useEffect(() => {
    if (!isDesktop) {
      setLoading(false);
      return;
    }
    let active = true;
    const initialize = async () => {
      setLoading(true);
      try {
        const [info, savedProfiles] = await Promise.all([
          fetchObsConnectionInfo(),
          fetchStreamProfiles(),
        ]);
        if (!active) return;
        setConnection(info);
        setHost(info.host);
        setPort(String(info.port));
        setRememberPassword(info.credentialSaved);
        setProfiles(savedProfiles);
        const current = await fetchStreamStudioSnapshot();
        if (!active) return;
        setSnapshot(current);
        setConnection(current.connection);
        setSelectedScene(current.currentScene ?? current.scenes?.[0]?.name ?? null);
        setSources(current.sources);
        setVolumeDrafts(
          Object.fromEntries(
            (current.audioInputs ?? [])
              .filter((audio) => audio.volumeMultiplier !== null)
              .map((audio) => [audio.name, audio.volumeMultiplier as number]),
          ),
        );
        setError(null);
      } catch (cause) {
        if (active) setError(`Stream Studio could not initialize: ${String(cause)}`);
      } finally {
        if (active) setLoading(false);
      }
    };
    void initialize();
    const timer = window.setInterval(() => {
      if (active) void refreshSnapshot();
    }, 3_000);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [isDesktop, refreshSnapshot]);

  const runAction = async (label: string, action: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await action();
      await refreshSnapshot();
      return true;
    } catch (cause) {
      setError(`${label}: ${String(cause)}`);
      return false;
    } finally {
      setBusy(false);
    }
  };

  const handleConnect = async () => {
    const parsedPort = Number(port);
    if (!Number.isInteger(parsedPort) || parsedPort < 1 || parsedPort > 65535) {
      setError("Enter a valid OBS WebSocket port between 1 and 65535.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const result = await connectObs(
        { host, port: parsedPort, allowRemote },
        password,
        rememberPassword,
      );
      setConnection(result);
      setPassword("");
      if (result.state === "connected") {
        await refreshSnapshot();
      } else {
        setError(result.error ?? "OBS did not complete the authenticated WebSocket handshake.");
      }
    } catch (cause) {
      setError(`Could not connect to OBS: ${String(cause)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleDisconnect = async () => {
    setBusy(true);
    setError(null);
    try {
      const result = await disconnectObs();
      setConnection(result);
      setSnapshot(null);
      setSources(null);
    } catch (cause) {
      setError(`Could not disconnect from OBS: ${String(cause)}`);
    } finally {
      setBusy(false);
    }
  };

  const selectScene = async (sceneName: string) => {
    setSelectedScene(sceneName);
    if (!connected) return;
    try {
      setSources(await fetchObsSceneSources(sceneName));
    } catch (cause) {
      setSources(null);
      setError(`Could not list sources for ${sceneName}: ${String(cause)}`);
    }
  };

  const commitVolume = (inputName: string) => {
    const value = volumeDrafts[inputName];
    if (value === undefined) return;
    void runAction("Could not change OBS source volume", () =>
      setObsInputVolume(inputName, value),
    );
  };

  const updateVolumeDraft = (inputName: string, value: number) => {
    setVolumeDrafts((current) => ({ ...current, [inputName]: value }));
  };

  const saveProfile = async () => {
    const profile: StreamProfile = {
      ...draft,
      id: profileId ?? crypto.randomUUID(),
      updatedAtUnixMs: 0,
    };
    const saved = await runAction("Could not save stream profile", async () => {
      await saveStreamProfile(profile);
    });
    if (saved) {
      try {
        setProfiles(await fetchStreamProfiles());
        setProfileId(profile.id);
      } catch (cause) {
        setError(`Profile saved, but the list could not be refreshed: ${String(cause)}`);
      }
    }
  };

  const loadProfile = (profile: StreamProfile) => {
    const { id, updatedAtUnixMs: _updatedAtUnixMs, ...values } = profile;
    setProfileId(id);
    setDraft(values);
  };

  const removeProfile = async (profile: StreamProfile) => {
    if (!window.confirm(`Delete the saved profile “${profile.name}”?`)) return;
    const removed = await runAction("Could not delete stream profile", () =>
      deleteStreamProfile(profile.id),
    );
    if (removed) {
      try {
        setProfiles(await fetchStreamProfiles());
        if (profileId === profile.id) {
          setProfileId(null);
          setDraft(emptyDraft);
        }
      } catch (cause) {
        setError(`Profile deleted, but the list could not be refreshed: ${String(cause)}`);
      }
    }
  };

  const scenes = snapshot?.scenes ?? null;
  const stream = snapshot?.stream ?? null;
  const recording = snapshot?.recording ?? null;
  const audioInputs = snapshot?.audioInputs ?? null;
  const selectedSceneExists = useMemo(
    () => Boolean(selectedScene && scenes?.some((scene) => scene.name === selectedScene)),
    [scenes, selectedScene],
  );

  if (!isDesktop) {
    return (
      <section className={card}>
        <h1 className="text-[29px] font-semibold tracking-[-.045em]">Stream Studio</h1>
        <p role="status" className="mt-4 rounded-lg border border-line bg-card p-4 text-dim">
          Open the ELQYRO desktop application to connect to OBS. Browser preview does not show
          simulated streaming, recording, scenes, or audio data.
        </p>
      </section>
    );
  }

  return (
    <div className="grid gap-4">
      <header className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-[29px] font-semibold tracking-[-.045em]">Stream Studio</h1>
          <p className="mt-1 text-dim">OBS WebSocket v5 · stream and recording controls</p>
        </div>
        <div className="flex items-center gap-2">
          <span
            role="status"
            className={`rounded-md px-2 py-1 text-xs font-semibold ${
              statePresentation.tone === "live"
                ? "bg-mint/10 text-mint"
                : statePresentation.tone === "error"
                  ? "bg-[#ff657a]/10 text-[#ff95a4]"
                  : "bg-raised text-dim"
            }`}
          >
            {statePresentation.label}
          </span>
          {snapshot?.updatedAtUnixMs && (
            <span className="text-xs text-dim">
              Updated {new Date(snapshot.updatedAtUnixMs).toLocaleTimeString()}
            </span>
          )}
          {refreshing && <span className="text-xs text-dim">Refreshing…</span>}
          <button type="button" className={secondaryButton} disabled={busy} onClick={() => void refreshSnapshot()}>
            Refresh
          </button>
        </div>
      </header>

      {error && (
        <p role="alert" className="rounded-xl border border-[#ff657a]/35 bg-[#ff657a]/10 p-3 text-[#ff95a4]">
          {error}
        </p>
      )}
      {loading && <p role="status" className={`${card} text-dim`}>Loading saved Stream Studio settings…</p>}
      {snapshot?.connection.error && !error && (
        <p role="status" className="rounded-xl border border-line bg-card p-3 text-sm text-dim">
          {snapshot.connection.error}
        </p>
      )}

      <section className={`${card} grid gap-4`} aria-labelledby="obs-connection-heading">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 id="obs-connection-heading" className="text-lg font-semibold">OBS connection</h2>
            <p className="mt-1 text-sm text-dim">
              Default endpoint is local OBS WebSocket. A successful authenticated handshake is required for Connected status.
            </p>
          </div>
          {connected ? (
            <button type="button" className={warnButton} disabled={busy} onClick={() => void handleDisconnect()}>
              Disconnect
            </button>
          ) : (
            <button type="button" className={primaryButton} disabled={busy || loading} onClick={() => void handleConnect()}>
              {connection.state === "reconnecting" ? "Reconnect" : "Connect to OBS"}
            </button>
          )}
        </div>
        <div className="grid gap-3 sm:grid-cols-[minmax(0,1fr)_130px]">
          <label className="grid gap-1.5 text-sm text-dim">
            OBS host
            <input className={input} value={host} onChange={(event) => setHost(event.target.value)} disabled={busy || connected} autoComplete="off" />
          </label>
          <label className="grid gap-1.5 text-sm text-dim">
            Port
            <input className={input} type="number" min="1" max="65535" value={port} onChange={(event) => setPort(event.target.value)} disabled={busy || connected} />
          </label>
        </div>
        {!connected && (
          <div className="grid gap-3 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-end">
            <label className="grid gap-1.5 text-sm text-dim">
              OBS WebSocket password
              <input
                className={input}
                type="password"
                autoComplete="new-password"
                value={password}
                onChange={(event) => setPassword(event.target.value)}
                placeholder={connection.credentialSaved ? "Saved in OS credential store" : "Enter OBS WebSocket password"}
                disabled={busy}
              />
            </label>
            <label className="flex min-h-11 items-center gap-2 text-sm text-dim">
              <input
                type="checkbox"
                checked={rememberPassword}
                onChange={(event) => setRememberPassword(event.target.checked)}
                disabled={busy}
                className="size-4 accent-[#a594ff]"
              />
              Remember securely
            </label>
          </div>
        )}
        {!connected && (
          <label className="flex items-start gap-2 rounded-lg border border-line bg-card p-3 text-sm text-dim">
            <input
              type="checkbox"
              checked={allowRemote}
              onChange={(event) => setAllowRemote(event.target.checked)}
              disabled={busy}
              className="mt-0.5 size-4 accent-[#a594ff]"
            />
            <span>
              Allow a remote OBS host. OBS WebSocket uses unencrypted <code>ws://</code>; enable this only on a trusted private network with OBS password authentication.
            </span>
          </label>
        )}
        <p className="text-xs text-dim">
          {connection.credentialSaved
            ? "Credential is stored in the operating-system credential store; it is never saved in SQLite or returned to the frontend."
            : "Passwords are not stored in SQLite. You may keep a password in memory for this app session or use the OS credential store."}
          {connection.obsVersion && ` · OBS ${connection.obsVersion}`}
          {connection.websocketVersion && ` · WebSocket ${connection.websocketVersion}`}
        </p>
      </section>

      <section className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4" aria-label="OBS stream health">
        <Metric
          label="Stream"
          value={stream ? (stream.active ? "LIVE" : "Not streaming") : "Unavailable"}
          detail={!stream ? "Unavailable" : stream.reconnecting === null ? "Reconnect state unavailable" : stream.reconnecting ? "OBS reconnecting" : "OBS output status"}
        />
        <Metric
          label="Output bitrate"
          value={stream ? formatObsMetric(stream.bitrateKbps, "kbps") : "Unavailable"}
          detail={!stream ? "Unavailable" : stream.bitrateKbps === null ? "Requires successive OBS byte samples" : "Measured from OBS output bytes"}
        />
        <Metric
          label="Dropped frames"
          value={stream ? formatObsMetric(stream.droppedFrames, "frames") : "Unavailable"}
          detail={!stream ? "Unavailable" : stream.droppedFramePercent === null ? "Drop percentage unavailable" : `${formatObsMetric(stream.droppedFramePercent, "%")} of OBS output frames`}
        />
        <Metric
          label="Stream duration"
          value={stream ? formatObsDuration(stream.durationMilliseconds) : "Unavailable"}
          detail={!stream ? "Unavailable" : stream.congestionPercent === null ? "OBS congestion unavailable" : `OBS-reported congestion ${formatObsMetric(stream.congestionPercent, "reported")}`}
        />
      </section>

      <div className="grid gap-4 xl:grid-cols-2">
        <section className={`${card} grid content-start gap-4`}>
          <div className="flex items-start justify-between gap-3">
            <div>
              <h2 className="text-lg font-semibold">Stream control</h2>
              <p className="mt-1 text-sm text-dim">
                Destination: {stream?.destinationHost ?? "Unavailable"} · stream keys are never displayed.
              </p>
            </div>
            <span className={`rounded-md px-2 py-1 text-xs font-semibold ${stream?.active ? "bg-[#ff657a]/10 text-[#ff95a4]" : "bg-raised text-dim"}`}>
              {stream ? (stream.active ? "ON AIR" : "IDLE") : "Unavailable"}
            </span>
          </div>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              className={primaryButton}
              disabled={!connected || busy || !stream || stream.active || !stream.destinationHost}
              onClick={() => {
                const destination = stream?.destinationHost;
                if (!destination || !window.confirm(`Start broadcasting to ${destination}? OBS will begin sending the configured stream. The stream key will not be shown.`)) return;
                void runAction("OBS did not confirm stream start", startObsStream);
              }}
            >
              Start streaming
            </button>
            <button
              type="button"
              className={warnButton}
              disabled={!connected || busy || !stream?.active}
              onClick={() => {
                if (window.confirm("Stop the active OBS stream?")) void runAction("OBS did not confirm stream stop", stopObsStream);
              }}
            >
              Stop stream
            </button>
          </div>
        </section>

        <section className={`${card} grid content-start gap-4`}>
          <div className="flex items-start justify-between gap-3">
            <div>
              <h2 className="text-lg font-semibold">Recording control</h2>
              <p className="mt-1 text-sm text-dim">
                Uses OBS output settings; ELQYRO does not perform hidden screen capture.
              </p>
            </div>
            <span className={`rounded-md px-2 py-1 text-xs font-semibold ${recording?.active ? "bg-[#ff657a]/10 text-[#ff95a4]" : "bg-raised text-dim"}`}>
              {!recording ? "Unavailable" : recording.active ? (recording.paused === null ? "PAUSE STATE UNAVAILABLE" : recording.paused ? "PAUSED" : "RECORDING") : "IDLE"}
            </span>
          </div>
          <div className="grid gap-2 text-sm text-dim">
            <p>Duration: {recording ? formatObsDuration(recording.durationMilliseconds) : "Unavailable"}</p>
            <p className="break-all">Output file: {recording?.outputPath ?? "Unavailable"}</p>
          </div>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              className={primaryButton}
              disabled={!connected || busy || !recording || recording.active}
              onClick={() => {
                if (window.confirm("Start recording with the current OBS output settings?")) void runAction("OBS did not confirm recording start", startObsRecording);
              }}
            >
              Start recording
            </button>
            <button
              type="button"
              className={secondaryButton}
              disabled={!connected || busy || !recording?.active || recording.paused !== false}
              onClick={() => void runAction("OBS did not confirm recording pause", pauseObsRecording)}
            >
              Pause
            </button>
            <button
              type="button"
              className={secondaryButton}
              disabled={!connected || busy || !recording?.active || recording.paused !== true}
              onClick={() => void runAction("OBS did not confirm recording resume", resumeObsRecording)}
            >
              Resume
            </button>
            <button
              type="button"
              className={warnButton}
              disabled={!connected || busy || !recording?.active}
              onClick={() => {
                if (window.confirm("Stop the active OBS recording and finalize its output file?")) void runAction("OBS did not confirm recording stop", stopObsRecording);
              }}
            >
              Stop recording
            </button>
          </div>
        </section>
      </div>

      <div className="grid gap-4 xl:grid-cols-2">
        <section className={`${card} grid content-start gap-4`}>
          <div>
            <h2 className="text-lg font-semibold">Scenes and sources</h2>
            <p className="mt-1 text-sm text-dim">
              Scene and source names are read from OBS. Preview images are unavailable through the current integration.
            </p>
          </div>
          {scenes === null ? (
            <p role="status" className="rounded-lg border border-line bg-card p-3 text-sm text-dim">
              {connected ? "Scene list unavailable from OBS." : "Connect to authenticated OBS to discover scenes."}
            </p>
          ) : scenes.length === 0 ? (
            <p role="status" className="rounded-lg border border-line bg-card p-3 text-sm text-dim">OBS returned no scenes.</p>
          ) : (
            <>
              <label className="grid gap-1.5 text-sm text-dim">
                Current scene
                <select
                  className={input}
                  value={selectedScene ?? ""}
                  onChange={(event) => void selectScene(event.target.value)}
                  disabled={!connected || busy}
                >
                  {scenes.map((scene) => <option key={scene.name} value={scene.name}>{scene.name}</option>)}
                </select>
              </label>
              {selectedScene && selectedScene !== snapshot?.currentScene && (
                <button
                  type="button"
                  className={secondaryButton}
                  disabled={!connected || busy || !selectedSceneExists}
                  onClick={() => {
                    if (stream?.active && !window.confirm(`Switch the live program scene to ${selectedScene}?`)) return;
                    void runAction("OBS did not confirm scene change", () => switchObsScene(selectedScene));
                  }}
                >
                  Set as program scene
                </button>
              )}
              {sources === null ? (
                <p role="status" className="text-sm text-dim">Sources for this scene are unavailable.</p>
              ) : sources.length === 0 ? (
                <p role="status" className="text-sm text-dim">This OBS scene has no listed sources.</p>
              ) : (
                <ul className="grid gap-2">
                  {sources.map((source) => (
                    <li key={`${source.sceneName}-${source.sceneItemId}`} className="flex min-w-0 items-center gap-3 rounded-lg border border-line bg-card p-3">
                      <span className="min-w-0 flex-1">
                        <span className="block truncate font-medium">{source.name}</span>
                        <span className="block truncate text-xs text-dim">{source.sourceType ?? "Type unavailable"} · {source.enabled === null ? "Visibility unavailable" : source.enabled ? "Visible" : "Hidden"}</span>
                      </span>
                      <button
                        type="button"
                        className={secondaryButton}
                        disabled={!connected || busy || source.enabled === null}
                        onClick={() => {
                          const nextEnabled = !source.enabled;
                          if (stream?.active && !window.confirm(`${nextEnabled ? "Show" : "Hide"} ${source.name} in the live program?`)) return;
                          void runAction("OBS did not confirm source visibility", () =>
                            setObsSceneSourceEnabled(source.sceneName, source.sceneItemId, nextEnabled),
                          );
                        }}
                      >
                        {source.enabled ? "Hide" : "Show"}
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </>
          )}
        </section>

        <section className={`${card} grid content-start gap-4`}>
          <div>
            <h2 className="text-lg font-semibold">Audio mixer</h2>
            <p className="mt-1 text-sm text-dim">
              Controls change OBS source state only; they do not mute Windows microphones or devices.
            </p>
          </div>
          <p className="rounded-lg border border-line bg-card p-3 text-xs text-dim">
            Metering uses OBS WebSocket volume events. A missing or stale event is shown as unavailable, not as silence.
          </p>
          {audioInputs === null ? (
            <p role="status" className="text-sm text-dim">Connect to OBS to discover audio inputs.</p>
          ) : audioInputs.length === 0 ? (
            <p role="status" className="text-sm text-dim">OBS returned no audio inputs.</p>
          ) : (
            <ul className="grid gap-2">
              {audioInputs.map((audio) => (
                <li key={audio.name} className="rounded-lg border border-line bg-card p-3">
                  <AudioMeter name={audio.name} levels={audio.meterLevels} />
                  <div className="flex min-w-0 items-center gap-3">
                    <span className="min-w-0 flex-1">
                      <span className="block truncate font-semibold">{audio.name}</span>
                      <span className="block truncate text-xs text-dim">
                        {audio.sourceType ?? "Type unavailable"} · {audio.volumeDb === null ? "dB unavailable" : `${audio.volumeDb.toFixed(1)} dB`}
                      </span>
                    </span>
                    <button
                      type="button"
                      className={audio.muted ? warnButton : secondaryButton}
                      disabled={!connected || busy || audio.muted === null}
                      onClick={() => {
                        const nextMuted = !audio.muted;
                        if (stream?.active && !window.confirm(`${nextMuted ? "Mute" : "Unmute"} the OBS source ${audio.name} while live? This does not change Windows device mute.`)) return;
                        void runAction("Could not change OBS source mute", () =>
                          setObsInputMuted(audio.name, nextMuted),
                        );
                      }}
                    >
                      {audio.muted === null ? "Mute unavailable" : audio.muted ? "Unmute OBS source" : "Mute OBS source"}
                    </button>
                  </div>
                  <VolumeSlider
                    audio={audio}
                    value={volumeDrafts[audio.name] ?? audio.volumeMultiplier}
                    disabled={!connected || busy}
                    onChange={(value) => updateVolumeDraft(audio.name, value)}
                    onCommit={() => commitVolume(audio.name)}
                  />
                </li>
              ))}
            </ul>
          )}
        </section>
      </div>

      <section className={`${card} grid gap-4`}>
        <div>
          <h2 className="text-lg font-semibold">Stream profiles</h2>
          <p className="mt-1 text-sm text-dim">
            Profiles save preferences locally. They do not change OBS settings or contain stream keys.
          </p>
        </div>
        <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_minmax(250px,.7fr)]">
          <div className="grid content-start gap-3 sm:grid-cols-2">
            {([
              ["name", "Profile name"],
              ["targetPlatform", "Target platform"],
              ["title", "Stream title"],
              ["resolution", "Resolution preference"],
              ["encoder", "Encoder preference"],
              ["recordingLocation", "Recording location preference"],
              ["recordingFormat", "Recording format"],
              ["recordingQuality", "Recording quality"],
              ["filenamePattern", "Filename pattern"],
            ] as const).map(([field, label]) => (
              <label key={field} className="grid gap-1.5 text-sm text-dim">
                {label}
                <input className={input} value={draft[field]} onChange={(event) => setDraft((current) => ({ ...current, [field]: event.target.value }))} />
              </label>
            ))}
            <label className="grid gap-1.5 text-sm text-dim">
              Frame rate preference
              <select className={input} value={draft.frameRate} onChange={(event) => setDraft((current) => ({ ...current, frameRate: Number(event.target.value) }))}>
                {[24, 30, 50, 60, 120].map((rate) => <option key={rate} value={rate}>{rate} FPS</option>)}
              </select>
            </label>
            <label className="grid gap-1.5 text-sm text-dim sm:col-span-2">
              Description
              <textarea className={`${input} min-h-24 py-2`} value={draft.description} onChange={(event) => setDraft((current) => ({ ...current, description: event.target.value }))} />
            </label>
            <div className="flex flex-wrap gap-2 sm:col-span-2">
              <button type="button" className={primaryButton} disabled={busy || !draft.name.trim()} onClick={() => void saveProfile()}>
                {profileId ? "Update profile" : "Save profile"}
              </button>
              <button type="button" className={secondaryButton} disabled={busy} onClick={() => { setProfileId(null); setDraft(emptyDraft); }}>
                Clear form
              </button>
            </div>
          </div>
          <div className="grid content-start gap-2">
            <h3 className="font-semibold">Saved on this device</h3>
            {profiles.length === 0 ? (
              <p className="rounded-lg border border-line bg-card p-3 text-sm text-dim">No stream profiles saved.</p>
            ) : profiles.map((profile) => (
              <article key={profile.id} className="flex items-center gap-2 rounded-lg border border-line bg-card p-3">
                <button type="button" className="min-w-0 flex-1 text-left" onClick={() => loadProfile(profile)}>
                  <span className="block truncate font-semibold">{profile.name}</span>
                  <span className="block truncate text-xs text-dim">{profile.targetPlatform || "No target platform"} · {profile.resolution || "Resolution unset"} · {profile.frameRate} FPS</span>
                </button>
                <button type="button" className={secondaryButton} disabled={busy} onClick={() => void removeProfile(profile)}>Delete</button>
              </article>
            ))}
          </div>
        </div>
      </section>
    </div>
  );
}
