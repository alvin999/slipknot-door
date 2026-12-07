pub mod export;
pub mod ingestion;
pub mod models;

use export::{delete_photo_file, resolve_export_path, save_exported_file};
use ingestion::{RawExtractor, StorageDetector};
use models::{
    CameraMountInfo, MountDetectionReport, RawPhotoItem, ScanDirectoryResult,
};

// Tauri Commands for Ingestion & Fast Preview (Executed on dedicated threadpool to keep Webview IPC non-blocking)

#[tauri::command]
async fn detect_camera_mounts() -> Result<Vec<CameraMountInfo>, String> {
    tauri::async_runtime::spawn_blocking(|| StorageDetector::detect_mounts())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn detect_camera_mounts_with_report() -> Result<MountDetectionReport, String> {
    tauri::async_runtime::spawn_blocking(|| StorageDetector::detect_mounts_with_report())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn scan_dcim_directory(path: String) -> Result<Vec<RawPhotoItem>, String> {
    tauri::async_runtime::spawn_blocking(move || StorageDetector::scan_directory(&path))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn scan_directory_with_summary(path: String) -> Result<ScanDirectoryResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        StorageDetector::scan_directory_with_summary(&path)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn extract_embedded_jpeg(file_path: String) -> Result<tauri::ipc::Response, String> {
    let frame = tauri::async_runtime::spawn_blocking(move || {
        RawExtractor::extract_preview_frame(&file_path)
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(tauri::ipc::Response::new(frame))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![
            detect_camera_mounts,
            detect_camera_mounts_with_report,
            scan_dcim_directory,
            scan_directory_with_summary,
            extract_embedded_jpeg,
            save_exported_file,
            resolve_export_path,
            delete_photo_file
        ])
        .run(tauri::generate_context!())
        .expect("error while running slipknot-door application");
}
