import assert from "node:assert/strict";
import test from "node:test";
import {
  formatBytes,
  formatPercent,
  getPrimaryGpuAdapter,
  getTelemetryPresentation,
  type GpuInformation,
  type SystemSnapshot,
  type TelemetryState,
} from "./systemInfo.ts";

const snapshot: SystemSnapshot = {
  operatingSystemName: "Windows",
  operatingSystemVersion: "11",
  hostname: null,
  architecture: "x86_64",
  cpuModel: "Detected processor",
  logicalProcessorCount: 8,
  physicalCoreCount: 4,
  cpuUsagePercent: null,
  cpuCores: [],
  totalMemoryBytes: 16 * 1024 ** 3,
  usedMemoryBytes: 8 * 1024 ** 3,
  availableMemoryBytes: 8 * 1024 ** 3,
  memoryUsagePercent: 50,
  disks: [],
  networkInterfaces: [],
  refreshedAtUnixMs: 1,
};

test("telemetry presentation distinguishes loading, live, browser and error states", () => {
  const states: TelemetryState[] = [
    { status: "loading" },
    { status: "browser" },
    { status: "live", snapshot, gpu: null, gpuError: null },
    { status: "error", message: "permission denied" },
  ];

  assert.deepEqual(getTelemetryPresentation(states[0]), {
    badge: "Loading",
    message: "Detecting device information…",
  });
  assert.deepEqual(getTelemetryPresentation(states[1]), {
    badge: "Unavailable",
    message: "Open the ELQYRO desktop application to access device telemetry.",
  });
  assert.deepEqual(getTelemetryPresentation(states[2]), { badge: "LIVE", message: null });
  assert.deepEqual(getTelemetryPresentation(states[3]), {
    badge: "Unavailable",
    message: "Could not read device information: permission denied",
  });
});

test("metric formatting handles zero, unavailable, and unit boundaries", () => {
  assert.equal(formatBytes(0), "0 B");
  assert.equal(formatBytes(1024 ** 2), "1.0 MiB");
  assert.equal(formatBytes(null), "Unavailable");
  assert.equal(formatPercent(null), "Unavailable");
  assert.equal(formatPercent(55.2), "55%");
});

test("GPU overview prefers an adapter with real telemetry", () => {
  const gpu: GpuInformation = {
    identificationAvailable: true,
    telemetryAvailable: true,
    telemetryStatus: "available",
    unavailableReason: null,
    adapters: [
      {
        name: "Integrated adapter",
        driverVersion: null,
        utilizationPercent: null,
        dedicatedMemoryUsedBytes: null,
        dedicatedMemoryTotalBytes: null,
        sharedMemoryUsedBytes: null,
        temperatureCelsius: null,
      },
      {
        name: "Telemetry adapter",
        driverVersion: "1.0",
        utilizationPercent: 31,
        dedicatedMemoryUsedBytes: 604 * 1024 ** 2,
        dedicatedMemoryTotalBytes: 6144 * 1024 ** 2,
        sharedMemoryUsedBytes: null,
        temperatureCelsius: 53,
      },
    ],
  };

  assert.equal(getPrimaryGpuAdapter(gpu)?.name, "Telemetry adapter");
  assert.equal(getPrimaryGpuAdapter(null), null);
});
