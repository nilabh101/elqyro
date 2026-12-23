import { invoke } from "@tauri-apps/api/core";
import type { GpuInformation, SystemSnapshot } from "./systemInfo";

export type MonitoringConfig = {
  pollingIntervalSeconds: number;
  historySampleIntervalSeconds: number;
};

export type RunningGameProcess = {
  gameId: string;
  gameName: string;
  processId: number;
  processStartedAtUnixMs: number | null;
  executablePath: string | null;
  matchedBy: "executablePath" | "installDirectory" | string;
  cpuUsagePercent: number | null;
  memoryBytes: number;
};

export type BackgroundProcess = {
  name: string;
  processId: number;
  executablePath: string | null;
  cpuUsagePercent: number | null;
  memoryBytes: number;
  knownApplication: boolean;
};

export type ProcessSnapshot = {
  runningGames: RunningGameProcess[];
  backgroundApplications: BackgroundProcess[];
  unmatchedProcessCount: number;
  pathUnavailableProcessCount: number;
  refreshedAtUnixMs: number;
};

export type GameSession = {
  id: string;
  gameId: string;
  gameName: string;
  startedAtUnixMs: number;
  endedAtUnixMs: number | null;
  durationSeconds: number;
  status: "active" | "observedExit" | "trackingInterrupted";
  startSource: "processStart" | "firstObserved";
  processIds: number[];
  executablePaths: string[];
};

export type SessionEvent = {
  eventType: GameSession["status"];
  sessionId: string;
  gameName: string;
  occurredAtUnixMs: number;
};

export type MostPlayedGame = {
  gameId: string;
  gameName: string;
  trackedSeconds: number;
};

export type PlaytimeSummary = {
  trackedSeconds: number;
  todaySeconds: number;
  weekSeconds: number;
  mostPlayedGames: MostPlayedGame[];
};

export type NetworkThroughput = {
  downloadBytesPerSecond: number | null;
  uploadBytesPerSecond: number | null;
  interfaces: {
    name: string;
    downloadBytesPerSecond: number | null;
    uploadBytesPerSecond: number | null;
    trafficObserved: boolean;
  }[];
};

export type PerformanceSample = {
  sampledAtUnixMs: number;
  cpuUsagePercent: number | null;
  gpuUsagePercent: number | null;
  memoryUsagePercent: number | null;
  gpuMemoryUsedBytes: number | null;
  gpuMemoryTotalBytes: number | null;
  gpuTemperatureCelsius: number | null;
  downloadBytesPerSecond: number | null;
  uploadBytesPerSecond: number | null;
};

export type PerformanceHistory = {
  samples: PerformanceSample[];
  collectionStartedAtUnixMs: number | null;
};

export type GamingInsight = {
  id: string;
  observation: string;
  supportingData: string;
  severity: "information" | "warning" | "critical";
  observedAtUnixMs: number;
  suggestedAction: string;
  actionType: "informational";
};

export type GamingDashboardData = {
  systemSnapshot: SystemSnapshot;
  gpuInformation: GpuInformation;
  processSnapshot: ProcessSnapshot;
  networkThroughput: NetworkThroughput;
  activeSessions: GameSession[];
  recentSessions: GameSession[];
  playtime: PlaytimeSummary;
  performanceHistory: PerformanceHistory;
  insights: GamingInsight[];
  sessionEvents: SessionEvent[];
  monitoringConfig: MonitoringConfig;
};

export type GamingMonitorState =
  | { status: "loading" }
  | { status: "browser" }
  | { status: "live"; dashboard: GamingDashboardData }
  | { status: "error"; message: string };

export function getGamingMonitorPresentation(state: GamingMonitorState): {
  badge: string;
  message: string;
} {
  switch (state.status) {
    case "loading":
      return { badge: "Loading", message: "Starting local gaming monitor…" };
    case "browser":
      return {
        badge: "Desktop only",
        message:
          "Open the ELQYRO desktop application to access live performance monitoring, process detection, sessions, and history.",
      };
    case "error":
      return { badge: "Unavailable", message: `Gaming monitor update failed: ${state.message}` };
    case "live":
      return { badge: "LIVE", message: "Live host data; unsupported sensors remain unavailable." };
  }
}

export async function fetchGamingDashboard(): Promise<GamingDashboardData> {
  return invoke<GamingDashboardData>("get_gaming_dashboard");
}

export async function fetchMonitoringConfig(): Promise<MonitoringConfig> {
  return invoke<MonitoringConfig>("get_monitoring_config");
}

export async function saveMonitoringConfig(config: MonitoringConfig): Promise<void> {
  return invoke<void>("save_monitoring_config", { config });
}

export function formatDuration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return "Unavailable";
  const totalMinutes = Math.floor(seconds / 60);
  const hours = Math.floor(totalMinutes / 60);
  const minutes = totalMinutes % 60;
  if (hours > 0) return `${hours}h ${minutes}m`;
  return `${totalMinutes}m`;
}

export function formatBytesPerSecond(value: number | null): string {
  if (value === null || !Number.isFinite(value) || value < 0) return "Unavailable";
  if (value >= 1024 * 1024) return `${(value / 1024 / 1024).toFixed(1)} MiB/s`;
  if (value >= 1024) return `${(value / 1024).toFixed(1)} KiB/s`;
  return `${value.toFixed(0)} B/s`;
}

export function createChartPath(
  values: readonly (number | null)[],
  maximum: number,
  width = 600,
  height = 150,
): string {
  if (values.length === 0 || !Number.isFinite(maximum) || maximum <= 0) return "";
  const denominator = Math.max(values.length - 1, 1);
  let drawing = false;
  return values.reduce((path, value, index) => {
    if (value === null || !Number.isFinite(value)) {
      drawing = false;
      return path;
    }
    const x = (index / denominator) * width;
    const y = height - (Math.min(maximum, Math.max(0, value)) / maximum) * height;
    const command = `${drawing ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`;
    drawing = true;
    return path ? `${path} ${command}` : command;
  }, "");
}

export function createChartPoint(
  values: readonly (number | null)[],
  maximum: number,
  width = 600,
  height = 150,
): { x: number; y: number } | null {
  if (values.length === 0 || maximum <= 0) return null;
  let index = -1;
  for (let cursor = values.length - 1; cursor >= 0; cursor -= 1) {
    const value = values[cursor];
    if (value !== null && value !== undefined && Number.isFinite(value)) {
      index = cursor;
      break;
    }
  }
  if (index < 0) return null;
  const value = values[index];
  if (value === null || value === undefined) return null;
  return {
    x: (index / Math.max(values.length - 1, 1)) * width,
    y: height - (Math.min(maximum, Math.max(0, value)) / maximum) * height,
  };
}
