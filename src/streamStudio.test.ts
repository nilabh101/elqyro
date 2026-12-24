import assert from "node:assert/strict";
import test from "node:test";
import {
  defaultObsSettings,
  formatObsDuration,
  formatObsMetric,
  getObsConnectionPresentation,
  type ObsConnectionState,
} from "./streamStudio.ts";

test("connection presentation keeps every OBS state distinct", () => {
  const states: ObsConnectionState[] = [
    "disconnected",
    "connecting",
    "connected",
    "authenticationFailed",
    "obsUnavailable",
    "reconnecting",
  ];
  assert.deepEqual(states.map(getObsConnectionPresentation).map(({ label }) => label), [
    "Disconnected",
    "Connecting",
    "Connected",
    "Authentication failed",
    "OBS unavailable",
    "Reconnecting",
  ]);
  assert.equal(defaultObsSettings.host, "127.0.0.1");
  assert.equal(defaultObsSettings.port, 4455);
});

test("OBS metric formatters render unavailable values without fabricated zeroes", () => {
  assert.equal(formatObsDuration(null), "Unavailable");
  assert.equal(formatObsDuration(3_723_000), "01:02:03");
  assert.equal(formatObsMetric(null, "kbps"), "Unavailable");
  assert.equal(formatObsMetric(0, "frames"), "0 frames");
});
