import { useEffect, useState } from "react";
import {
  getSmartModes,
  runSmartMode,
  saveSmartMode,
  type DesktopAppEntry,
  type GameEntry,
  type SmartMode,
} from "../library";

const modes = [
  ["gaming", "Gaming", "Open your selected game and companion applications."],
  ["streaming", "Streaming", "Open your selected streaming applications."],
  ["movie-night", "Movie Night", "Open your selected media applications."],
  ["music", "Music", "Open your selected music applications."],
  ["recording", "Recording", "Open your selected recording applications."],
  ["work-to-play", "Work to Play", "Open the applications you configured for this mode."],
] as const;

export function SmartModes({
  applications,
  games,
  isDesktop,
}: {
  applications: DesktopAppEntry[];
  games: GameEntry[];
  isDesktop: boolean;
}) {
  const [configurations, setConfigurations] = useState<SmartMode[]>([]);
  const [selectedId, setSelectedId] = useState<string>(modes[0][0]);
  const [selectedItemIds, setSelectedItemIds] = useState<string[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    if (!isDesktop) {
      setLoading(false);
      return () => {
        active = false;
      };
    }
    setLoading(true);
    getSmartModes()
      .then((result) => {
        if (!active) return;
        setConfigurations(result);
        const selected = result.find((mode) => mode.id === selectedId) ?? result[0];
        if (selected) {
          setSelectedId(selected.id);
          setSelectedItemIds(selected.itemIds);
        }
      })
      .catch((cause: unknown) => {
        if (active) setError(cause instanceof Error ? cause.message : String(cause));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [isDesktop]);

  const selectedMode = configurations.find((mode) => mode.id === selectedId);
  const description = modes.find(([id]) => id === selectedId)?.[2];
  const launchableItems = [
    ...applications.map((app) => ({ ...app, kind: "application" as const })),
    ...(selectedId === "gaming"
      ? games.map((game) => ({ ...game, kind: "game" as const, category: "Game" }))
      : []),
  ].filter((item) => item.launchable);

  const chooseMode = (mode: SmartMode) => {
    setSelectedId(mode.id);
    setSelectedItemIds(mode.itemIds);
    setMessage(null);
    setError(null);
  };

  const toggleApp = (id: string) => {
    setSelectedItemIds((current) =>
      current.includes(id) ? current.filter((value) => value !== id) : [...current, id],
    );
    setMessage(null);
  };

  const saveConfiguration = async () => {
    if (!selectedMode) return;
    setBusy(true);
    setError(null);
    setMessage(null);
    try {
      await saveSmartMode(selectedMode.id, selectedItemIds);
      setConfigurations((current) =>
        current.map((mode) =>
          mode.id === selectedMode.id
            ? { ...mode, itemIds: selectedItemIds, updatedAtUnixMs: Date.now() }
            : mode,
        ),
      );
      setMessage("Mode configuration saved on this device.");
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(false);
    }
  };

  const runConfiguration = async () => {
    if (!selectedMode) return;
    setBusy(true);
    setError(null);
    setMessage(null);
    try {
      await saveSmartMode(selectedMode.id, selectedItemIds);
      const report = await runSmartMode(selectedMode.id);
      const started = report.outcomes.filter((outcome) => outcome.processId !== null).length;
      const failures = report.outcomes.filter((outcome) => outcome.error !== null);
      setMessage(
        `${started} application process${started === 1 ? "" : "es"} started; ${failures.length} failed. No system settings were changed.`,
      );
      if (failures.length) {
        setError(failures.map((failure) => failure.error).filter(Boolean).join(" "));
      }
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="grid gap-4">
      <header>
        <h1 className="text-[29px] font-semibold tracking-[-.045em]">Smart Modes</h1>
        <p className="mt-1 text-dim">
          Configure local launch groups. Modes only open verified applications or games you select;
          they do not change Windows or macOS settings.
        </p>
      </header>
      {!isDesktop && (
        <p role="status" className="rounded-xl border border-line bg-card p-4 text-dim">
          Open the ELQYRO desktop application to load and save Smart Mode configurations.
        </p>
      )}
      {error && (
        <p role="alert" className="rounded-xl border border-[#ff657a]/35 bg-[#ff657a]/10 p-4 text-[#ff95a4]">
          {error}
        </p>
      )}
      {message && (
        <p role="status" className="rounded-xl border border-line bg-card p-4 text-dim">
          {message}
        </p>
      )}
      <div className="grid gap-4 lg:grid-cols-[minmax(190px,260px)_1fr]">
        <nav aria-label="Smart Modes" className="grid content-start gap-2">
          {modes.map(([id, name]) => {
            const mode = configurations.find((item) => item.id === id);
            return (
              <button
                key={id}
                type="button"
                disabled={!isDesktop || loading || !mode}
                aria-pressed={selectedId === id}
                onClick={() => mode && chooseMode(mode)}
                className={`min-h-12 rounded-xl border px-3 text-left font-semibold disabled:opacity-55 ${
                  selectedId === id ? "border-accent/65 bg-accent/10 text-ink" : "border-line bg-card"
                }`}
              >
                {name}
              </button>
            );
          })}
        </nav>
        <section className="min-w-0 rounded-[14px] border border-line bg-panel p-4">
          <div className="mb-4 flex flex-wrap items-start justify-between gap-3">
            <div>
              <h2 className="text-lg font-semibold">{selectedMode?.name ?? "Loading modes…"}</h2>
              <p className="mt-1 text-sm text-dim">{description}</p>
            </div>
            <span className="rounded-md bg-raised px-2 py-1 text-xs text-dim">
              Opens verified items only
            </span>
          </div>
          {!isDesktop ? (
            <p className="text-dim">Configuration is unavailable in browser preview.</p>
          ) : loading ? (
            <p role="status" className="text-dim">Loading saved configurations…</p>
          ) : launchableItems.length === 0 ? (
            <p className="rounded-lg border border-line bg-card p-4 text-dim">
              No launchable items are available. Discover applications or games, or add a verified
              executable before configuring this mode.
            </p>
          ) : (
            <>
              <div className="grid max-h-80 gap-2 overflow-y-auto">
                {launchableItems.map((app) => (
                  <label
                    key={app.id}
                    className="flex min-h-12 items-center gap-3 rounded-lg border border-line bg-card px-3"
                  >
                    <input
                      type="checkbox"
                      checked={selectedItemIds.includes(app.id)}
                      disabled={busy || (!selectedItemIds.includes(app.id) && selectedItemIds.length >= 20)}
                      onChange={() => toggleApp(app.id)}
                    />
                    <span className="min-w-0 flex-1">
                      <span className="block truncate font-medium">{app.name}</span>
                      <span className="block truncate text-xs text-dim">{app.kind} · {app.source}</span>
                    </span>
                    <span className="text-xs text-dim">Verified executable</span>
                  </label>
                ))}
              </div>
              {selectedItemIds.length >= 20 && (
                <p className="mt-2 text-xs text-dim">A mode can include up to 20 items.</p>
              )}
            </>
          )}
          <div className="mt-4 flex flex-wrap gap-2">
            <button
              type="button"
              disabled={!isDesktop || busy || loading || !selectedMode}
              onClick={() => void saveConfiguration()}
              className="min-h-11 rounded-lg border border-line bg-raised px-4 font-semibold disabled:opacity-55"
            >
              Save configuration
            </button>
            <button
              type="button"
              disabled={
                !isDesktop || busy || loading || !selectedMode || selectedItemIds.length === 0
              }
              onClick={() => void runConfiguration()}
              title={selectedItemIds.length === 0 ? "Select at least one verified application or game" : undefined}
              className="min-h-11 rounded-lg bg-accent px-4 font-semibold text-[#100b24] disabled:opacity-55"
            >
              {busy ? "Working…" : "Run mode"}
            </button>
          </div>
        </section>
      </div>
    </div>
  );
}
