use crate::gpu_info::GpuInformation;
use crate::models::{
    GamingInsight, InsightActionType, InsightSeverity, PerformanceHistory, ProcessSnapshot,
};
use crate::system_info::SystemSnapshot;

pub fn generate(
    system: &SystemSnapshot,
    gpu: &GpuInformation,
    processes: &ProcessSnapshot,
    history: &PerformanceHistory,
    now: i64,
) -> Vec<GamingInsight> {
    let mut insights = Vec::new();
    if let Some(percent) = system.memory_usage_percent
        && percent >= 85.0
    {
        insights.push(insight(
            "memory-high",
            format!("Memory utilization is high at {:.0}%.", percent),
            format!(
                "{} of {} RAM is in use.",
                system.used_memory_bytes, system.total_memory_bytes
            ),
            severity(percent, 95.0),
            now,
            "Review open applications and save work before closing anything you do not need.",
        ));
    }

    let recent_cpu = history
        .samples
        .iter()
        .rev()
        .filter_map(|sample| sample.cpu_usage_percent)
        .take(3)
        .collect::<Vec<_>>();
    if recent_cpu.len() == 3 && recent_cpu.iter().all(|value| *value >= 80.0) {
        let average = recent_cpu
            .iter()
            .map(|value| f64::from(*value))
            .sum::<f64>()
            / 3.0;
        insights.push(insight(
            "cpu-sustained",
            "CPU utilization has remained high across three recorded samples.".to_owned(),
            format!("Recent measured CPU average: {average:.0}%."),
            severity(average, 95.0),
            now,
            "Check the per-process list for workloads you recognize; no process was changed.",
        ));
    }

    if let Some(adapter) = gpu.adapters.iter().find(|adapter| {
        adapter.temperature_celsius.is_some()
            && adapter.temperature_celsius.unwrap_or_default() >= 85
    }) && let Some(temperature) = adapter.temperature_celsius
    {
        insights.push(insight(
            "gpu-temperature-high",
            format!("{} reported a high GPU temperature.", adapter.name),
            format!("Measured GPU temperature: {temperature} °C."),
            if temperature >= 95 {
                InsightSeverity::Critical
            } else {
                InsightSeverity::Warning
            },
            now,
            "Check the device manufacturer's cooling guidance and ensure vents are unobstructed.",
        ));
    }

    for disk in &system.disks {
        if disk.total_bytes == 0 {
            continue;
        }
        let free_percent = disk.available_bytes as f64 / disk.total_bytes as f64 * 100.0;
        if free_percent <= 10.0 {
            insights.push(insight(
                &format!("storage-low-{}", disk.mount_point),
                format!("Storage space is low on {}.", disk.mount_point),
                format!(
                    "{} bytes available of {} bytes ({free_percent:.1}% free).",
                    disk.available_bytes, disk.total_bytes
                ),
                if free_percent <= 5.0 {
                    InsightSeverity::Critical
                } else {
                    InsightSeverity::Warning
                },
                now,
                "Review large files or installed applications before removing anything.",
            ));
        }
    }

    if let Some(gpu_usage) = gpu
        .adapters
        .iter()
        .filter_map(|adapter| adapter.utilization_percent)
        .max_by(f32::total_cmp)
        .filter(|value| *value >= 95.0)
    {
        insights.push(insight(
            "gpu-heavy-load",
            "GPU utilization is very high; this can be normal during gaming.".to_owned(),
            format!("Measured GPU utilization: {gpu_usage:.0}%."),
            InsightSeverity::Information,
            now,
            "No action is required unless you notice an issue.",
        ));
    }

    if let Some(process) = processes.background_applications.iter().find(|process| {
        process
            .cpu_usage_percent
            .is_some_and(|percent| percent >= 15.0)
            || process.memory_bytes >= 1_073_741_824
    }) {
        let cpu = process
            .cpu_usage_percent
            .map(|value| format!("{value:.1}% CPU"))
            .unwrap_or_else(|| "CPU usage unavailable".to_owned());
        insights.push(insight(
            &format!("background-process-{}", process.process_id),
            format!("{} is using notable background resources.", process.name),
            format!("{cpu}; {} bytes of memory.", process.memory_bytes),
            InsightSeverity::Information,
            now,
            "Review this process if you recognize it and do not need it; ELQYRO will not close it.",
        ));
    }

    insights
}

fn severity(value: f64, critical_threshold: f64) -> InsightSeverity {
    if value >= critical_threshold {
        InsightSeverity::Critical
    } else {
        InsightSeverity::Warning
    }
}

fn insight(
    id: &str,
    observation: String,
    supporting_data: String,
    severity: InsightSeverity,
    observed_at_unix_ms: i64,
    suggested_action: &str,
) -> GamingInsight {
    GamingInsight {
        id: id.to_owned(),
        observation,
        supporting_data,
        severity,
        observed_at_unix_ms,
        suggested_action: suggested_action.to_owned(),
        action_type: InsightActionType::Informational,
    }
}

#[cfg(test)]
mod tests {
    use super::generate;
    use crate::gpu_info::{GpuAdapter, GpuInformation, GpuTelemetryStatus};
    use crate::models::{BackgroundProcess, PerformanceHistory, ProcessSnapshot};
    use crate::system_info::{DiskVolume, SystemSnapshot};

    fn snapshot(memory_percent: Option<f64>, cpu_percent: Option<f32>) -> SystemSnapshot {
        SystemSnapshot {
            operating_system_name: Some("Windows".to_owned()),
            operating_system_version: None,
            hostname: None,
            architecture: "x86_64".to_owned(),
            cpu_model: Some("Detected CPU".to_owned()),
            logical_processor_count: Some(8),
            physical_core_count: Some(4),
            cpu_usage_percent: cpu_percent,
            cpu_cores: vec![],
            total_memory_bytes: 100,
            used_memory_bytes: 90,
            available_memory_bytes: 10,
            memory_usage_percent: memory_percent,
            disks: vec![DiskVolume {
                name: "C:".to_owned(),
                mount_point: "C:\\".to_owned(),
                total_bytes: 100,
                available_bytes: 4,
                used_bytes: 96,
                usage_percent: Some(96.0),
            }],
            network_interfaces: vec![],
            refreshed_at_unix_ms: 10,
        }
    }

    fn gpu(usage: Option<f32>, temperature: Option<u32>) -> GpuInformation {
        GpuInformation {
            identification_available: true,
            telemetry_available: usage.is_some() || temperature.is_some(),
            telemetry_status: if usage.is_some() || temperature.is_some() {
                GpuTelemetryStatus::Available
            } else {
                GpuTelemetryStatus::Unsupported
            },
            adapters: vec![GpuAdapter {
                name: "Detected adapter".to_owned(),
                driver_version: None,
                utilization_percent: usage,
                dedicated_memory_used_bytes: None,
                dedicated_memory_total_bytes: None,
                shared_memory_used_bytes: None,
                temperature_celsius: temperature,
            }],
            unavailable_reason: None,
        }
    }

    #[test]
    fn insights_require_measured_thresholds_and_do_not_treat_gpu_load_as_a_problem() {
        let history = PerformanceHistory {
            samples: (0..3)
                .map(|index| crate::models::PerformanceSample {
                    sampled_at_unix_ms: index,
                    cpu_usage_percent: Some(82.0),
                    gpu_usage_percent: Some(99.0),
                    memory_usage_percent: Some(90.0),
                    gpu_memory_used_bytes: None,
                    gpu_memory_total_bytes: None,
                    gpu_temperature_celsius: None,
                    download_bytes_per_second: None,
                    upload_bytes_per_second: None,
                })
                .collect(),
            collection_started_at_unix_ms: Some(0),
        };
        let result = generate(
            &snapshot(Some(90.0), Some(82.0)),
            &gpu(Some(99.0), Some(88)),
            &ProcessSnapshot {
                running_games: vec![],
                background_applications: vec![BackgroundProcess {
                    name: "Measured app".to_owned(),
                    process_id: 17,
                    executable_path: None,
                    cpu_usage_percent: Some(18.0),
                    memory_bytes: 2_000_000_000,
                    known_application: false,
                }],
                unmatched_process_count: 1,
                path_unavailable_process_count: 0,
                unidentified_processes: vec![],
                refreshed_at_unix_ms: 1,
            },
            &history,
            20,
        );
        assert!(result.iter().any(|entry| entry.id == "cpu-sustained"));
        assert!(result.iter().any(|entry| entry.id == "gpu-heavy-load"
            && entry.severity == crate::models::InsightSeverity::Information));
        assert!(
            result
                .iter()
                .any(|entry| entry.id == "gpu-temperature-high")
        );
        assert!(result.iter().any(|entry| entry.id == "storage-low-C:\\"));
        assert!(result.iter().all(|entry| matches!(
            entry.action_type,
            crate::models::InsightActionType::Informational
        )));
    }

    #[test]
    fn missing_metrics_do_not_create_fabricated_insights() {
        let result = generate(
            &snapshot(None, None),
            &gpu(None, None),
            &ProcessSnapshot {
                running_games: vec![],
                background_applications: vec![],
                unmatched_process_count: 0,
                path_unavailable_process_count: 0,
                unidentified_processes: vec![],
                refreshed_at_unix_ms: 1,
            },
            &PerformanceHistory {
                samples: vec![],
                collection_started_at_unix_ms: None,
            },
            20,
        );
        assert!(!result.iter().any(|entry| entry.id == "cpu-sustained"));
        assert!(!result.iter().any(|entry| entry.id == "gpu-heavy-load"));
        assert!(
            !result
                .iter()
                .any(|entry| entry.id == "gpu-temperature-high")
        );
        assert!(!result.iter().any(|entry| entry.id == "memory-high"));
    }
}
