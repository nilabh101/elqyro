import { createChartPath, createChartPoint, formatBytesPerSecond, formatDuration, type GamingMonitorState, type MonitoringConfig } from "../gamingMonitor";
import { formatBytes, formatPercent } from "../systemInfo";

const card = "min-w-0 rounded-[14px] border border-line bg-panel p-4";
const plotWidth = 600;
const plotHeight = 150;

function Metric({
  title,
  value,
  detail,
  color,
}: {
  title: string;
  value: string;
  detail: string;
  color: string;
}) {
  return (
    <article className={card}>
      <div className="flex items-center gap-2 text-sm text-dim">
        <span className="size-2 rounded-full" style={{ backgroundColor: color }} />
        {title}
      </div>
      <p className="mt-2 truncate text-2xl font-semibold tracking-tight">{value}</p>
      <p className="mt-1 truncate text-xs text-dim">{detail}</p>
    </article>
  );
}

function Chart({
  title,
  caption,
  maximum,
  series,
  samples,
}: {
  title: string;
  caption: string;
  maximum: number;
  samples: readonly {
    sampledAtUnixMs: number;
  }[];
  series: {
    label: string;
    color: string;
    values: readonly (number | null)[];
  }[];
}) {
  const hasMeasurements = series.some((item) =>
    item.values.some((value) => value !== null && Number.isFinite(value)),
  );
  const start = samples[0]?.sampledAtUnixMs;
  const end = samples.at(-1)?.sampledAtUnixMs;

  return (
    <section className={card}>
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div>
          <h3 className="font-semibold">{title}</h3>
          <p className="mt-1 text-xs text-dim">{caption}</p>
        </div>
        <div className="flex flex-wrap gap-3 text-xs text-dim">
          {series.map((item) => (
            <span key={item.label} className="flex items-center gap-1.5">
              <span className="size-2 rounded-full" style={{ backgroundColor: item.color }} />
              {item.label}
            </span>
          ))}
        </div>
      </div>
      {hasMeasurements ? (
        <>
          <svg
            role="img"
            aria-label={`${title} measured history chart`}
            viewBox={`0 0 ${plotWidth} ${plotHeight}`}
            preserveAspectRatio="none"
            className="mt-4 h-40 w-full overflow-visible"
          >
            {[0, 0.25, 0.5, 0.75, 1].map((step) => (
              <line
                key={step}
                x1="0"
                x2={plotWidth}
                y1={step * plotHeight}
                y2={step * plotHeight}
                stroke="rgb(255 255 255 / 8%)"
                strokeDasharray={step === 1 ? undefined : "3 5"}
              />
            ))}
            {series.map((item) => {
              const path = createChartPath(item.values, maximum, plotWidth, plotHeight);
              const point = createChartPoint(item.values, maximum, plotWidth, plotHeight);
              return (
                <g key={item.label}>
                  {path && (
                    <path
                      d={path}
                      fill="none"
                      stroke={item.color}
                      strokeWidth="2.5"
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      vectorEffect="non-scaling-stroke"
                    />
                  )}
                  {point && <circle cx={point.x} cy={point.y} r="3" fill={item.color} />}
                </g>
              );
            })}
          </svg>
          <div className="mt-1 flex justify-between text-[11px] text-dim">
            <span>{start ? new Date(start).toLocaleTimeString() : "Unavailable"}</span>
            <span>{end ? new Date(end).toLocaleTimeString() : "Unavailable"}</span>
          </div>
        </>
      ) : (
        <p role="status" className="mt-5 rounded-lg border border-line bg-card p-4 text-sm text-dim">
          No supported measurements have been recorded for this chart yet.
        </p>
      )}
    </section>
  );
}

export function GamePerformanceDashboard({
  state,
  isDesktop,
  refreshing,
  config,
  configSaving,
  configError,
  onConfigChange,
  onRefresh,
}: {
  state: GamingMonitorState;
  isDesktop: boolean;
  refreshing: boolean;
  config: MonitoringConfig;
  configSaving: boolean;
  configError: string | null;
  onConfigChange: (config: MonitoringConfig) => void;
  onRefresh: () => void;
}) {
  if (state.status === "browser") {
    return (
      <section className={card}>
        <h1 className="text-[29px] font-semibold tracking-[-.045em]">Game Performance</h1>
        <p role="status" className="mt-4 rounded-lg border border-line bg-card p-4 text-dim">
          Open the ELQYRO desktop application to access live performance monitoring, process detection,
          sessions, and history. Browser preview does not show sample data.
        </p>
      </section>
    );
  }

  const dashboard = state.status === "live" ? state.dashboard : null;
  const samples = dashboard?.performanceHistory.samples ?? [];
  const latest = samples.at(-1);
  const gpu = dashboard?.gpuInformation.adapters.find(
    (adapter) =>
      adapter.utilizationPercent !== null ||
      adapter.dedicatedMemoryUsedBytes !== null ||
      adapter.temperatureCelsius !== null,
  );
  const earliest = dashboard?.performanceHistory.collectionStartedAtUnixMs;

  return (
    <div className="grid gap-4">
      <header className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-[29px] font-semibold tracking-[-.045em]">Game Performance</h1>
          <p className="mt-1 text-dim">Live host measurements, verified game processes, and locally tracked sessions.</p>
        </div>
        <div className="flex items-center gap-2">
          <span
            aria-live="polite"
            className={`rounded-md px-2 py-1 text-xs font-semibold ${
              state.status === "live" ? "bg-mint/10 text-mint" : "bg-raised text-dim"
            }`}
          >
            {state.status === "live" ? "LIVE" : state.status === "loading" ? "Loading" : "Unavailable"}
          </span>
          {dashboard && (
            <span className="text-xs text-dim">
              Updated {new Date(dashboard.systemSnapshot.refreshedAtUnixMs).toLocaleTimeString()}
            </span>
          )}
          {refreshing && <span role="status" className="text-xs text-dim">Refreshing…</span>}
          <button
            type="button"
            onClick={onRefresh}
            disabled={!isDesktop || refreshing}
            className="min-h-11 rounded-lg border border-line bg-raised px-3 text-sm font-semibold hover:bg-card disabled:opacity-50"
          >
            Refresh
          </button>
        </div>
      </header>

      {state.status === "error" && (
        <p role="alert" className="rounded-xl border border-[#ff657a]/35 bg-[#ff657a]/10 p-3 text-[#ff95a4]">
          Gaming monitoring is unavailable: {state.message}
        </p>
      )}
      {configError && (
        <p role="alert" className="rounded-xl border border-[#ff657a]/35 bg-[#ff657a]/10 p-3 text-[#ff95a4]">
          {configError}
        </p>
      )}
      {state.status === "loading" && (
        <p role="status" className={`${card} text-dim`}>Starting local hardware and process monitoring…</p>
      )}

      <section className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4" aria-label="Current measured performance">
        <Metric
          title="CPU"
          value={dashboard ? formatPercent(dashboard.systemSnapshot.cpuUsagePercent) : "Unavailable"}
          detail={
            dashboard
              ? `${dashboard.systemSnapshot.cpuModel ?? "Model unavailable"} · ${dashboard.systemSnapshot.physicalCoreCount ?? "?"} physical / ${dashboard.systemSnapshot.logicalProcessorCount ?? "?"} logical`
              : "Waiting for a successful system snapshot"
          }
          color="#a594ff"
        />
        <Metric
          title="GPU"
          value={formatPercent(gpu?.utilizationPercent ?? null)}
          detail={
            gpu
              ? `${gpu.name} · ${dashboard?.gpuInformation.telemetryStatus ?? "unavailable"}`
              : dashboard?.gpuInformation.unavailableReason ?? "No GPU data received"
          }
          color="#6aa7ff"
        />
        <Metric
          title="RAM"
          value={formatPercent(dashboard?.systemSnapshot.memoryUsagePercent ?? null)}
          detail={
            dashboard
              ? `${formatBytes(dashboard.systemSnapshot.usedMemoryBytes)} used · ${formatBytes(dashboard.systemSnapshot.availableMemoryBytes)} available`
              : "Waiting for a successful system snapshot"
          }
          color="#43d9a3"
        />
        <Metric
          title="Network"
          value={formatBytesPerSecond(dashboard?.networkThroughput.downloadBytesPerSecond ?? null)}
          detail={`Download · Upload ${formatBytesPerSecond(dashboard?.networkThroughput.uploadBytesPerSecond ?? null)}`}
          color="#ffbe69"
        />
      </section>

      <div className="grid gap-3 xl:grid-cols-2">
        <Chart
          title="Processor and memory"
          caption="Measured utilization; gaps mean the sensor or sample was unavailable."
          maximum={100}
          samples={samples}
          series={[
            { label: "CPU", color: "#a594ff", values: samples.map((sample) => sample.cpuUsagePercent) },
            { label: "RAM", color: "#43d9a3", values: samples.map((sample) => sample.memoryUsagePercent) },
          ]}
        />
        <Chart
          title="Graphics adapter"
          caption="GPU utilization is not interpreted as a fault. Shared memory may not be exposed."
          maximum={100}
          samples={samples}
          series={[
            { label: "GPU", color: "#6aa7ff", values: samples.map((sample) => sample.gpuUsagePercent) },
            {
              label: "Dedicated memory",
              color: "#ffbe69",
              values: samples.map((sample) =>
                sample.gpuMemoryUsedBytes !== null &&
                sample.gpuMemoryTotalBytes !== null &&
                sample.gpuMemoryTotalBytes > 0
                  ? (sample.gpuMemoryUsedBytes / sample.gpuMemoryTotalBytes) * 100
                  : null,
              ),
            },
          ]}
        />
      </div>
      <div className="grid gap-3 xl:grid-cols-2">
        <Chart
          title="Network throughput"
          caption="Derived from successive operating-system byte counters; first sample is unavailable."
          maximum={Math.max(
            1,
            ...samples.flatMap((sample) => [
              sample.downloadBytesPerSecond ?? 0,
              sample.uploadBytesPerSecond ?? 0,
            ]),
          )}
          samples={samples}
          series={[
            { label: "Download B/s", color: "#77afff", values: samples.map((sample) => sample.downloadBytesPerSecond) },
            { label: "Upload B/s", color: "#d8a2ff", values: samples.map((sample) => sample.uploadBytesPerSecond) },
          ]}
        />
        <Chart
          title="GPU temperature"
          caption="Only real adapter sensor readings are plotted; no interpolation is used."
          maximum={120}
          samples={samples}
          series={[
            { label: "Temperature °C", color: "#ffbe69", values: samples.map((sample) => sample.gpuTemperatureCelsius) },
          ]}
        />
      </div>
      <section className={card}>
        <h2 className="text-lg font-semibold">Network interfaces</h2>
        <p className="mt-1 text-xs text-dim">
          Traffic is measured from OS byte-counter changes. Link connection state is not exposed by the current adapter.
        </p>
        {dashboard?.networkThroughput.interfaces.length ? (
          <ul className="mt-3 grid gap-2 sm:grid-cols-2">
            {dashboard.networkThroughput.interfaces.map((network) => (
              <li key={network.name} className="rounded-lg border border-line bg-card p-3">
                <div className="flex items-center justify-between gap-2">
                  <span className="truncate font-medium">{network.name}</span>
                  <span className={`rounded px-1.5 py-1 text-xs ${network.trafficObserved ? "bg-mint/10 text-mint" : "bg-raised text-dim"}`}>
                    {network.trafficObserved ? "Traffic observed" : "No recent traffic"}
                  </span>
                </div>
                <p className="mt-1 text-xs text-dim">
                  ↓ {formatBytesPerSecond(network.downloadBytesPerSecond)} · ↑{" "}
                  {formatBytesPerSecond(network.uploadBytesPerSecond)}
                </p>
              </li>
            ))}
          </ul>
        ) : (
          <p role="status" className="mt-3 text-sm text-dim">No network interfaces were reported.</p>
        )}
      </section>
      {earliest ? (
        <p className="-mt-2 text-xs text-dim">
          Performance history collection began {new Date(earliest).toLocaleString()}. Stored locally for up to 7 days or 20,160 samples.
        </p>
      ) : (
        <p role="status" className="-mt-2 text-xs text-dim">
          Performance history begins with the first saved sample; no earlier measurements are available.
        </p>
      )}

      <div className="grid gap-3 xl:grid-cols-[minmax(0,1.3fr)_minmax(280px,.7fr)]">
        <section className={card}>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="text-lg font-semibold">Current game session</h2>
              <p className="mt-1 text-xs text-dim">
                Detected by matching a running process path to the discovered game library.
              </p>
            </div>
            {dashboard && (
              <span className="text-xs text-dim">
                {dashboard.processSnapshot.runningGames.length} game process
                {dashboard.processSnapshot.runningGames.length === 1 ? "" : "es"}
              </span>
            )}
          </div>
          {dashboard?.activeSessions.length ? (
            <div className="mt-4 grid gap-2">
              {dashboard.activeSessions.map((session) => (
                <article key={session.id} className="rounded-lg border border-line bg-card p-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <h3 className="font-semibold">{session.gameName}</h3>
                    <span className="rounded bg-mint/10 px-2 py-1 text-xs font-semibold text-mint">
                      {formatDuration(session.durationSeconds)}
                    </span>
                  </div>
                  <p className="mt-2 break-all text-xs text-dim">
                    Process IDs: {session.processIds.join(", ") || "Unavailable"} · Started{" "}
                    {session.startSource === "processStart" ? "from OS process time" : "when first observed"}
                  </p>
                  <p className="mt-1 break-all text-xs text-dim">
                    {session.executablePaths[0] ?? "Executable path unavailable"}
                    {session.executablePaths.length > 1
                      ? ` · +${session.executablePaths.length - 1} process paths`
                      : ""}
                  </p>
                </article>
              ))}
            </div>
          ) : (
            <p role="status" className="mt-4 rounded-lg border border-line bg-card p-4 text-sm text-dim">
              No discovered game process is currently running. Launchers alone are not counted as games.
            </p>
          )}
        </section>

        <section className={card}>
          <h2 className="text-lg font-semibold">Tracked playtime</h2>
          <p className="mt-1 text-xs text-dim">Recorded sessions only; nothing is backfilled or estimated.</p>
          <div className="mt-4 grid grid-cols-2 gap-2">
            <div className="rounded-lg border border-line bg-card p-3">
              <p className="text-xs text-dim">Today</p>
              <p className="mt-1 font-semibold">{dashboard ? formatDuration(dashboard.playtime.todaySeconds) : "Unavailable"}</p>
            </div>
            <div className="rounded-lg border border-line bg-card p-3">
              <p className="text-xs text-dim">This week</p>
              <p className="mt-1 font-semibold">{dashboard ? formatDuration(dashboard.playtime.weekSeconds) : "Unavailable"}</p>
            </div>
          </div>
          <h3 className="mt-4 text-sm font-semibold">Most played</h3>
          {dashboard?.playtime.mostPlayedGames.length ? (
            <ol className="mt-2 grid gap-2">
              {dashboard.playtime.mostPlayedGames.map((game) => (
                <li key={game.gameId} className="flex items-center justify-between gap-3 text-sm">
                  <span className="truncate">{game.gameName}</span>
                  <span className="shrink-0 text-dim">{formatDuration(game.trackedSeconds)}</span>
                </li>
              ))}
            </ol>
          ) : (
            <p className="mt-2 text-sm text-dim">No tracked game sessions yet.</p>
          )}
        </section>
      </div>

      <div className="grid gap-3 xl:grid-cols-2">
        <section className={card}>
          <h2 className="text-lg font-semibold">Recent sessions</h2>
          {dashboard?.recentSessions.length ? (
            <ul className="mt-3 grid gap-2">
              {dashboard.recentSessions.map((session) => (
                <li key={session.id} className="rounded-lg border border-line bg-card p-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="font-medium">{session.gameName}</span>
                    <span className="text-xs text-dim">{formatDuration(session.durationSeconds)}</span>
                  </div>
                  <p className="mt-1 text-xs text-dim">
                    {new Date(session.startedAtUnixMs).toLocaleString()} ·{" "}
                    {session.status === "observedExit"
                      ? "Process exit observed"
                      : "Tracking interrupted; unobserved time excluded"}
                  </p>
                </li>
              ))}
            </ul>
          ) : (
            <p className="mt-3 text-sm text-dim">Session history will appear after a verified game process is observed.</p>
          )}
        </section>

        <section className={card}>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="text-lg font-semibold">Monitor settings</h2>
              <p className="mt-1 text-xs text-dim">Polling and history sampling are separate.</p>
            </div>
            {configSaving && <span role="status" className="text-xs text-dim">Saving…</span>}
          </div>
          <div className="mt-4 grid gap-3 sm:grid-cols-2">
            <label className="grid gap-1.5 text-sm">
              Polling interval
              <select
                className="min-h-11 rounded-lg border border-line bg-base px-3"
                value={config.pollingIntervalSeconds}
                disabled={!isDesktop || configSaving}
                onChange={(event) => {
                  const pollingIntervalSeconds = Number(event.currentTarget.value);
                  onConfigChange({
                    ...config,
                    pollingIntervalSeconds,
                    historySampleIntervalSeconds: Math.max(
                      config.historySampleIntervalSeconds,
                      pollingIntervalSeconds,
                    ),
                  });
                }}
              >
                {[2, 3, 5, 10].map((value) => (
                  <option key={value} value={value}>{value} seconds</option>
                ))}
              </select>
            </label>
            <label className="grid gap-1.5 text-sm">
              History sample interval
              <select
                className="min-h-11 rounded-lg border border-line bg-base px-3"
                value={config.historySampleIntervalSeconds}
                disabled={!isDesktop || configSaving}
                onChange={(event) =>
                  onConfigChange({
                    ...config,
                    historySampleIntervalSeconds: Number(event.currentTarget.value),
                  })
                }
              >
                {[5, 10, 15, 30, 60]
                  .filter((value) => value >= config.pollingIntervalSeconds)
                  .map((value) => (
                    <option key={value} value={value}>{value} seconds</option>
                  ))}
              </select>
            </label>
          </div>
          <p className="mt-3 text-xs text-dim">
            CPU usage is sampled on each poll. History is capped at 20,160 local samples and pruned after 7 days.
          </p>
        </section>
      </div>

      <section className={card}>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-lg font-semibold">Background processes</h2>
            <p className="mt-1 text-xs text-dim">Top measured CPU consumers outside matched game processes; no commands or memory are inspected.</p>
          </div>
          {dashboard && (
            <span className="text-xs text-dim">
              {dashboard.processSnapshot.unmatchedProcessCount} unmatched process
              {dashboard.processSnapshot.unmatchedProcessCount === 1 ? "" : "s"}
              {dashboard.processSnapshot.pathUnavailableProcessCount > 0 &&
                ` · ${dashboard.processSnapshot.pathUnavailableProcessCount} process path${dashboard.processSnapshot.pathUnavailableProcessCount === 1 ? "" : "s"} unavailable`}
            </span>
          )}
        </div>
        {dashboard?.processSnapshot.backgroundApplications.length ? (
          <ul className="mt-3 grid gap-2 sm:grid-cols-2">
            {dashboard.processSnapshot.backgroundApplications.map((process) => (
              <li key={process.processId} className="min-w-0 rounded-lg border border-line bg-card p-3">
                <div className="flex items-center justify-between gap-2">
                  <span className="truncate font-medium" title={process.name}>{process.name}</span>
                  <span className="shrink-0 rounded bg-raised px-1.5 py-1 text-[11px] text-dim">
                    {process.knownApplication ? "Library app" : "Unmatched"}
                  </span>
                </div>
                <p className="mt-1 text-xs text-dim">
                  PID {process.processId} · {formatPercent(process.cpuUsagePercent)} CPU ·{" "}
                  {formatBytes(process.memoryBytes)} RAM
                </p>
                <p className="mt-1 truncate text-xs text-dim" title={process.executablePath ?? undefined}>
                  {process.executablePath ?? "Executable path unavailable"}
                </p>
              </li>
            ))}
          </ul>
        ) : (
          <p className="mt-3 text-sm text-dim">
            {dashboard ? "No process details were exposed by the operating system." : "Process details are not loaded."}
          </p>
        )}
      </section>

      <section className={card}>
        <h2 className="text-lg font-semibold">Measured insights</h2>
        <p className="mt-1 text-xs text-dim">Suggestions are informational. ELQYRO does not terminate processes or change system settings.</p>
        {dashboard?.insights.length ? (
          <ul className="mt-3 grid gap-2 lg:grid-cols-2">
            {dashboard.insights.map((insight) => (
              <li key={insight.id} className="rounded-lg border border-line bg-card p-3">
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <h3 className="font-medium">{insight.observation}</h3>
                  <span
                    className={`rounded px-1.5 py-1 text-xs font-semibold ${
                      insight.severity === "critical"
                        ? "bg-[#ff657a]/10 text-[#ff95a4]"
                        : insight.severity === "warning"
                          ? "bg-[#ffbe69]/10 text-[#ffbe69]"
                          : "bg-raised text-dim"
                    }`}
                  >
                    {insight.severity}
                  </span>
                </div>
                <p className="mt-2 text-sm text-dim">{insight.supportingData}</p>
                <p className="mt-2 text-sm">{insight.suggestedAction}</p>
                <time className="mt-2 block text-xs text-dim" dateTime={new Date(insight.observedAtUnixMs).toISOString()}>
                  {new Date(insight.observedAtUnixMs).toLocaleTimeString()}
                </time>
              </li>
            ))}
          </ul>
        ) : (
          <p className="mt-3 text-sm text-dim">
            {dashboard
              ? "No threshold-based observations from the current measurements."
              : "Insights appear only after live measurements are available."}
          </p>
        )}
        {latest && (
          <p className="mt-3 text-xs text-dim">
            Latest recorded sample: {new Date(latest.sampledAtUnixMs).toLocaleString()}.
          </p>
        )}
      </section>
    </div>
  );
}
