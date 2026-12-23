import { useState, type ReactNode } from "react";
import {
  formatBytes,
  formatPercent,
  getPrimaryGpuAdapter,
  getTelemetryPresentation,
  type GpuInformation,
  type SystemSnapshot,
  type TelemetryState,
} from "../systemInfo";

const cardClass = "min-w-0 rounded-[11px] border border-line bg-card p-2.5";

function MetricCard({
  title,
  value,
  detail,
  color,
  percent,
}: {
  title: string;
  value: string;
  detail: string;
  color: string;
  percent: number | null;
}) {
  return (
    <article className={cardClass}>
      <div className="flex items-center gap-1.5 text-sm font-medium text-dim">
        <span className="size-2 rounded-full" style={{ backgroundColor: color }} />
        {title}
      </div>
      <p className="mt-1 truncate text-[19px] leading-6 font-semibold tracking-tight" title={value}>
        {value}
      </p>
      <p className="mt-0.5 truncate text-xs text-dim" title={detail}>
        {detail}
      </p>
      <div
        role={percent === null ? undefined : "progressbar"}
        aria-label={percent === null ? undefined : `${title} usage`}
        aria-valuenow={percent ?? undefined}
        aria-valuemin={percent === null ? undefined : 0}
        aria-valuemax={percent === null ? undefined : 100}
        className="mt-2 h-[3px] rounded-full bg-line"
      >
        {percent !== null && (
          <div
            className="h-full rounded-full"
            style={{ width: `${Math.min(100, Math.max(0, percent))}%`, backgroundColor: color }}
          />
        )}
      </div>
    </article>
  );
}

function GpuCard({ gpu }: { gpu: GpuInformation | null }) {
  const first = getPrimaryGpuAdapter(gpu);
  const usage = first?.utilizationPercent ?? null;
  const detail = first
    ? [
        usage === null ? "Live usage unavailable" : `${formatPercent(usage)} utilization`,
        first.temperatureCelsius === null ? null : `${first.temperatureCelsius} °C`,
        first.dedicatedMemoryUsedBytes === null || first.dedicatedMemoryTotalBytes === null
          ? null
          : `${formatBytes(first.dedicatedMemoryUsedBytes)} / ${formatBytes(first.dedicatedMemoryTotalBytes)}`,
      ]
        .filter(Boolean)
        .join(" · ")
    : gpu?.unavailableReason ?? "GPU identification unavailable";

  return (
    <MetricCard
      title="GPU"
      value={first?.name ?? (gpu ? "Unavailable" : "Detecting…")}
      detail={detail}
      color="#6aa7ff"
      percent={usage}
    />
  );
}

function DataLine({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-wrap justify-between gap-x-3 gap-y-1 border-b border-line py-2 last:border-b-0">
      <dt className="text-dim">{label}</dt>
      <dd className="max-w-[70%] break-all text-right">{children}</dd>
    </div>
  );
}

function DeviceDetails({
  snapshot,
  gpu,
  onClose,
}: {
  snapshot: SystemSnapshot | null;
  gpu: GpuInformation | null;
  onClose: () => void;
}) {
  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Device information"
      className="fixed inset-0 z-30 grid place-items-center bg-black/70 p-4"
      onClick={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <section className="max-h-[85vh] w-full max-w-xl overflow-y-auto rounded-2xl border border-line bg-panel p-5 shadow-2xl">
        <div className="mb-4 flex items-center justify-between gap-3">
          <h2 className="text-xl font-semibold">Device information</h2>
          <button
            type="button"
            onClick={onClose}
            className="min-h-11 rounded-lg border border-line px-3 text-dim hover:bg-card hover:text-ink"
          >
            Close
          </button>
        </div>
        {snapshot ? (
          <>
            <dl className="divide-y divide-line">
              <DataLine label="Operating system">
                {[snapshot.operatingSystemName, snapshot.operatingSystemVersion].filter(Boolean).join(" ") ||
                  "Unavailable"}
              </DataLine>
              <DataLine label="Hostname">{snapshot.hostname ?? "Unavailable"}</DataLine>
              <DataLine label="CPU">{snapshot.cpuModel ?? "Unavailable"}</DataLine>
              <DataLine label="Logical processors">
                {snapshot.logicalProcessorCount ?? "Unavailable"}
              </DataLine>
              <DataLine label="Physical cores">{snapshot.physicalCoreCount ?? "Unavailable"}</DataLine>
              <DataLine label="CPU utilization">{formatPercent(snapshot.cpuUsagePercent)}</DataLine>
              {snapshot.cpuCores.map((core) => (
                <DataLine key={core.index} label={`Core ${core.index + 1}`}>
                  {formatPercent(core.usagePercent)}
                </DataLine>
              ))}
              <DataLine label="Memory">
                {formatBytes(snapshot.usedMemoryBytes)} used of {formatBytes(snapshot.totalMemoryBytes)}
                {" · "}
                {formatBytes(snapshot.availableMemoryBytes)} available
              </DataLine>
            </dl>
            <h3 className="mt-5 mb-2 font-semibold">Graphics adapters</h3>
            {gpu?.adapters.length ? (
              <div className="grid gap-3">
                {gpu.adapters.map((adapter, index) => (
                  <dl key={`${adapter.name}-${index}`} className={`${cardClass} divide-y divide-line`}>
                    <DataLine label="Adapter">{adapter.name}</DataLine>
                          <DataLine label="Live metric status">{gpu?.telemetryStatus ?? "Unavailable"}</DataLine>
                    <DataLine label="Driver version">{adapter.driverVersion ?? "Unavailable"}</DataLine>
                    <DataLine label="Utilization">{formatPercent(adapter.utilizationPercent)}</DataLine>
                    <DataLine label="Dedicated memory">
                      {adapter.dedicatedMemoryUsedBytes === null
                        ? "Unavailable"
                        : `${formatBytes(adapter.dedicatedMemoryUsedBytes)} used of ${formatBytes(adapter.dedicatedMemoryTotalBytes)}`}
                    </DataLine>
                    <DataLine label="Shared GPU memory">
                      {adapter.sharedMemoryUsedBytes === null
                        ? "Not exposed by this adapter or driver"
                        : formatBytes(adapter.sharedMemoryUsedBytes)}
                    </DataLine>
                    <DataLine label="Temperature">
                      {adapter.temperatureCelsius === null ? "Unavailable" : `${adapter.temperatureCelsius} °C`}
                    </DataLine>
                  </dl>
                ))}
              </div>
            ) : (
              <p className="text-dim">
                {gpu?.unavailableReason ?? "GPU information is unavailable."}
                {gpu && <span className="ml-1">Status: {gpu.telemetryStatus}.</span>}
              </p>
            )}
            <h3 className="mt-5 mb-2 font-semibold">Disk volumes</h3>
            {snapshot.disks.length ? (
              <div className="grid gap-2">
                {snapshot.disks.map((disk) => (
                  <dl key={`${disk.name}-${disk.mountPoint}`} className={`${cardClass} divide-y divide-line`}>
                    <DataLine label="Volume">{disk.name || "Unnamed volume"}</DataLine>
                    <DataLine label="Mount point">{disk.mountPoint}</DataLine>
                    <DataLine label="Capacity">
                      {formatBytes(disk.usedBytes)} used of {formatBytes(disk.totalBytes)}
                    </DataLine>
                    <DataLine label="Available">{formatBytes(disk.availableBytes)}</DataLine>
                    <DataLine label="Usage">{formatPercent(disk.usagePercent)}</DataLine>
                  </dl>
                ))}
              </div>
            ) : (
              <p className="text-dim">No disk volumes were reported by the operating system.</p>
            )}
            <h3 className="mt-5 mb-2 font-semibold">Network interfaces</h3>
            {snapshot.networkInterfaces.length ? (
              <>
                <div className="grid gap-2">
                  {snapshot.networkInterfaces.map((network) => (
                    <dl key={network.name} className={`${cardClass} divide-y divide-line`}>
                      <DataLine label="Interface">{network.name}</DataLine>
                      <DataLine label="Received">{formatBytes(network.receivedBytes)}</DataLine>
                      <DataLine label="Transmitted">{formatBytes(network.transmittedBytes)}</DataLine>
                    </dl>
                  ))}
                </div>
                <p className="mt-2 text-xs text-dim">
                  Byte counters are cumulative since the operating system reset them; they are not transfer speeds.
                </p>
              </>
            ) : (
              <p className="text-dim">No network interfaces were reported by the operating system.</p>
            )}
            <p className="mt-4 text-xs text-dim">
              Last refreshed {new Date(snapshot.refreshedAtUnixMs).toLocaleString()}
            </p>
          </>
        ) : (
          <p role="status" className="text-dim">Device details are unavailable until a native snapshot is received.</p>
        )}
      </section>
    </div>
  );
}

export function HardwareOverview({
  state,
  refreshing,
  onRefresh,
}: {
  state: TelemetryState;
  refreshing: boolean;
  onRefresh: () => void;
}) {
  const [detailsOpen, setDetailsOpen] = useState(false);
  const snapshot = state.status === "live" ? state.snapshot : null;
  const gpu = state.status === "live" ? state.gpu : null;
  const totalDiskBytes = snapshot?.disks.reduce((total, disk) => total + disk.totalBytes, 0) ?? 0;
  const usedDiskBytes = snapshot?.disks.reduce((total, disk) => total + disk.usedBytes, 0) ?? 0;
  const diskPercent = totalDiskBytes > 0 ? (usedDiskBytes / totalDiskBytes) * 100 : null;
  const presentation = getTelemetryPresentation(state);

  return (
    <>
      <section className="rounded-[14px] border border-line bg-panel p-3.5">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-[16px] font-semibold tracking-tight">Hardware Overview</h2>
          <span
            className={`inline-flex items-center gap-1.5 rounded-md px-1.5 py-1 text-xs font-semibold ${
              state.status === "live" ? "bg-mint/10 text-mint" : "bg-raised text-dim"
            }`}
            aria-live="polite"
          >
            {state.status === "live" && <span className="size-1.5 rounded-full bg-mint" />}
            {presentation.badge}
          </span>
        </div>
        {state.status === "browser" ? (
          <div className={`${cardClass} grid gap-2`}>
            <p className="font-medium">{presentation.message}</p>
            <p className="text-xs text-dim">Browser preview cannot read this device’s hardware.</p>
          </div>
        ) : state.status === "error" ? (
          <div className={`${cardClass} grid gap-2`}>
            <p role="alert" className="text-sm text-[#ff95a4]">{presentation.message}</p>
            <button type="button" onClick={onRefresh} className="min-h-11 justify-self-start rounded-lg border border-line px-3 font-semibold hover:bg-raised">
              Retry
            </button>
          </div>
        ) : state.status === "loading" ? (
          <div role="status" className="grid grid-cols-2 gap-2.5">
            {["CPU", "GPU", "RAM", "Storage"].map((item) => (
              <article key={item} className={`${cardClass} animate-pulse`}>
                <p className="text-sm text-dim">{item}</p>
                <p className="mt-1 font-semibold">Detecting…</p>
              </article>
            ))}
          </div>
        ) : (
          <>
            <div className="grid grid-cols-2 gap-2.5">
              <MetricCard
                title="CPU"
                value={formatPercent(state.snapshot.cpuUsagePercent)}
                detail={`${state.snapshot.cpuModel ?? "Model unavailable"} · ${state.snapshot.logicalProcessorCount ?? "?"} logical processors`}
                color="#a594ff"
                percent={state.snapshot.cpuUsagePercent}
              />
              <GpuCard gpu={gpu} />
              <MetricCard
                title="RAM"
                value={`${formatBytes(state.snapshot.usedMemoryBytes)} used`}
                detail={`${formatBytes(state.snapshot.availableMemoryBytes)} available of ${formatBytes(state.snapshot.totalMemoryBytes)}`}
                color="#43d9a3"
                percent={state.snapshot.memoryUsagePercent}
              />
              <MetricCard
                title="Storage"
                value={diskPercent === null ? "Unavailable" : formatPercent(diskPercent)}
                detail={`${formatBytes(usedDiskBytes)} used of ${formatBytes(totalDiskBytes)}`}
                color="#ffbe69"
                percent={diskPercent}
              />
            </div>
            {state.gpuError && (
              <p className="mt-2 text-xs text-dim">GPU telemetry unavailable: {state.gpuError}</p>
            )}
            <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
              <p className="text-xs text-dim">
                {refreshing ? "Refreshing…" : `Updated ${new Date(state.snapshot.refreshedAtUnixMs).toLocaleTimeString()}`}
              </p>
              <div className="flex gap-2">
                <button type="button" onClick={onRefresh} className="min-h-11 rounded-lg border border-line px-3 text-sm font-medium hover:bg-raised">
                  Refresh
                </button>
                <button type="button" onClick={() => setDetailsOpen(true)} className="min-h-11 rounded-lg bg-raised px-3 text-sm font-semibold text-accent hover:bg-card">
                  Device details
                </button>
              </div>
            </div>
          </>
        )}
      </section>
      {detailsOpen && (
        <DeviceDetails snapshot={snapshot} gpu={gpu} onClose={() => setDetailsOpen(false)} />
      )}
    </>
  );
}

