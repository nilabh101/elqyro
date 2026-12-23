use crate::database::Database;
use crate::gpu_info::{self, GpuAdapter, GpuInformation};
use crate::insights;
use crate::models::{GamingDashboard, PerformanceSample};
use crate::{models::LibraryKind, network_rates, process_monitor, system_info};
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

static CACHED_GPU: OnceLock<Mutex<Option<(Instant, GpuInformation)>>> = OnceLock::new();
static INITIAL_MONITOR_PASS: OnceLock<Mutex<bool>> = OnceLock::new();
const GPU_REFRESH_INTERVAL_SECONDS: u64 = 10;

pub fn snapshot(database: &Database) -> Result<GamingDashboard, String> {
    let config = database.monitoring_config()?;
    let system_snapshot = system_info::snapshot()?;
    let gpu_information = cached_gpu_information()?;
    let games = database.list_items(LibraryKind::Game)?;
    let applications = database.list_items(LibraryKind::Application)?;
    let process_snapshot = process_monitor::snapshot(&games, &applications)?;
    let now = now_unix_ms()?;
    let network_throughput = network_rates::calculate(&system_snapshot.network_interfaces)?;

    let initial_pass = INITIAL_MONITOR_PASS.get_or_init(|| Mutex::new(false));
    let mut initial_pass = initial_pass
        .lock()
        .map_err(|error| format!("Game-session recovery lock was poisoned: {error}"))?;
    let session_events = database.reconcile_game_sessions(
        &process_snapshot.running_games,
        &process_snapshot.unidentified_processes,
        now,
        !*initial_pass,
    )?;
    *initial_pass = true;

    let (gpu_usage_percent, gpu_memory_used_bytes, gpu_memory_total_bytes, gpu_temperature_celsius) =
        primary_gpu_metrics(&gpu_information);
    let sample = PerformanceSample {
        sampled_at_unix_ms: now,
        cpu_usage_percent: system_snapshot.cpu_usage_percent,
        gpu_usage_percent,
        memory_usage_percent: system_snapshot.memory_usage_percent,
        gpu_memory_used_bytes,
        gpu_memory_total_bytes,
        gpu_temperature_celsius,
        download_bytes_per_second: network_throughput.download_bytes_per_second,
        upload_bytes_per_second: network_throughput.upload_bytes_per_second,
    };
    database.record_performance_sample(&sample, config.history_sample_interval_seconds)?;
    let performance_history = database.performance_history(now)?;
    let insights = insights::generate(
        &system_snapshot,
        &gpu_information,
        &process_snapshot,
        &performance_history,
        now,
    );
    Ok(GamingDashboard {
        system_snapshot,
        gpu_information,
        process_snapshot,
        network_throughput,
        active_sessions: database.active_game_sessions(now)?,
        recent_sessions: database.recent_game_sessions(now)?,
        playtime: database.playtime_summary(now)?,
        performance_history,
        insights,
        session_events,
        monitoring_config: config,
    })
}

fn cached_gpu_information() -> Result<GpuInformation, String> {
    let cache = CACHED_GPU.get_or_init(|| Mutex::new(None));
    let mut cache = cache
        .lock()
        .map_err(|error| format!("GPU cache lock was poisoned: {error}"))?;
    if let Some((updated_at, information)) = cache.as_ref()
        && updated_at.elapsed().as_secs() < GPU_REFRESH_INTERVAL_SECONDS
    {
        return Ok(information.clone());
    }
    let information = gpu_info::information();
    *cache = Some((Instant::now(), information.clone()));
    Ok(information)
}

fn primary_gpu_metrics(
    information: &GpuInformation,
) -> (Option<f32>, Option<u64>, Option<u64>, Option<u32>) {
    let adapter = information
        .adapters
        .iter()
        .find(|adapter| has_gpu_telemetry(adapter))
        .or_else(|| information.adapters.first());
    adapter.map_or((None, None, None, None), |adapter| {
        (
            adapter.utilization_percent,
            adapter.dedicated_memory_used_bytes,
            adapter.dedicated_memory_total_bytes,
            adapter.temperature_celsius,
        )
    })
}

fn has_gpu_telemetry(adapter: &GpuAdapter) -> bool {
    adapter.utilization_percent.is_some()
        || adapter.dedicated_memory_used_bytes.is_some()
        || adapter.dedicated_memory_total_bytes.is_some()
        || adapter.temperature_celsius.is_some()
}

fn now_unix_ms() -> Result<i64, String> {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("System clock is before the Unix epoch: {error}"))?
        .as_millis();
    i64::try_from(millis)
        .map_err(|error| format!("Gaming monitor timestamp is out of range: {error}"))
}

#[cfg(test)]
mod tests {
    use super::{has_gpu_telemetry, primary_gpu_metrics};
    use crate::gpu_info::{GpuAdapter, GpuInformation, GpuTelemetryStatus};

    #[test]
    fn unsupported_gpu_metrics_remain_unavailable() {
        let information = GpuInformation {
            identification_available: true,
            telemetry_available: false,
            telemetry_status: GpuTelemetryStatus::Unsupported,
            adapters: vec![GpuAdapter {
                name: "Detected adapter".to_owned(),
                driver_version: None,
                utilization_percent: None,
                dedicated_memory_used_bytes: None,
                dedicated_memory_total_bytes: None,
                shared_memory_used_bytes: None,
                temperature_celsius: None,
            }],
            unavailable_reason: Some("Sensor unsupported".to_owned()),
        };
        assert_eq!(primary_gpu_metrics(&information), (None, None, None, None));
        assert!(!has_gpu_telemetry(&information.adapters[0]));
    }
}
