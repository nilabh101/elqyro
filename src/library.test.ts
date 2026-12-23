import assert from "node:assert/strict";
import test from "node:test";
import {
  describeLibraryAvailability,
  installationStatusLabel,
  toDesktopAppEntry,
  toGameEntry,
  type LibraryItem,
} from "./library.ts";

const item: LibraryItem = {
  id: "steam-123",
  kind: "game",
  name: "Detected title",
  category: "game",
  source: "Steam",
  sourceKey: "steam:123",
  installPath: "C:\\Games\\Detected",
  executablePath: null,
  installationStatus: "verified",
  isCustom: false,
  favorite: true,
  launchable: true,
  playtimeMinutes: null,
  lastPlayedAtUnixMs: null,
};

test("library models preserve unavailable playtime instead of substituting zero", () => {
  const game = toGameEntry(item);
  assert.equal(game.installed, true);
  assert.equal(game.hours, null);
  assert.equal(game.last, null);
  assert.equal(game.launchable, true);
});

test("library application display uses discovered category and explicit install state", () => {
  const app = toDesktopAppEntry({ ...item, kind: "application", category: "creator" });
  assert.equal(app.name, "Detected title");
  assert.equal(app.category, "Creator");
  assert.equal(app.source, "Steam");
  assert.equal(installationStatusLabel("shortcutOnly"), "Shortcut found · target unavailable");
});

test("library states distinguish browser preview, loading and discovery failures", () => {
  assert.match(describeLibraryAvailability(false, null, false) ?? "", /desktop application/);
  assert.match(describeLibraryAvailability(true, null, true) ?? "", /Discovering/);
  assert.equal(describeLibraryAvailability(true, null, false), null);
  assert.equal(
    describeLibraryAvailability(true, "Registry access denied.", false),
    "Registry access denied.",
  );
});
