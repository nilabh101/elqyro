import { invoke, isTauri } from "@tauri-apps/api/core";

export type DiskVolume = {
  name: string;
  mountPoint: string;
  totalBytes: number;
  availableBytes: number;
  usedBytes: number;
  usagePercent: number | null;
};

export type SystemSnapshot = {
  operatingSystemName: string | null;
  operatingSystemVersion: string | null;
  hostname: string | null;
  architecture: string;
  cpuModel: string | null;
  logicalProcessorCount: number | null;
  physicalCoreCount: number | null;
  cpuUsagePercent: number | null;
  cpuCores: { index: number; name: string | null; usagePercent: number | null }[];
  totalMemoryBytes: number;
  usedMemoryBytes: number;
  availableMemoryBytes: number;
  memoryUsagePercent: number | null;
  disks: DiskVolume[];
  networkInterfaces: NetworkInterface[];
  refreshedAtUnixMs: number;
};

export type NetworkInterface = {
  name: string;
  receivedBytes: number;
  transmittedBytes: number;
};

export type PlatformInfo = {
  operatingSystemName: string | null;
  operatingSystemVersion: string | null;
  hostname: string | null;
  architecture: string;
};

export type GpuAdapter = {
  name: string;
  driverVersion: string | null;
  utilizationPercent: number | null;
  dedicatedMemoryUsedBytes: number | null;
  dedicatedMemoryTotalBytes: number | null;
  sharedMemoryUsedBytes: number | null;
  temperatureCelsius: number | null;
};

export type GpuInformation = {
  identificationAvailable: boolean;
  telemetryAvailable: boolean;
  telemetryStatus: "available" | "unsupported" | "unavailable" | "permissionDenied";
  adapters: GpuAdapter[];
  unavailableReason: string | null;
};

export function getPrimaryGpuAdapter(gpu: GpuInformation | null): GpuAdapter | null {
  if (!gpu?.adapters.length) return null;
  return (
    gpu.adapters.find(
      (adapter) =>
        adapter.utilizationPercent !== null ||
        adapter.dedicatedMemoryUsedBytes !== null ||
        adapter.dedicatedMemoryTotalBytes !== null ||
        adapter.temperatureCelsius !== null,
    ) ?? gpu.adapters[0]
  );
}

export type TelemetryState =
  | { status: "loading" }
  | { status: "browser" }
  | { status: "live"; snapshot: SystemSnapshot; gpu: GpuInformation | null; gpuError: string | null }
  | { status: "error"; message: string };

export function getTelemetryPresentation(state: TelemetryState): {
  badge: string;
  message: string | null;
} {
  switch (state.status) {
    case "loading":
      return { badge: "Loading", message: "Detecting device information…" };
    case "browser":
      return {
        badge: "Unavailable",
        message: "Open the ELQYRO desktop application to access device telemetry.",
      };
    case "error":
      return { badge: "Unavailable", message: `Could not read device information: ${state.message}` };
    case "live":
      return { badge: "LIVE", message: null };
  }
}

export function isDesktopRuntime(): boolean {
  return isTauri();
}

export async function fetchSystemSnapshot(): Promise<SystemSnapshot> {
  return invoke<SystemSnapshot>("get_system_snapshot");
}

export async function fetchGpuInformation(): Promise<GpuInformation> {
  return invoke<GpuInformation>("get_gpu_information");
}

export async function fetchPlatformInfo(): Promise<PlatformInfo> {
  return invoke<PlatformInfo>("get_platform_info");
}

export function formatBytes(bytes: number | null): string {
  if (bytes === null || !Number.isFinite(bytes) || bytes < 0) return "Unavailable";
  if (bytes === 0) return "0 B";
  const units = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"] as const;
  const index = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const value = bytes / 1024 ** index;
  const digits = index === 0 || value >= 100 ? 0 : 1;
  return `${value.toFixed(digits)} ${units[index]}`;
}

export function formatPercent(value: number | null): string {
  return value === null || !Number.isFinite(value) ? "Unavailable" : `${value.toFixed(0)}%`;
}
