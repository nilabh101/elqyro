use crate::models::NetworkInterface;
use serde::Serialize;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use sysinfo::{Disks, Networks, System};

static SYSTEM: OnceLock<Mutex<System>> = OnceLock::new();
static CPU_SAMPLE_READY: OnceLock<Mutex<bool>> = OnceLock::new();
static NETWORKS: OnceLock<Mutex<Networks>> = OnceLock::new();

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskVolume {
    pub name: String,
    pub mount_point: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub usage_percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuCoreUsage {
    pub index: usize,
    pub name: Option<String>,
    pub usage_percent: Option<f32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSnapshot {
    pub operating_system_name: Option<String>,
    pub operating_system_version: Option<String>,
    pub hostname: Option<String>,
    pub architecture: String,
    pub cpu_model: Option<String>,
    pub logical_processor_count: Option<usize>,
    pub physical_core_count: Option<usize>,
    pub cpu_usage_percent: Option<f32>,
    pub cpu_cores: Vec<CpuCoreUsage>,
    pub total_memory_bytes: u64,
    pub used_memory_bytes: u64,
    pub available_memory_bytes: u64,
    pub memory_usage_percent: Option<f64>,
    pub disks: Vec<DiskVolume>,
    pub network_interfaces: Vec<NetworkInterface>,
    pub refreshed_at_unix_ms: u128,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    pub operating_system_name: Option<String>,
    pub operating_system_version: Option<String>,
    pub hostname: Option<String>,
    pub architecture: String,
}

pub fn snapshot() -> Result<SystemSnapshot, String> {
    let system = SYSTEM.get_or_init(|| Mutex::new(System::new()));
    let mut system = system
        .lock()
        .map_err(|error| format!("System information lock was poisoned: {error}"))?;

    system.refresh_cpu_all();
    system.refresh_memory();
    let sample_ready = CPU_SAMPLE_READY.get_or_init(|| Mutex::new(false));
    let mut sample_ready = sample_ready
        .lock()
        .map_err(|error| format!("CPU sample lock was poisoned: {error}"))?;
    let cpu_usage_percent = if *sample_ready {
        let value = system.global_cpu_usage();
        value.is_finite().then_some(value.clamp(0.0, 100.0))
    } else {
        *sample_ready = true;
        None
    };

    let total_memory_bytes = system.total_memory();
    let used_memory_bytes = system.used_memory();
    let available_memory_bytes = system.available_memory();
    let disks = Disks::new_with_refreshed_list()
        .iter()
        .map(|disk| {
            let total_bytes = disk.total_space();
            let available_bytes = disk.available_space().min(total_bytes);
            let used_bytes = total_bytes.saturating_sub(available_bytes);
            DiskVolume {
                name: disk.name().to_string_lossy().into_owned(),
                mount_point: disk.mount_point().to_string_lossy().into_owned(),
                total_bytes,
                available_bytes,
                used_bytes,
                usage_percent: percentage(used_bytes, total_bytes),
            }
        })
        .collect();
    let networks = NETWORKS.get_or_init(|| Mutex::new(Networks::new_with_refreshed_list()));
    let mut networks = networks
        .lock()
        .map_err(|error| format!("Network information lock was poisoned: {error}"))?;
    networks.refresh(true);
    let network_interfaces = networks
        .iter()
        .map(|(name, network)| NetworkInterface {
            name: name.clone(),
            received_bytes: network.total_received(),
            transmitted_bytes: network.total_transmitted(),
        })
        .collect();
    let refreshed_at_unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("System clock is before the Unix epoch: {error}"))?
        .as_millis();

    Ok(SystemSnapshot {
        operating_system_name: System::name(),
        operating_system_version: System::os_version(),
        hostname: System::host_name(),
        architecture: System::cpu_arch(),
        cpu_model: system
            .cpus()
            .first()
            .map(|cpu| cpu.brand().trim())
            .filter(|model| !model.is_empty())
            .map(str::to_owned),
        logical_processor_count: (!system.cpus().is_empty()).then_some(system.cpus().len()),
        physical_core_count: System::physical_core_count(),
        cpu_usage_percent,
        cpu_cores: system
            .cpus()
            .iter()
            .enumerate()
            .map(|(index, cpu)| {
                let usage = cpu.cpu_usage();
                CpuCoreUsage {
                    index,
                    name: (!cpu.name().trim().is_empty()).then(|| cpu.name().to_owned()),
                    usage_percent: usage.is_finite().then_some(usage.clamp(0.0, 100.0)),
                }
            })
            .collect(),
        total_memory_bytes,
        used_memory_bytes,
        available_memory_bytes,
        memory_usage_percent: percentage(used_memory_bytes, total_memory_bytes),
        disks,
        network_interfaces,
        refreshed_at_unix_ms,
    })
}

pub fn platform_info() -> PlatformInfo {
    PlatformInfo {
        operating_system_name: System::name(),
        operating_system_version: System::os_version(),
        hostname: System::host_name(),
        architecture: System::cpu_arch(),
    }
}

fn percentage(used: u64, total: u64) -> Option<f64> {
    (total > 0).then(|| (used as f64 / total as f64 * 100.0).clamp(0.0, 100.0))
}

#[cfg(test)]
mod tests {
    use super::{DiskVolume, PlatformInfo, SystemSnapshot, percentage};

    #[test]
    fn percentages_are_safe_for_zero_and_over_capacity_values() {
        assert_eq!(percentage(0, 0), None);
        assert_eq!(percentage(4, 0), None);
        assert_eq!(percentage(25, 100), Some(25.0));
        assert_eq!(percentage(120, 100), Some(100.0));
    }

    #[test]
    fn snapshot_and_platform_fields_serialize_as_frontend_camel_case() {
        let snapshot = SystemSnapshot {
            operating_system_name: Some("Windows".to_owned()),
            operating_system_version: None,
            hostname: None,
            architecture: "x86_64".to_owned(),
            cpu_model: None,
            logical_processor_count: None,
            physical_core_count: None,
            cpu_usage_percent: None,
            cpu_cores: vec![],
            total_memory_bytes: 0,
            used_memory_bytes: 0,
            available_memory_bytes: 0,
            memory_usage_percent: None,
            disks: vec![DiskVolume {
                name: "C:".to_owned(),
                mount_point: "C:\\".to_owned(),
                total_bytes: 100,
                available_bytes: 75,
                used_bytes: 25,
                usage_percent: Some(25.0),
            }],
            network_interfaces: vec![],
            refreshed_at_unix_ms: 1,
        };
        let value = serde_json::to_value(snapshot).expect("snapshot serializes");
        assert_eq!(value["operatingSystemName"], "Windows");
        assert_eq!(value["totalMemoryBytes"], 0);
        assert_eq!(value["refreshedAtUnixMs"], 1);
        assert_eq!(value["disks"][0]["mountPoint"], "C:\\");
        assert_eq!(value["architecture"], "x86_64");
        assert!(value["networkInterfaces"].as_array().is_some());
        assert!(value["cpuUsagePercent"].is_null());

        let platform = PlatformInfo {
            operating_system_name: None,
            operating_system_version: None,
            hostname: None,
            architecture: "x86_64".to_owned(),
        };
        let value = serde_json::to_value(platform).expect("platform info serializes");
        assert!(value.get("operatingSystemVersion").is_some());
    }

    #[test]
    fn snapshot_uses_os_reported_values() {
        let value = super::snapshot().expect("operating system information is available");
        assert!(value.total_memory_bytes > 0);
        assert!(value.available_memory_bytes <= value.total_memory_bytes);
        assert!(value.logical_processor_count.unwrap_or_default() > 0);
        assert!(value.operating_system_name.is_some());
        for disk in value.disks {
            assert_eq!(disk.used_bytes + disk.available_bytes, disk.total_bytes);
            if let Some(percent) = disk.usage_percent {
                assert!((0.0..=100.0).contains(&percent));
            }
        }
    }
}
