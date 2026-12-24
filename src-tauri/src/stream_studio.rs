use crate::models::ObsConnectionSettings;
use crate::obs_protocol::ObsClient;
use serde::Serialize;
use serde_json::{Value, json};
use std::net::IpAddr;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::{Mutex, MutexGuard};

const CREDENTIAL_SERVICE: &str = "com.elqyro.obs-websocket";
const RECONNECT_DELAY: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ObsConnectionState {
    #[default]
    Disconnected,
    Connecting,
    Connected,
    AuthenticationFailed,
    ObsUnavailable,
    Reconnecting,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsConnectionInfo {
    pub state: ObsConnectionState,
    pub host: String,
    pub port: u16,
    pub remote_connection: bool,
    pub credential_saved: bool,
    pub obs_version: Option<String>,
    pub websocket_version: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsScene {
    pub name: String,
    pub index: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsSceneSource {
    pub scene_name: String,
    pub scene_item_id: u64,
    pub name: String,
    pub source_type: Option<String>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsAudioInput {
    pub name: String,
    pub source_type: Option<String>,
    pub volume_multiplier: Option<f64>,
    pub volume_db: Option<f64>,
    pub muted: Option<bool>,
    pub meter_levels: Option<Vec<f64>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsStreamStatus {
    pub active: bool,
    pub reconnecting: Option<bool>,
    pub duration_milliseconds: Option<u64>,
    pub bitrate_kbps: Option<f64>,
    pub dropped_frames: Option<u64>,
    pub total_frames: Option<u64>,
    pub dropped_frame_percent: Option<f64>,
    pub congestion_percent: Option<f64>,
    pub destination_host: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsRecordingStatus {
    pub active: bool,
    pub paused: Option<bool>,
    pub duration_milliseconds: Option<u64>,
    pub output_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamStudioSnapshot {
    pub connection: ObsConnectionInfo,
    pub current_scene: Option<String>,
    pub scenes: Option<Vec<ObsScene>>,
    pub sources: Option<Vec<ObsSceneSource>>,
    pub audio_inputs: Option<Vec<ObsAudioInput>>,
    pub stream: Option<ObsStreamStatus>,
    pub recording: Option<ObsRecordingStatus>,
    pub updated_at_unix_ms: Option<i64>,
}

#[derive(Default)]
struct ManagerState {
    settings: ObsConnectionSettings,
    status: ObsConnectionState,
    client: Option<ObsClient>,
    password: Option<String>,
    credential_saved: bool,
    credential_checked: bool,
    connect_requested: bool,
    retry_after: Option<Instant>,
    last_error: Option<String>,
    last_output_sample: Option<(u64, Instant)>,
    bitrate_kbps: Option<f64>,
    last_recording_path: Option<String>,
}

pub struct StreamStudioManager {
    state: Mutex<ManagerState>,
}

impl Default for StreamStudioManager {
    fn default() -> Self {
        Self {
            state: Mutex::new(ManagerState::default()),
        }
    }
}

impl StreamStudioManager {
    pub async fn connection_info(
        &self,
        settings: ObsConnectionSettings,
    ) -> Result<ObsConnectionInfo, String> {
        let mut state = self.state.lock().await;
        let endpoint_changed =
            state.settings.host != settings.host || state.settings.port != settings.port;
        if endpoint_changed {
            state.password = None;
            state.credential_saved = false;
            state.credential_checked = false;
        }
        if endpoint_changed || state.settings.allow_remote != settings.allow_remote {
            state.client = None;
            state.status = ObsConnectionState::Disconnected;
            state.last_output_sample = None;
            state.bitrate_kbps = None;
        }
        state.settings = settings;
        if !state.credential_checked {
            state.credential_saved =
                credential_get(&state.settings.host, state.settings.port)?.is_some();
            state.credential_checked = true;
        }
        Ok(connection_info(&state))
    }

    pub async fn connect(
        &self,
        settings: ObsConnectionSettings,
        supplied_password: Option<String>,
        remember_password: bool,
    ) -> Result<ObsConnectionInfo, String> {
        validate_connection_settings(&settings)?;
        let mut state = self.state.lock().await;
        if state.settings.host != settings.host || state.settings.port != settings.port {
            state.password = None;
            state.credential_saved = false;
            state.credential_checked = false;
        }
        state.settings = settings;
        state.client = None;
        state.status = ObsConnectionState::Connecting;
        state.last_error = None;
        state.last_output_sample = None;
        state.bitrate_kbps = None;

        if let Some(password) = supplied_password.filter(|password| !password.is_empty()) {
            if let Err(error) = validate_password(&password).and_then(|()| {
                if remember_password {
                    credential_set(&state.settings.host, state.settings.port, &password)
                } else {
                    credential_delete(&state.settings.host, state.settings.port)
                }
            }) {
                state.status = ObsConnectionState::AuthenticationFailed;
                state.last_error = Some(error);
                state.connect_requested = false;
                return Ok(connection_info(&state));
            }
            state.credential_saved = remember_password;
            state.credential_checked = true;
            state.password = if remember_password {
                None
            } else {
                Some(password)
            };
        } else if let Some(password) = state.password.as_deref().filter(|_| remember_password) {
            if let Err(error) = credential_set(&state.settings.host, state.settings.port, password)
            {
                state.status = ObsConnectionState::AuthenticationFailed;
                state.last_error = Some(error);
                state.connect_requested = false;
                return Ok(connection_info(&state));
            }
            state.password = None;
            state.credential_saved = true;
            state.credential_checked = true;
        }
        let password = match state.password.clone() {
            Some(password) => Some(password),
            None => match credential_get(&state.settings.host, state.settings.port) {
                Ok(saved) => {
                    state.credential_saved = saved.is_some();
                    state.credential_checked = true;
                    saved
                }
                Err(error) => {
                    state.status = ObsConnectionState::AuthenticationFailed;
                    state.last_error = Some(error);
                    state.connect_requested = false;
                    return Ok(connection_info(&state));
                }
            },
        };
        let Some(password) = password else {
            state.status = ObsConnectionState::AuthenticationFailed;
            state.last_error = Some(
                "Enter the OBS WebSocket password, or save it in the operating-system credential store."
                    .to_owned(),
            );
            state.connect_requested = false;
            return Ok(connection_info(&state));
        };

        state.connect_requested = true;
        match ObsClient::connect(&state.settings.host, state.settings.port, &password).await {
            Ok(client) => {
                state.client = Some(client);
                state.status = ObsConnectionState::Connected;
                state.last_error = None;
                state.retry_after = None;
            }
            Err(error) => {
                state.client = None;
                state.status = if is_authentication_error(&error) {
                    state.connect_requested = false;
                    ObsConnectionState::AuthenticationFailed
                } else {
                    state.retry_after = Some(Instant::now() + RECONNECT_DELAY);
                    ObsConnectionState::ObsUnavailable
                };
                state.last_error = Some(error);
            }
        }
        Ok(connection_info(&state))
    }

    pub async fn disconnect(&self) -> ObsConnectionInfo {
        let mut state = self.state.lock().await;
        state.client = None;
        state.status = ObsConnectionState::Disconnected;
        state.connect_requested = false;
        state.last_output_sample = None;
        state.bitrate_kbps = None;
        state.last_error = None;
        connection_info(&state)
    }

    pub async fn snapshot(&self, settings: ObsConnectionSettings) -> StreamStudioSnapshot {
        let mut state = self.state.lock().await;
        if state.settings.host != settings.host
            || state.settings.port != settings.port
            || state.settings.allow_remote != settings.allow_remote
        {
            if state.settings.host != settings.host || state.settings.port != settings.port {
                state.password = None;
                state.credential_saved = false;
                state.credential_checked = false;
            }
            state.client = None;
            state.status = ObsConnectionState::Disconnected;
            state.last_output_sample = None;
            state.bitrate_kbps = None;
        }
        state.settings = settings;

        if state.client.is_none()
            && state.connect_requested
            && state
                .retry_after
                .is_none_or(|retry_after| Instant::now() >= retry_after)
        {
            state.status = ObsConnectionState::Reconnecting;
            let password = match state.password.clone() {
                Some(password) => Some(password),
                None => match credential_get(&state.settings.host, state.settings.port) {
                    Ok(password) => password,
                    Err(error) => {
                        state.status = ObsConnectionState::ObsUnavailable;
                        state.last_error = Some(error);
                        state.retry_after = Some(Instant::now() + RECONNECT_DELAY);
                        None
                    }
                },
            };
            if let Some(password) = password {
                match ObsClient::connect(&state.settings.host, state.settings.port, &password).await
                {
                    Ok(client) => {
                        state.client = Some(client);
                        state.status = ObsConnectionState::Connected;
                        state.last_error = None;
                        state.retry_after = None;
                    }
                    Err(error) => {
                        state.status = if is_authentication_error(&error) {
                            state.connect_requested = false;
                            ObsConnectionState::AuthenticationFailed
                        } else {
                            ObsConnectionState::ObsUnavailable
                        };
                        state.last_error = Some(error);
                        state.retry_after = Some(Instant::now() + RECONNECT_DELAY);
                    }
                }
            }
        }

        if state.client.is_none() {
            return empty_snapshot(connection_info(&state));
        }

        match live_snapshot(&mut state).await {
            Ok(snapshot) => snapshot,
            Err(error) => {
                state.client = None;
                state.status = ObsConnectionState::Reconnecting;
                state.connect_requested = true;
                state.retry_after = Some(Instant::now() + RECONNECT_DELAY);
                state.last_error = Some(error);
                empty_snapshot(connection_info(&state))
            }
        }
    }

    pub async fn scene_sources(&self, scene_name: &str) -> Result<Vec<ObsSceneSource>, String> {
        if scene_name.trim().is_empty() || scene_name.len() > 256 {
            return Err("Select a valid OBS scene.".to_owned());
        }
        let mut state = self.connected_state().await?;
        fetch_sources(
            state
                .client
                .as_mut()
                .ok_or_else(|| "OBS is not connected.".to_owned())?,
            scene_name,
        )
        .await
    }

    pub async fn start_stream(&self) -> Result<(), String> {
        let mut state = self.connected_state().await?;
        let client = state
            .client
            .as_mut()
            .ok_or_else(|| "OBS is not connected.".to_owned())?;
        let before = client.request("GetStreamStatus", json!({})).await?;
        if before.get("outputActive").and_then(Value::as_bool) == Some(true) {
            return Err("OBS is already streaming.".to_owned());
        }
        let destination = client
            .request("GetStreamServiceSettings", json!({}))
            .await?;
        let host = stream_destination_host(&destination);
        if host.is_none() {
            return Err(
                "OBS did not provide a safe stream destination host; streaming was not started."
                    .to_owned(),
            );
        }
        client.request("StartStream", json!({})).await?;
        let after = client.request("GetStreamStatus", json!({})).await?;
        if after.get("outputActive").and_then(Value::as_bool) != Some(true) {
            return Err("OBS did not confirm that streaming started.".to_owned());
        }
        Ok(())
    }

    pub async fn stop_stream(&self) -> Result<(), String> {
        let mut state = self.connected_state().await?;
        let client = state
            .client
            .as_mut()
            .ok_or_else(|| "OBS is not connected.".to_owned())?;
        let before = client.request("GetStreamStatus", json!({})).await?;
        if before.get("outputActive").and_then(Value::as_bool) != Some(true) {
            return Err("OBS is not currently streaming.".to_owned());
        }
        client.request("StopStream", json!({})).await?;
        let after = client.request("GetStreamStatus", json!({})).await?;
        if after.get("outputActive").and_then(Value::as_bool) != Some(false) {
            return Err("OBS did not confirm that streaming stopped.".to_owned());
        }
        state.last_output_sample = None;
        state.bitrate_kbps = None;
        Ok(())
    }

    pub async fn start_recording(&self) -> Result<(), String> {
        let mut state = self.connected_state().await?;
        state.last_recording_path = None;
        let client = state
            .client
            .as_mut()
            .ok_or_else(|| "OBS is not connected.".to_owned())?;
        let before = client.request("GetRecordStatus", json!({})).await?;
        if before.get("outputActive").and_then(Value::as_bool) == Some(true) {
            return Err("OBS is already recording.".to_owned());
        }
        client.request("StartRecord", json!({})).await?;
        let after = client.request("GetRecordStatus", json!({})).await?;
        if after.get("outputActive").and_then(Value::as_bool) != Some(true) {
            return Err("OBS did not confirm that recording started.".to_owned());
        }
        Ok(())
    }

    pub async fn stop_recording(&self) -> Result<(), String> {
        let mut state = self.connected_state().await?;
        let client = state
            .client
            .as_mut()
            .ok_or_else(|| "OBS is not connected.".to_owned())?;
        let before = client.request("GetRecordStatus", json!({})).await?;
        if before.get("outputActive").and_then(Value::as_bool) != Some(true) {
            return Err("OBS is not currently recording.".to_owned());
        }
        let stopped = client.request("StopRecord", json!({})).await?;
        let after = client.request("GetRecordStatus", json!({})).await?;
        if after.get("outputActive").and_then(Value::as_bool) != Some(false) {
            return Err("OBS did not confirm that recording stopped.".to_owned());
        }
        state.last_recording_path = stopped
            .get("outputPath")
            .and_then(Value::as_str)
            .map(str::to_owned);
        Ok(())
    }

    pub async fn set_recording_paused(&self, paused: bool) -> Result<(), String> {
        let mut state = self.connected_state().await?;
        let client = state
            .client
            .as_mut()
            .ok_or_else(|| "OBS is not connected.".to_owned())?;
        let before = client.request("GetRecordStatus", json!({})).await?;
        if before.get("outputActive").and_then(Value::as_bool) != Some(true) {
            return Err("OBS is not currently recording.".to_owned());
        }
        let currently_paused = before
            .get("outputPaused")
            .and_then(Value::as_bool)
            .ok_or_else(|| "OBS did not provide the recording pause state.".to_owned())?;
        if currently_paused == paused {
            return Err(if paused {
                "OBS recording is already paused.".to_owned()
            } else {
                "OBS recording is not paused.".to_owned()
            });
        }
        let request_type = if paused {
            "PauseRecord"
        } else {
            "ResumeRecord"
        };
        client.request(request_type, json!({})).await?;
        let after = client.request("GetRecordStatus", json!({})).await?;
        if after.get("outputPaused").and_then(Value::as_bool) != Some(paused) {
            return Err("OBS did not confirm the requested recording state.".to_owned());
        }
        Ok(())
    }

    pub async fn switch_scene(&self, scene_name: &str) -> Result<(), String> {
        if scene_name.trim().is_empty() || scene_name.len() > 256 {
            return Err("Select a valid OBS scene.".to_owned());
        }
        let mut state = self.connected_state().await?;
        let client = state
            .client
            .as_mut()
            .ok_or_else(|| "OBS is not connected.".to_owned())?;
        client
            .request("SetCurrentProgramScene", json!({"sceneName": scene_name}))
            .await?;
        let scenes = client.request("GetSceneList", json!({})).await?;
        if scenes
            .get("currentProgramSceneName")
            .and_then(Value::as_str)
            != Some(scene_name)
        {
            return Err("OBS did not confirm the selected program scene.".to_owned());
        }
        Ok(())
    }

    pub async fn set_source_enabled(
        &self,
        scene_name: &str,
        scene_item_id: u64,
        enabled: bool,
    ) -> Result<(), String> {
        if scene_name.trim().is_empty() || scene_name.len() > 256 {
            return Err("Select a valid OBS scene.".to_owned());
        }
        let mut state = self.connected_state().await?;
        let client = state
            .client
            .as_mut()
            .ok_or_else(|| "OBS is not connected.".to_owned())?;
        client
            .request(
                "SetSceneItemEnabled",
                json!({
                    "sceneName": scene_name,
                    "sceneItemId": scene_item_id,
                    "sceneItemEnabled": enabled
                }),
            )
            .await?;
        let actual = client
            .request(
                "GetSceneItemEnabled",
                json!({"sceneName": scene_name, "sceneItemId": scene_item_id}),
            )
            .await?
            .get("sceneItemEnabled")
            .and_then(Value::as_bool);
        if actual != Some(enabled) {
            return Err("OBS did not confirm the requested source visibility.".to_owned());
        }
        Ok(())
    }

    pub async fn set_input_muted(&self, input_name: &str, muted: bool) -> Result<(), String> {
        validate_input_name(input_name)?;
        let mut state = self.connected_state().await?;
        let client = state
            .client
            .as_mut()
            .ok_or_else(|| "OBS is not connected.".to_owned())?;
        client
            .request(
                "SetInputMute",
                json!({"inputName": input_name, "inputMuted": muted}),
            )
            .await?;
        let actual = client
            .request("GetInputMute", json!({"inputName": input_name}))
            .await?
            .get("inputMuted")
            .and_then(Value::as_bool);
        if actual != Some(muted) {
            return Err("OBS did not confirm the requested OBS source mute state.".to_owned());
        }
        Ok(())
    }

    pub async fn set_input_volume(
        &self,
        input_name: &str,
        volume_multiplier: f64,
    ) -> Result<(), String> {
        validate_input_name(input_name)?;
        if !volume_multiplier.is_finite() || !(0.0..=2.0).contains(&volume_multiplier) {
            return Err("OBS volume must be between 0% and 200%.".to_owned());
        }
        let mut state = self.connected_state().await?;
        let client = state
            .client
            .as_mut()
            .ok_or_else(|| "OBS is not connected.".to_owned())?;
        client
            .request(
                "SetInputVolume",
                json!({"inputName": input_name, "inputVolumeMul": volume_multiplier}),
            )
            .await?;
        let actual = client
            .request("GetInputVolume", json!({"inputName": input_name}))
            .await?
            .get("inputVolumeMul")
            .and_then(Value::as_f64);
        if actual.is_none_or(|actual| (actual - volume_multiplier).abs() > 0.02) {
            return Err("OBS did not confirm the requested source volume.".to_owned());
        }
        Ok(())
    }

    async fn connected_state(&self) -> Result<MutexGuard<'_, ManagerState>, String> {
        let state = self.state.lock().await;
        if state.status != ObsConnectionState::Connected || state.client.is_none() {
            return Err(
                "Connect to authenticated OBS WebSocket before using these controls.".to_owned(),
            );
        }
        Ok(state)
    }
}

async fn live_snapshot(state: &mut ManagerState) -> Result<StreamStudioSnapshot, String> {
    let client = state
        .client
        .as_mut()
        .ok_or_else(|| "OBS is not connected.".to_owned())?;
    let stream_data = client.request("GetStreamStatus", json!({})).await?;
    let recording_data = client.request("GetRecordStatus", json!({})).await?;
    let scene_data = client.request("GetSceneList", json!({})).await?;
    let current_scene = scene_data
        .get("currentProgramSceneName")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let scenes = scene_data
        .get("scenes")
        .and_then(Value::as_array)
        .map(|scenes| {
            scenes
                .iter()
                .filter_map(|scene| {
                    Some(ObsScene {
                        name: scene.get("sceneName")?.as_str()?.to_owned(),
                        index: scene.get("sceneIndex").and_then(Value::as_i64),
                    })
                })
                .collect::<Vec<_>>()
        })
        .ok_or_else(|| "OBS returned an invalid scene list.".to_owned())?;

    let sources = match current_scene.as_deref() {
        Some(scene_name) => Some(fetch_sources(client, scene_name).await?),
        None => None,
    };
    let audio_inputs = fetch_audio_inputs(client).await?;
    let service_settings = client
        .request("GetStreamServiceSettings", json!({}))
        .await
        .ok();
    let destination_host = service_settings.as_ref().and_then(stream_destination_host);
    let active = stream_data
        .get("outputActive")
        .and_then(Value::as_bool)
        .ok_or_else(|| "OBS returned an invalid stream status.".to_owned())?;
    let output_bytes = stream_data.get("outputBytes").and_then(Value::as_u64);
    let now = Instant::now();
    if active {
        if let Some(bytes) = output_bytes {
            if let Some((previous_bytes, previous_time)) = state.last_output_sample {
                let elapsed = now.duration_since(previous_time).as_secs_f64();
                if elapsed > 0.0 && bytes >= previous_bytes {
                    state.bitrate_kbps =
                        Some(((bytes - previous_bytes) as f64 * 8.0) / elapsed / 1000.0);
                }
            }
            state.last_output_sample = Some((bytes, now));
        } else {
            state.last_output_sample = None;
            state.bitrate_kbps = None;
        }
    } else {
        state.last_output_sample = None;
        state.bitrate_kbps = None;
    }
    let dropped_frames = stream_data
        .get("outputSkippedFrames")
        .and_then(Value::as_u64);
    let total_frames = stream_data.get("outputTotalFrames").and_then(Value::as_u64);
    let dropped_frame_percent = match (dropped_frames, total_frames) {
        (Some(dropped), Some(total)) if total > 0 => Some(dropped as f64 * 100.0 / total as f64),
        _ => None,
    };
    let stream = ObsStreamStatus {
        active,
        reconnecting: stream_data
            .get("outputReconnecting")
            .and_then(Value::as_bool),
        duration_milliseconds: stream_data.get("outputDuration").and_then(Value::as_u64),
        bitrate_kbps: state.bitrate_kbps,
        dropped_frames,
        total_frames,
        dropped_frame_percent,
        congestion_percent: stream_data.get("outputCongestion").and_then(Value::as_f64),
        destination_host,
    };
    let recording_active = recording_data
        .get("outputActive")
        .and_then(Value::as_bool)
        .ok_or_else(|| "OBS returned an invalid recording status.".to_owned())?;
    let recording = ObsRecordingStatus {
        active: recording_active,
        paused: recording_data.get("outputPaused").and_then(Value::as_bool),
        duration_milliseconds: recording_data.get("outputDuration").and_then(Value::as_u64),
        output_path: if recording_active {
            None
        } else {
            state.last_recording_path.clone()
        },
    };
    let connection = connection_info(state);
    Ok(StreamStudioSnapshot {
        connection,
        current_scene,
        scenes: Some(scenes),
        sources,
        audio_inputs: Some(audio_inputs),
        stream: Some(stream),
        recording: Some(recording),
        updated_at_unix_ms: Some(now_unix_ms()?),
    })
}

async fn fetch_sources(
    client: &mut ObsClient,
    scene_name: &str,
) -> Result<Vec<ObsSceneSource>, String> {
    let data = client
        .request("GetSceneItemList", json!({"sceneName": scene_name}))
        .await?;
    let items = data
        .get("sceneItems")
        .and_then(Value::as_array)
        .ok_or_else(|| "OBS returned an invalid source list.".to_owned())?;
    let sources = items
        .iter()
        .filter_map(|item| {
            Some(ObsSceneSource {
                scene_name: scene_name.to_owned(),
                scene_item_id: item.get("sceneItemId")?.as_u64()?,
                name: item.get("sourceName")?.as_str()?.to_owned(),
                source_type: item
                    .get("sourceType")
                    .or_else(|| item.get("inputKind"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                enabled: item.get("sceneItemEnabled").and_then(Value::as_bool),
            })
        })
        .collect::<Vec<_>>();
    Ok(sources)
}

async fn fetch_audio_inputs(client: &mut ObsClient) -> Result<Vec<ObsAudioInput>, String> {
    let data = client.request("GetInputList", json!({})).await?;
    let inputs = data
        .get("inputs")
        .and_then(Value::as_array)
        .ok_or_else(|| "OBS returned an invalid audio input list.".to_owned())?;
    let mut result = Vec::new();
    for input in inputs {
        let Some(name) = input.get("inputName").and_then(Value::as_str) else {
            continue;
        };
        let volume_data = client
            .request("GetInputVolume", json!({"inputName": name}))
            .await
            .ok();
        let mute_data = client
            .request("GetInputMute", json!({"inputName": name}))
            .await
            .ok();
        let volume_multiplier = volume_data
            .as_ref()
            .and_then(|value| value.get("inputVolumeMul"))
            .and_then(Value::as_f64);
        let muted = mute_data
            .as_ref()
            .and_then(|value| value.get("inputMuted"))
            .and_then(Value::as_bool);
        if volume_multiplier.is_none() && muted.is_none() {
            continue;
        }
        result.push(ObsAudioInput {
            name: name.to_owned(),
            source_type: input
                .get("inputKind")
                .and_then(Value::as_str)
                .map(str::to_owned),
            volume_multiplier,
            volume_db: volume_data
                .as_ref()
                .and_then(|value| value.get("inputVolumeDb"))
                .and_then(Value::as_f64),
            muted,
            meter_levels: client.meter_levels_for(name),
        });
    }
    Ok(result)
}

fn stream_destination_host(data: &Value) -> Option<String> {
    let raw = data
        .get("streamServiceSettings")?
        .get("server")?
        .as_str()?
        .trim();
    let authority = raw
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(raw)
        .split(['/', '?', '#'])
        .next()?
        .rsplit('@')
        .next()?;
    let host = if authority.starts_with('[') {
        authority.strip_prefix('[')?.split(']').next()?
    } else {
        authority.split(':').next()?
    };
    if host.is_empty()
        || host.len() > 253
        || host
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
    {
        return None;
    }
    Some(host.to_owned())
}

pub fn validate_connection_settings(settings: &ObsConnectionSettings) -> Result<(), String> {
    let host = settings.host.trim();
    if host.is_empty()
        || host.len() > 253
        || host.contains("://")
        || host.contains(['/', '\\', '@', '?', '#'])
        || host.chars().any(char::is_whitespace)
        || settings.port == 0
        || !valid_host_name(host)
    {
        return Err("Enter a host name or IP address and a valid port.".to_owned());
    }
    if !settings.allow_remote && !is_loopback_host(host) {
        return Err(
            "Remote OBS connections are disabled. Confirm the trusted-network warning before enabling them."
                .to_owned(),
        );
    }
    Ok(())
}

fn valid_host_name(host: &str) -> bool {
    let normalized = host.trim_matches(['[', ']']);
    if normalized.parse::<IpAddr>().is_ok() {
        return true;
    }
    if normalized.contains(':') || normalized.len() > 253 {
        return false;
    }
    normalized.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '-')
    })
}

fn is_loopback_host(host: &str) -> bool {
    let normalized = host.trim_matches(['[', ']']);
    normalized.eq_ignore_ascii_case("localhost")
        || normalized.ends_with(".localhost")
        || normalized
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback())
}

fn validate_password(password: &str) -> Result<(), String> {
    if password.len() > 1024 || password.chars().any(char::is_control) {
        return Err("The OBS WebSocket password is invalid.".to_owned());
    }
    Ok(())
}

fn validate_input_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() || name.len() > 256 {
        return Err("Select a valid OBS audio input.".to_owned());
    }
    Ok(())
}

fn is_authentication_error(error: &str) -> bool {
    let lowercase = error.to_ascii_lowercase();
    lowercase.contains("authentication")
        || lowercase.contains("password")
        || lowercase.contains("identify")
}

fn empty_snapshot(connection: ObsConnectionInfo) -> StreamStudioSnapshot {
    StreamStudioSnapshot {
        connection,
        current_scene: None,
        scenes: None,
        sources: None,
        audio_inputs: None,
        stream: None,
        recording: None,
        updated_at_unix_ms: None,
    }
}

fn connection_info(state: &ManagerState) -> ObsConnectionInfo {
    let (obs_version, websocket_version) = state
        .client
        .as_ref()
        .map(|client| {
            (
                Some(client.obs_version.clone()),
                Some(client.websocket_version.clone()),
            )
        })
        .unwrap_or((None, None));
    ObsConnectionInfo {
        state: state.status,
        host: state.settings.host.clone(),
        port: state.settings.port,
        remote_connection: !is_loopback_host(&state.settings.host),
        credential_saved: state.credential_saved,
        obs_version,
        websocket_version,
        error: state.last_error.clone(),
    }
}

fn now_unix_ms() -> Result<i64, String> {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("System clock is before the Unix epoch: {error}"))?
        .as_millis();
    i64::try_from(millis).map_err(|error| format!("System timestamp is out of range: {error}"))
}

fn credential_user(host: &str, port: u16) -> String {
    format!(
        "obs@{}:{port}",
        host.trim_matches(['[', ']']).to_ascii_lowercase()
    )
}

fn credential_get(host: &str, port: u16) -> Result<Option<String>, String> {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        let entry = keyring::Entry::new(CREDENTIAL_SERVICE, &credential_user(host, port)).map_err(
            |error| format!("Could not access the operating-system credential store: {error}"),
        )?;
        match entry.get_password() {
            Ok(password) => Ok(Some(password)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(format!("Could not read the OBS credential: {error}")),
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (host, port);
        Err("Secure OBS credential storage is unavailable on this platform.".to_owned())
    }
}

fn credential_set(host: &str, port: u16, password: &str) -> Result<(), String> {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        let entry = keyring::Entry::new(CREDENTIAL_SERVICE, &credential_user(host, port)).map_err(
            |error| format!("Could not access the operating-system credential store: {error}"),
        )?;
        entry
            .set_password(password)
            .map_err(|error| format!("Could not save the OBS credential securely: {error}"))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (host, port, password);
        Err("Secure OBS credential storage is unavailable on this platform.".to_owned())
    }
}

fn credential_delete(host: &str, port: u16) -> Result<(), String> {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        let entry = keyring::Entry::new(CREDENTIAL_SERVICE, &credential_user(host, port)).map_err(
            |error| format!("Could not access the operating-system credential store: {error}"),
        )?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(format!(
                "Could not remove the saved OBS credential: {error}"
            )),
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (host, port);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ObsConnectionState, StreamStudioManager, credential_user, is_loopback_host,
        stream_destination_host, validate_connection_settings,
    };
    use crate::models::ObsConnectionSettings;
    use crate::obs_protocol::ObsClient;
    use futures_util::{SinkExt, StreamExt};
    use serde_json::json;
    use std::time::{Duration, Instant};
    use tokio::net::TcpListener;
    use tokio::task::JoinHandle;
    use tokio_tungstenite::accept_async;
    use tokio_tungstenite::tungstenite::Message;

    #[test]
    fn saved_credentials_are_scoped_to_normalized_host_and_port() {
        assert_eq!(credential_user("LOCALHOST", 4455), "obs@localhost:4455");
        assert_eq!(credential_user("[::1]", 4455), "obs@::1:4455");
        assert_ne!(
            credential_user("localhost", 4455),
            credential_user("localhost", 4456)
        );
        assert_ne!(
            credential_user("localhost", 4455),
            credential_user("another-host", 4455)
        );
    }

    #[test]
    fn local_obs_endpoint_is_the_default_and_remote_requires_explicit_consent() {
        assert_eq!(ObsConnectionSettings::default().host, "127.0.0.1");
        assert_eq!(ObsConnectionSettings::default().port, 4455);
        assert!(is_loopback_host("::1"));
        assert!(
            validate_connection_settings(&ObsConnectionSettings {
                host: "192.168.1.20".to_owned(),
                port: 4455,
                allow_remote: false,
                credential_saved: false,
            })
            .is_err()
        );
        assert!(
            validate_connection_settings(&ObsConnectionSettings {
                host: "192.168.1.20".to_owned(),
                port: 4455,
                allow_remote: true,
                credential_saved: false,
            })
            .is_ok()
        );
    }

    #[test]
    fn stream_destination_exposes_only_the_host_not_a_stream_key() {
        let response = json!({
            "streamServiceSettings": {
                "server": "rtmps://live.example.test:443/app?token=do-not-return",
                "key": "do-not-return"
            }
        });
        assert_eq!(
            stream_destination_host(&response).as_deref(),
            Some("live.example.test")
        );
        assert!(!format!("{:?}", stream_destination_host(&response)).contains("do-not-return"));
    }

    #[test]
    fn serializes_explicit_connection_states() {
        assert_eq!(
            serde_json::to_string(&ObsConnectionState::AuthenticationFailed)
                .expect("state serializes"),
            "\"authenticationFailed\""
        );
    }

    async fn start_mock_obs() -> (String, u16, JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("test OBS listener");
        let address = listener.local_addr().expect("test OBS address");
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("ELQYRO connects");
            let mut socket = accept_async(stream).await.expect("OBS WebSocket handshake");
            socket
                .send(Message::Text(
                    json!({
                        "op": 0,
                        "d": {
                            "obsStudioVersion": "31.0.0",
                            "obsWebSocketVersion": "5.5.0",
                            "rpcVersion": 1,
                            "authentication": {
                                "salt": "test-salt",
                                "challenge": "test-challenge"
                            }
                        }
                    })
                    .to_string()
                    .into(),
                ))
                .await
                .expect("OBS sends hello");
            let identify = socket
                .next()
                .await
                .expect("ELQYRO identifies")
                .expect("identify frame");
            let Message::Text(identify) = identify else {
                panic!("identify is JSON text");
            };
            let identify: serde_json::Value =
                serde_json::from_str(identify.as_ref()).expect("identify JSON");
            assert!(identify["d"]["authentication"].as_str().is_some());
            socket
                .send(Message::Text(
                    json!({"op": 2, "d": {"negotiatedRpcVersion": 1}})
                        .to_string()
                        .into(),
                ))
                .await
                .expect("OBS accepts client");
            socket
                .send(Message::Text(
                    json!({
                        "op": 5,
                        "d": {
                            "eventType": "InputVolumeMeters",
                            "eventIntent": 65536,
                            "eventData": {
                                "inputs": [{
                                    "inputName": "Microphone",
                                    "inputLevelsMul": [[0.08, 0.11, 0.07]]
                                }]
                            }
                        }
                    })
                    .to_string()
                    .into(),
                ))
                .await
                .expect("OBS sends audio meter event");

            let mut streaming = false;
            let mut recording = false;
            let mut paused = false;
            let mut current_scene = "Desktop".to_owned();
            let mut source_enabled = true;
            let mut muted = false;
            let mut volume = 1.0_f64;
            let mut output_bytes = 0_u64;
            while let Some(Ok(Message::Text(request))) = socket.next().await {
                let request: serde_json::Value =
                    serde_json::from_str(request.as_ref()).expect("request JSON");
                let data = &request["d"];
                let request_type = data["requestType"].as_str().expect("request type");
                let request_id = data["requestId"].clone();
                let response_data = match request_type {
                    "GetVersion" => json!({
                        "obsVersion": "31.0.0",
                        "obsWebSocketVersion": "5.5.0"
                    }),
                    "GetStreamStatus" => {
                        if streaming {
                            output_bytes += 10_000;
                        }
                        json!({
                            "outputActive": streaming,
                            "outputReconnecting": false,
                            "outputDuration": 2_000,
                            "outputBytes": output_bytes,
                            "outputSkippedFrames": 2,
                            "outputTotalFrames": 1_000,
                            "outputCongestion": 0.001
                        })
                    }
                    "GetRecordStatus" => json!({
                        "outputActive": recording,
                        "outputPaused": paused,
                        "outputDuration": 1_000
                    }),
                    "GetStreamServiceSettings" => json!({
                        "streamServiceType": "rtmp_common",
                        "streamServiceSettings": {
                            "server": "rtmps://live.example.test/app?key=secret",
                            "key": "secret"
                        }
                    }),
                    "StartStream" => {
                        streaming = true;
                        json!({})
                    }
                    "StopStream" => {
                        streaming = false;
                        json!({})
                    }
                    "StartRecord" => {
                        recording = true;
                        paused = false;
                        json!({})
                    }
                    "StopRecord" => {
                        recording = false;
                        paused = false;
                        json!({"outputPath": "C:\\Recordings\\session.mkv"})
                    }
                    "PauseRecord" => {
                        paused = true;
                        json!({})
                    }
                    "ResumeRecord" => {
                        paused = false;
                        json!({})
                    }
                    "GetSceneList" => json!({
                        "currentProgramSceneName": current_scene,
                        "scenes": [
                            {"sceneName": "Desktop", "sceneIndex": 0},
                            {"sceneName": "Gameplay", "sceneIndex": 1}
                        ]
                    }),
                    "SetCurrentProgramScene" => {
                        current_scene = data["requestData"]["sceneName"]
                            .as_str()
                            .expect("target scene")
                            .to_owned();
                        json!({})
                    }
                    "GetSceneItemList" => json!({
                        "sceneItems": [{
                            "sceneItemId": 42,
                            "sourceName": "Game Capture",
                            "sourceType": "game_capture",
                            "sceneItemEnabled": source_enabled
                        }]
                    }),
                    "GetSceneItemEnabled" => json!({"sceneItemEnabled": source_enabled}),
                    "SetSceneItemEnabled" => {
                        source_enabled = data["requestData"]["sceneItemEnabled"]
                            .as_bool()
                            .expect("visibility");
                        json!({})
                    }
                    "GetInputList" => json!({
                        "inputs": [{"inputName": "Microphone", "inputKind": "wasapi_input_capture"}]
                    }),
                    "GetInputVolume" => json!({
                        "inputVolumeMul": volume,
                        "inputVolumeDb": 20.0 * volume.log10()
                    }),
                    "SetInputVolume" => {
                        volume = data["requestData"]["inputVolumeMul"]
                            .as_f64()
                            .expect("volume");
                        json!({})
                    }
                    "GetInputMute" => json!({"inputMuted": muted}),
                    "SetInputMute" => {
                        muted = data["requestData"]["inputMuted"]
                            .as_bool()
                            .expect("mute state");
                        json!({})
                    }
                    _ => panic!("unexpected OBS request: {request_type}"),
                };
                socket
                    .send(Message::Text(
                        json!({
                            "op": 7,
                            "d": {
                                "requestType": request_type,
                                "requestId": request_id,
                                "requestStatus": {"result": true, "code": 100},
                                "responseData": response_data
                            }
                        })
                        .to_string()
                        .into(),
                    ))
                    .await
                    .expect("OBS response");
            }
        });
        (address.ip().to_string(), address.port(), server)
    }

    #[tokio::test]
    async fn mock_obs_controls_verify_stream_recording_scenes_sources_and_audio() {
        let (host, port, server) = start_mock_obs().await;
        let client = ObsClient::connect(&host, port, "test-password")
            .await
            .expect("mock OBS authenticates");
        assert_eq!(
            client.meter_levels_for("Microphone").expect("meter sample"),
            vec![0.08, 0.11, 0.07]
        );
        let manager = StreamStudioManager::default();
        let settings = ObsConnectionSettings {
            host,
            port,
            allow_remote: false,
            credential_saved: false,
        };
        {
            let mut state = manager.state.lock().await;
            state.settings = settings.clone();
            state.status = ObsConnectionState::Connected;
            state.client = Some(client);
        }

        let first = manager.snapshot(settings.clone()).await;
        assert_eq!(first.connection.state, ObsConnectionState::Connected);
        assert_eq!(first.current_scene.as_deref(), Some("Desktop"));
        assert_eq!(first.scenes.as_ref().map(Vec::len), Some(2));
        assert_eq!(first.sources.as_ref().map(Vec::len), Some(1));
        assert_eq!(
            first
                .sources
                .as_ref()
                .and_then(|sources| sources.first())
                .map(|source| source.enabled),
            Some(Some(true))
        );
        assert_eq!(
            first
                .audio_inputs
                .as_ref()
                .and_then(|inputs| inputs.first())
                .and_then(|input| input.meter_levels.as_ref())
                .map(Vec::len),
            Some(3)
        );
        assert_eq!(
            first
                .stream
                .as_ref()
                .and_then(|stream| stream.destination_host.as_deref()),
            Some("live.example.test")
        );

        manager.start_stream().await.expect("OBS starts stream");
        let _ = manager.snapshot(settings.clone()).await;
        tokio::time::sleep(Duration::from_millis(20)).await;
        let streaming = manager.snapshot(settings.clone()).await;
        assert_eq!(
            streaming.stream.as_ref().map(|stream| stream.active),
            Some(true)
        );
        assert!(
            streaming
                .stream
                .as_ref()
                .and_then(|stream| stream.bitrate_kbps)
                .is_some()
        );
        manager.stop_stream().await.expect("OBS stops stream");

        manager
            .start_recording()
            .await
            .expect("OBS starts recording");
        manager
            .set_recording_paused(true)
            .await
            .expect("OBS pauses recording");
        manager
            .set_recording_paused(false)
            .await
            .expect("OBS resumes recording");
        manager.stop_recording().await.expect("OBS stops recording");
        let stopped = manager.snapshot(settings.clone()).await;
        assert_eq!(
            stopped
                .recording
                .as_ref()
                .and_then(|recording| recording.output_path.as_deref()),
            Some("C:\\Recordings\\session.mkv")
        );

        manager
            .switch_scene("Gameplay")
            .await
            .expect("OBS changes program scene");
        manager
            .set_source_enabled("Gameplay", 42, false)
            .await
            .expect("OBS changes source visibility");
        manager
            .set_input_muted("Microphone", true)
            .await
            .expect("OBS changes input mute");
        manager
            .set_input_volume("Microphone", 0.75)
            .await
            .expect("OBS changes input volume");
        let final_snapshot = manager.snapshot(settings).await;
        assert_eq!(final_snapshot.current_scene.as_deref(), Some("Gameplay"));
        assert_eq!(
            final_snapshot
                .sources
                .as_ref()
                .and_then(|sources| sources.first())
                .map(|source| source.enabled),
            Some(Some(false))
        );
        assert_eq!(
            final_snapshot
                .audio_inputs
                .as_ref()
                .and_then(|inputs| inputs.first())
                .map(|input| input.muted),
            Some(Some(true))
        );
        manager.disconnect().await;
        server.await.expect("mock OBS exits on disconnect");
    }

    #[tokio::test]
    async fn reconnects_after_obs_becomes_available() {
        let (host, port, server) = start_mock_obs().await;
        let manager = StreamStudioManager::default();
        {
            let mut state = manager.state.lock().await;
            state.settings = ObsConnectionSettings {
                host: host.clone(),
                port,
                allow_remote: false,
                credential_saved: false,
            };
            state.password = Some("test-password".to_owned());
            state.connect_requested = true;
            state.status = ObsConnectionState::ObsUnavailable;
            state.retry_after = Some(Instant::now() - Duration::from_secs(1));
        }
        let snapshot = manager
            .snapshot(ObsConnectionSettings {
                host,
                port,
                allow_remote: false,
                credential_saved: false,
            })
            .await;
        assert_eq!(snapshot.connection.state, ObsConnectionState::Connected);
        assert!(snapshot.scenes.is_some());
        manager.disconnect().await;
        server.await.expect("mock OBS exits on disconnect");
    }
}
