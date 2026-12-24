import { invoke } from "@tauri-apps/api/core";

export type ObsConnectionState =
  | "disconnected"
  | "connecting"
  | "connected"
  | "authenticationFailed"
  | "obsUnavailable"
  | "reconnecting";

export type ObsConnectionInfo = {
  state: ObsConnectionState;
  host: string;
  port: number;
  remoteConnection: boolean;
  credentialSaved: boolean;
  obsVersion: string | null;
  websocketVersion: string | null;
  error: string | null;
};

export type ObsScene = { name: string; index: number | null };
export type ObsSceneSource = {
  sceneName: string;
  sceneItemId: number;
  name: string;
  sourceType: string | null;
  enabled: boolean | null;
};
export type ObsAudioInput = {
  name: string;
  sourceType: string | null;
  volumeMultiplier: number | null;
  volumeDb: number | null;
  muted: boolean | null;
  meterLevels: number[] | null;
};
export type ObsStreamStatus = {
  active: boolean;
  reconnecting: boolean | null;
  durationMilliseconds: number | null;
  bitrateKbps: number | null;
  droppedFrames: number | null;
  totalFrames: number | null;
  droppedFramePercent: number | null;
  congestionPercent: number | null;
  destinationHost: string | null;
};
export type ObsRecordingStatus = {
  active: boolean;
  paused: boolean | null;
  durationMilliseconds: number | null;
  outputPath: string | null;
};
export type StreamStudioSnapshot = {
  connection: ObsConnectionInfo;
  currentScene: string | null;
  scenes: ObsScene[] | null;
  sources: ObsSceneSource[] | null;
  audioInputs: ObsAudioInput[] | null;
  stream: ObsStreamStatus | null;
  recording: ObsRecordingStatus | null;
  updatedAtUnixMs: number | null;
};

export type StreamProfile = {
  id: string;
  name: string;
  title: string;
  description: string;
  targetPlatform: string;
  resolution: string;
  frameRate: number;
  encoder: string;
  recordingLocation: string;
  recordingFormat: string;
  recordingQuality: string;
  filenamePattern: string;
  updatedAtUnixMs: number;
};

export const defaultObsSettings: ObsConnectionInfo = {
  state: "disconnected",
  host: "127.0.0.1",
  port: 4455,
  remoteConnection: false,
  credentialSaved: false,
  obsVersion: null,
  websocketVersion: null,
  error: null,
};

export function getObsConnectionPresentation(state: ObsConnectionState): {
  label: string;
  tone: "live" | "warning" | "error" | "neutral";
} {
  switch (state) {
    case "connected":
      return { label: "Connected", tone: "live" };
    case "connecting":
      return { label: "Connecting", tone: "warning" };
    case "reconnecting":
      return { label: "Reconnecting", tone: "warning" };
    case "authenticationFailed":
      return { label: "Authentication failed", tone: "error" };
    case "obsUnavailable":
      return { label: "OBS unavailable", tone: "error" };
    case "disconnected":
      return { label: "Disconnected", tone: "neutral" };
  }
}

export async function fetchObsConnectionInfo(): Promise<ObsConnectionInfo> {
  return invoke<ObsConnectionInfo>("get_stream_studio_settings");
}

export async function connectObs(
  settings: Pick<ObsConnectionInfo, "host" | "port"> & { allowRemote: boolean },
  password: string,
  rememberPassword: boolean,
): Promise<ObsConnectionInfo> {
  return invoke<ObsConnectionInfo>("connect_obs", {
    settings: { ...settings, credentialSaved: false },
    password: password || null,
    rememberPassword,
  });
}

export async function disconnectObs(): Promise<ObsConnectionInfo> {
  return invoke<ObsConnectionInfo>("disconnect_obs");
}

export async function fetchStreamStudioSnapshot(): Promise<StreamStudioSnapshot> {
  return invoke<StreamStudioSnapshot>("get_stream_studio_snapshot");
}

export async function startObsStream(): Promise<void> {
  return invoke<void>("start_obs_stream");
}

export async function stopObsStream(): Promise<void> {
  return invoke<void>("stop_obs_stream");
}

export async function startObsRecording(): Promise<void> {
  return invoke<void>("start_obs_recording");
}

export async function stopObsRecording(): Promise<void> {
  return invoke<void>("stop_obs_recording");
}

export async function pauseObsRecording(): Promise<void> {
  return invoke<void>("pause_obs_recording");
}

export async function resumeObsRecording(): Promise<void> {
  return invoke<void>("resume_obs_recording");
}

export async function switchObsScene(sceneName: string): Promise<void> {
  return invoke<void>("switch_obs_scene", { sceneName });
}

export async function fetchObsSceneSources(sceneName: string): Promise<ObsSceneSource[]> {
  return invoke<ObsSceneSource[]>("get_obs_scene_sources", { sceneName });
}

export async function setObsSceneSourceEnabled(
  sceneName: string,
  sceneItemId: number,
  enabled: boolean,
): Promise<void> {
  return invoke<void>("set_obs_scene_source_enabled", { sceneName, sceneItemId, enabled });
}

export async function setObsInputMuted(inputName: string, muted: boolean): Promise<void> {
  return invoke<void>("set_obs_input_muted", { inputName, muted });
}

export async function setObsInputVolume(inputName: string, volumeMultiplier: number): Promise<void> {
  return invoke<void>("set_obs_input_volume", { inputName, volumeMultiplier });
}

export async function fetchStreamProfiles(): Promise<StreamProfile[]> {
  return invoke<StreamProfile[]>("list_stream_profiles");
}

export async function saveStreamProfile(profile: StreamProfile): Promise<void> {
  return invoke<void>("save_stream_profile", { profile });
}

export async function deleteStreamProfile(id: string): Promise<void> {
  return invoke<void>("delete_stream_profile", { id });
}

export function formatObsDuration(milliseconds: number | null): string {
  if (milliseconds === null || !Number.isFinite(milliseconds) || milliseconds < 0) {
    return "Unavailable";
  }
  const totalSeconds = Math.floor(milliseconds / 1000);
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  return [hours, minutes, seconds].map((part) => String(part).padStart(2, "0")).join(":");
}

export function formatObsMetric(value: number | null, suffix: string): string {
  if (value === null || !Number.isFinite(value) || value < 0) return "Unavailable";
  return `${value.toLocaleString(undefined, { maximumFractionDigits: 1 })} ${suffix}`;
}
