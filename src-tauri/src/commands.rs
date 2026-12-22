use crate::gpu_info::{self, GpuInformation};
use crate::system_info::{self, PlatformInfo, SystemSnapshot};

#[tauri::command]
pub fn get_system_snapshot() -> Result<SystemSnapshot, String> {
    system_info::snapshot().inspect_err(|error| log::error!("System snapshot failed: {error}"))
}

#[tauri::command]
pub fn get_platform_info() -> PlatformInfo {
    system_info::platform_info()
}

#[tauri::command]
pub fn get_gpu_information() -> GpuInformation {
    gpu_info::information()
}
