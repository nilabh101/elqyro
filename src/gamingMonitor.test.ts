import assert from "node:assert/strict";
import test from "node:test";
import {
  createChartPath,
  createChartPoint,
  formatBytesPerSecond,
  formatDuration,
  getGamingMonitorPresentation,
  type GamingMonitorState,
} from "./gamingMonitor.ts";

test("monitor presentation distinguishes loading, desktop-only, live and failed states", () => {
  const states: GamingMonitorState[] = [
    { status: "loading" },
    { status: "browser" },
    {
      status: "error",
      message: "process access unavailable",
    },
  ];
  assert.equal(getGamingMonitorPresentation(states[0]).badge, "Loading");
  assert.match(getGamingMonitorPresentation(states[1]).message, /desktop application/);
  assert.match(getGamingMonitorPresentation(states[2]).message, /process access unavailable/);
});

test("charts retain unavailable gaps instead of drawing false zero values", () => {
  assert.equal(
    createChartPath([20, null, 40], 100, 100, 100),
    "M0.0 80.0 M100.0 60.0",
  );
  assert.equal(createChartPath([null, Number.NaN], 100), "");
  assert.deepEqual(createChartPoint([null, 50], 100, 100, 100), { x: 100, y: 50 });
  assert.equal(createChartPoint([null, null], 100), null);
});

test("duration and throughput formatting preserve unavailable values", () => {
  assert.equal(formatDuration(3661), "1h 1m");
  assert.equal(formatDuration(-1), "Unavailable");
  assert.equal(formatBytesPerSecond(0), "0 B/s");
  assert.equal(formatBytesPerSecond(1024), "1.0 KiB/s");
  assert.equal(formatBytesPerSecond(null), "Unavailable");
});
