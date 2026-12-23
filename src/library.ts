import { invoke } from "@tauri-apps/api/core";

export type LibraryKind = "application" | "game";
export type ApplicationCategory = "general" | "game" | "creator" | "launcher";
export type InstallationStatus = "verified" | "metadataOnly" | "shortcutOnly";

export type LibraryItem = {
  id: string;
  kind: LibraryKind;
  name: string;
  category: ApplicationCategory;
  source: string;
  sourceKey: string;
  installPath: string | null;
  executablePath: string | null;
  installationStatus: InstallationStatus;
  isCustom: boolean;
  favorite: boolean;
  launchable: boolean;
  playtimeMinutes: number | null;
  lastPlayedAtUnixMs: number | null;
};

export type DiscoveryResponse = {
  items: LibraryItem[];
  warnings: string[];
  refreshedAtUnixMs: number;
};

export type SmartMode = {
  id: string;
  name: string;
  itemIds: string[];
  enabled: boolean;
  updatedAtUnixMs: number;
};

export type ModeRunReport = {
  modeId: string;
  outcomes: Array<{
    itemId: string;
    processId: number | null;
    error: string | null;
  }>;
};

export type UserPreferences = {
  accent: string | null;
  layout: string | null;
  sidebarCollapsed: boolean | null;
  gameView: string | null;
  notifications: boolean | null;
};

export type GameEntry = {
  id: string;
  name: string;
  publisher: string;
  path: string;
  hours: number | null;
  last: number | null;
  installed: boolean;
  favourite: boolean;
  launchable: boolean;
  installationStatus: InstallationStatus;
  source: string;
};

export type DesktopAppEntry = {
  id: string;
  name: string;
  category: string;
  path: string;
  icon: string;
  color: string;
  favourite: boolean;
  launchable: boolean;
  installationStatus: InstallationStatus;
  source: string;
};

export function toGameEntry(item: LibraryItem, nowUnixMs = Date.now()): GameEntry {
  return {
    id: item.id,
    name: item.name,
    publisher: item.source,
    path: item.installPath ?? "",
    hours: item.playtimeMinutes === null ? null : item.playtimeMinutes / 60,
    last:
      item.lastPlayedAtUnixMs === null
        ? null
        : Math.max(0, Math.floor((nowUnixMs - item.lastPlayedAtUnixMs) / 86_400_000)),
    installed: item.installationStatus === "verified",
    favourite: item.favorite,
    launchable: item.launchable,
    installationStatus: item.installationStatus,
    source: item.source,
  };
}

export function toDesktopAppEntry(item: LibraryItem): DesktopAppEntry {
  const categoryPresentation: Record<
    ApplicationCategory,
    { label: string; icon: string; color: string }
  > = {
    general: { label: "Application", icon: "apps", color: "#a594ff" },
    game: { label: "Game", icon: "game", color: "#6aa7ff" },
    creator: { label: "Creator", icon: "spark", color: "#d8a2ff" },
    launcher: { label: "Launcher", icon: "apps", color: "#ffbe69" },
  };
  const presentation = categoryPresentation[item.category];
  return {
    id: item.id,
    name: item.name,
    category: presentation.label,
    path: item.installPath ?? "",
    icon: presentation.icon,
    color: presentation.color,
    favourite: item.favorite,
    launchable: item.launchable,
    installationStatus: item.installationStatus,
    source: item.source,
  };
}

export function installationStatusLabel(status: InstallationStatus): string {
  switch (status) {
    case "verified":
      return "Installed · verified";
    case "metadataOnly":
      return "Registry metadata only";
    case "shortcutOnly":
      return "Shortcut found · target unavailable";
  }
}

export function describeLibraryAvailability(
  isDesktop: boolean,
  error: string | null,
  isLoading: boolean,
): string | null {
  if (!isDesktop) return "Open the ELQYRO desktop application to discover local applications and games.";
  if (isLoading) return "Discovering installed applications and games…";
  if (error) return error;
  return null;
}

export function refreshApplications(): Promise<DiscoveryResponse> {
  return invoke<DiscoveryResponse>("refresh_applications");
}

export function refreshGames(): Promise<DiscoveryResponse> {
  return invoke<DiscoveryResponse>("refresh_games");
}

export function addCustomApplication(path: string): Promise<LibraryItem> {
  return invoke<LibraryItem>("add_custom_application", { path });
}

export function addCustomGameDirectory(path: string): Promise<LibraryItem[]> {
  return invoke<LibraryItem[]>("add_custom_game_directory", { path });
}

export function setLibraryFavorite(itemId: string, favorite: boolean): Promise<void> {
  return invoke<void>("set_library_favorite", { itemId, favorite });
}

export function launchApplication(itemId: string): Promise<{ processId: number }> {
  return invoke<{ processId: number }>("launch_application", { itemId });
}

export function getSmartModes(): Promise<SmartMode[]> {
  return invoke<SmartMode[]>("get_smart_modes");
}

export function saveSmartMode(modeId: string, itemIds: string[]): Promise<void> {
  return invoke<void>("save_smart_mode", { modeId, itemIds });
}

export function runSmartMode(modeId: string): Promise<ModeRunReport> {
  return invoke<ModeRunReport>("run_smart_mode", { modeId });
}

export function getUserPreferences(): Promise<UserPreferences> {
  return invoke<UserPreferences>("get_user_preferences");
}

export function saveUserPreferences(preferences: UserPreferences): Promise<void> {
  return invoke<void>("save_user_preferences", { preferences });
}
