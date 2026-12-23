use serde::Serialize;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuAdapter {
    pub name: String,
    pub driver_version: Option<String>,
    pub utilization_percent: Option<f32>,
    pub dedicated_memory_used_bytes: Option<u64>,
    pub dedicated_memory_total_bytes: Option<u64>,
    pub shared_memory_used_bytes: Option<u64>,
    pub temperature_celsius: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuInformation {
    pub identification_available: bool,
    pub telemetry_available: bool,
    pub telemetry_status: GpuTelemetryStatus,
    pub adapters: Vec<GpuAdapter>,
    pub unavailable_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum GpuTelemetryStatus {
    Available,
    Unsupported,
    Unavailable,
    PermissionDenied,
}

#[derive(Debug)]
struct NvidiaTelemetry {
    name: String,
    driver_version: Option<String>,
    utilization_percent: Option<f32>,
    memory_used_bytes: Option<u64>,
    memory_total_bytes: Option<u64>,
    temperature_celsius: Option<u32>,
}

pub fn information() -> GpuInformation {
    let mut adapters = identify_adapters();
    let (telemetry, telemetry_error) = match read_nvidia_telemetry() {
        Ok(values) => (values, None),
        Err(error) => {
            log::info!("GPU telemetry unavailable: {error}");
            (Vec::new(), Some(error))
        }
    };

    for value in telemetry {
        if let Some(adapter) = adapters
            .iter_mut()
            .find(|adapter| adapter.name.eq_ignore_ascii_case(&value.name))
        {
            adapter.driver_version = value.driver_version;
            adapter.utilization_percent = value.utilization_percent;
            adapter.dedicated_memory_used_bytes = value.memory_used_bytes;
            adapter.dedicated_memory_total_bytes = value.memory_total_bytes;
            adapter.shared_memory_used_bytes = None;
            adapter.temperature_celsius = value.temperature_celsius;
        } else {
            adapters.push(GpuAdapter {
                name: value.name,
                driver_version: value.driver_version,
                utilization_percent: value.utilization_percent,
                dedicated_memory_used_bytes: value.memory_used_bytes,
                dedicated_memory_total_bytes: value.memory_total_bytes,
                shared_memory_used_bytes: None,
                temperature_celsius: value.temperature_celsius,
            });
        }
    }

    let telemetry_available = adapters.iter().any(has_telemetry);
    let nvidia_adapter_detected = adapters
        .iter()
        .any(|adapter| adapter.name.to_ascii_lowercase().contains("nvidia"));
    let telemetry_status = if telemetry_available {
        GpuTelemetryStatus::Available
    } else if nvidia_adapter_detected {
        if telemetry_error.as_deref().is_some_and(|error| {
            let error = error.to_ascii_lowercase();
            error.contains("permission") || error.contains("access is denied")
        }) {
            GpuTelemetryStatus::PermissionDenied
        } else {
            GpuTelemetryStatus::Unavailable
        }
    } else {
        GpuTelemetryStatus::Unsupported
    };
    let unavailable_reason = match telemetry_status {
        GpuTelemetryStatus::Available => None,
        GpuTelemetryStatus::Unsupported => Some(if adapters.is_empty() {
            "No GPU adapter could be identified by the supported local adapter.".to_owned()
        } else {
            "Live GPU telemetry is not implemented for this adapter or platform.".to_owned()
        }),
        GpuTelemetryStatus::Unavailable => Some(
            telemetry_error
                .unwrap_or_else(|| "The GPU telemetry provider returned no readings.".to_owned()),
        ),
        GpuTelemetryStatus::PermissionDenied => {
            Some("The operating system denied access to GPU telemetry.".to_owned())
        }
    };

    GpuInformation {
        identification_available: !adapters.is_empty(),
        telemetry_available,
        telemetry_status,
        adapters,
        unavailable_reason,
    }
}

fn has_telemetry(adapter: &GpuAdapter) -> bool {
    adapter.utilization_percent.is_some()
        || adapter.dedicated_memory_used_bytes.is_some()
        || adapter.dedicated_memory_total_bytes.is_some()
        || adapter.temperature_celsius.is_some()
}

#[cfg(windows)]
fn identify_adapters() -> Vec<GpuAdapter> {
    use std::mem::size_of;
    use windows::Win32::Graphics::Gdi::{DISPLAY_DEVICEW, EnumDisplayDevicesW};
    use windows::core::PCWSTR;

    let mut adapters = Vec::new();
    let mut seen_device_ids = std::collections::HashSet::new();
    for index in 0..64 {
        let mut device = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        let found = unsafe { EnumDisplayDevicesW(PCWSTR::null(), index, &mut device, 0).as_bool() };
        if !found {
            break;
        }
        let name = String::from_utf16_lossy(&device.DeviceString)
            .trim_matches(char::from(0))
            .trim()
            .to_owned();
        if name.is_empty() {
            continue;
        }
        let device_id = String::from_utf16_lossy(&device.DeviceID)
            .trim_matches(char::from(0))
            .trim()
            .to_owned();
        if !device_id.is_empty() && !seen_device_ids.insert(device_id.to_ascii_lowercase()) {
            continue;
        }
        let driver_version = match driver_version_for_device(&device_id) {
            Ok(version) => version,
            Err(error) => {
                log::debug!("Could not read the display adapter driver version: {error}");
                None
            }
        };
        adapters.push(GpuAdapter {
            name,
            driver_version,
            utilization_percent: None,
            dedicated_memory_used_bytes: None,
            dedicated_memory_total_bytes: None,
            shared_memory_used_bytes: None,
            temperature_celsius: None,
        });
    }
    adapters
}

#[cfg(windows)]
fn driver_version_for_device(device_id: &str) -> Result<Option<String>, String> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};

    let classes = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(
            r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}",
            KEY_READ,
        )
        .map_err(|error| format!("Could not open the display adapter registry class: {error}"))?;

    for key_name in classes
        .enum_keys()
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Could not enumerate display adapter drivers: {error}"))?
    {
        let key = classes
            .open_subkey_with_flags(&key_name, KEY_READ)
            .map_err(|error| format!("Could not read display adapter driver data: {error}"))?;
        let matching_device_id: Result<String, _> = key.get_value("MatchingDeviceId");
        let Ok(matching_device_id) = matching_device_id else {
            continue;
        };
        if device_id
            .to_ascii_lowercase()
            .starts_with(&matching_device_id.to_ascii_lowercase())
        {
            let driver_version: Result<String, _> = key.get_value("DriverVersion");
            return Ok(driver_version.ok());
        }
    }
    Ok(None)
}

#[cfg(not(windows))]
fn identify_adapters() -> Vec<GpuAdapter> {
    Vec::new()
}

#[cfg(windows)]
fn read_nvidia_telemetry() -> Result<Vec<NvidiaTelemetry>, String> {
    let system_root = std::env::var_os("SystemRoot")
        .ok_or_else(|| "Windows system directory is unavailable".to_owned())?;
    let executable = std::path::PathBuf::from(system_root)
        .join("System32")
        .join("nvidia-smi.exe");
    if !executable.is_file() {
        return Err("nvidia-smi was not found in the Windows system directory".to_owned());
    }

    let mut child = Command::new(executable)
    .args([
      "--query-gpu=name,driver_version,utilization.gpu,memory.used,memory.total,temperature.gpu",
      "--format=csv,noheader,nounits",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .spawn()
    .map_err(|error| format!("Could not start nvidia-smi: {error}"))?;

    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if child
            .try_wait()
            .map_err(|error| format!("Could not check nvidia-smi: {error}"))?
            .is_some()
        {
            let output = child
                .wait_with_output()
                .map_err(|error| format!("Could not read nvidia-smi output: {error}"))?;
            if !output.status.success() {
                return Err("nvidia-smi reported that telemetry is unavailable".to_owned());
            }
            return parse_nvidia_smi_csv(&String::from_utf8_lossy(&output.stdout));
        }
        if Instant::now() >= deadline {
            child
                .kill()
                .map_err(|error| format!("Could not stop timed-out nvidia-smi: {error}"))?;
            let _ = child.wait();
            return Err("nvidia-smi exceeded the two-second time limit".to_owned());
        }
        thread::sleep(Duration::from_millis(40));
    }
}

#[cfg(not(windows))]
fn read_nvidia_telemetry() -> Result<Vec<NvidiaTelemetry>, String> {
    Err("NVIDIA telemetry is not configured for this platform".to_owned())
}

fn parse_nvidia_smi_csv(output: &str) -> Result<Vec<NvidiaTelemetry>, String> {
    output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let fields: Vec<_> = line.split(',').map(str::trim).collect();
            if fields.len() != 6 || fields[0].is_empty() {
                return Err("nvidia-smi returned an unexpected telemetry row".to_owned());
            }
            Ok(NvidiaTelemetry {
                name: fields[0].to_owned(),
                driver_version: nonempty(fields[1]),
                utilization_percent: parse_number(fields[2])
                    .filter(|value: &f32| (0.0..=100.0).contains(value)),
                memory_used_bytes: parse_number(fields[3]).and_then(mib_to_bytes),
                memory_total_bytes: parse_number(fields[4]).and_then(mib_to_bytes),
                temperature_celsius: parse_number(fields[5]).filter(|value: &u32| *value <= 200),
            })
        })
        .collect()
}

fn nonempty(value: &str) -> Option<String> {
    (!value.is_empty() && !value.eq_ignore_ascii_case("n/a")).then(|| value.to_owned())
}

fn parse_number<T: std::str::FromStr>(value: &str) -> Option<T> {
    if value.is_empty() || value.eq_ignore_ascii_case("n/a") {
        None
    } else {
        value.parse().ok()
    }
}

fn mib_to_bytes(value: u64) -> Option<u64> {
    value.checked_mul(1024 * 1024)
}

#[cfg(test)]
mod tests {
    use super::{
        GpuAdapter, GpuInformation, GpuTelemetryStatus, has_telemetry, parse_nvidia_smi_csv,
    };

    #[test]
    fn unavailable_gpu_metrics_serialize_as_null_not_zero() {
        let value = GpuInformation {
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
            unavailable_reason: Some("Live metrics unavailable".to_owned()),
        };
        let value = serde_json::to_value(value).expect("GPU information serializes");
        assert_eq!(value["identificationAvailable"], true);
        assert_eq!(value["telemetryAvailable"], false);
        assert!(value["adapters"][0]["utilizationPercent"].is_null());
        assert!(value["adapters"][0]["temperatureCelsius"].is_null());
    }

    #[test]
    fn parses_supported_nvidia_metrics_and_keeps_unavailable_values_null() {
        let values = parse_nvidia_smi_csv("NVIDIA Test Adapter, 555.12, 42, 1024, 8192, 55\n")
            .expect("valid row");
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].name, "NVIDIA Test Adapter");
        assert_eq!(values[0].utilization_percent, Some(42.0));
        assert_eq!(values[0].memory_used_bytes, Some(1024 * 1024 * 1024));
        assert_eq!(values[0].memory_total_bytes, Some(8192 * 1024 * 1024));
        assert_eq!(values[0].temperature_celsius, Some(55));

        let values = parse_nvidia_smi_csv("NVIDIA Test Adapter, N/A, N/A, N/A, N/A, N/A\n")
            .expect("valid row");
        assert_eq!(values[0].driver_version, None);
        assert_eq!(values[0].utilization_percent, None);
        assert_eq!(values[0].memory_used_bytes, None);
    }

    #[test]
    fn rejects_malformed_rows_and_out_of_range_utilization() {
        assert!(parse_nvidia_smi_csv("incomplete").is_err());
        let values = parse_nvidia_smi_csv("NVIDIA Test Adapter, 555.12, 150, 10, 100, 30\n")
            .expect("valid row");
        assert_eq!(values[0].utilization_percent, None);
    }

    #[test]
    fn dedicated_memory_counts_as_telemetry_without_usage() {
        let adapter = GpuAdapter {
            name: "Detected adapter".to_owned(),
            driver_version: None,
            utilization_percent: None,
            dedicated_memory_used_bytes: Some(1024),
            dedicated_memory_total_bytes: Some(2048),
            shared_memory_used_bytes: None,
            temperature_celsius: None,
        };
        assert!(has_telemetry(&adapter));
    }
}
