use std::fs;
use std::path::{Component, Path, PathBuf};

/// 驗證並附加相對子目錄，阻擋 `..`、絕對路徑或磁碟機前綴等路徑遍歷攻擊
fn push_safe_sub_dir(base: &mut PathBuf, sub_dir: Option<String>) -> Result<(), String> {
    if let Some(sub) = sub_dir {
        let sub_trimmed = sub.trim();
        if !sub_trimmed.is_empty() {
            let sub_path = Path::new(sub_trimmed);
            for component in sub_path.components() {
                match component {
                    Component::Normal(part) => base.push(part),
                    Component::CurDir => {}
                    Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                        return Err("不合法的子目錄路徑（禁止包含 .. 或絕對路徑）".to_string());
                    }
                }
            }
        }
    }
    Ok(())
}

/// 驗證單一檔名，禁止空字串、路徑分隔符或特殊目錄名稱
fn validate_safe_filename(filename: &str) -> Result<&str, String> {
    let trimmed = filename.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return Err("檔案名稱不能為空或為保留字".to_string());
    }
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains('\0') {
        return Err("檔案名稱不可包含路徑分隔符或空字元".to_string());
    }
    let mut components = Path::new(trimmed).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => Ok(trimmed),
        _ => Err("不合法的檔案名稱".to_string()),
    }
}

/// Resolve target directory path dynamically using platform-native PathBuf.
/// Automatically handles Windows backslashes (\), Unix forward slashes (/),
/// and optional subdirectories (e.g., date subfolders or raw backup folders).
#[tauri::command]
pub fn resolve_export_path(target_dir: String, sub_dir: Option<String>) -> Result<String, String> {
    let trimmed_dir = target_dir.trim();
    if trimmed_dir.is_empty() {
        return Ok("./Exports".to_string());
    }

    let mut path = PathBuf::from(trimmed_dir);
    push_safe_sub_dir(&mut path, sub_dir)?;

    Ok(path.to_string_lossy().to_string())
}

/// Save exported photo binary directly to the target directory on local disk.
/// Recursively creates parent directories if needed and uses native OS path separators.
#[tauri::command]
pub async fn save_exported_file(
    target_dir: String,
    sub_dir: Option<String>,
    filename: String,
    data: Vec<u8>,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        save_exported_file_sync(target_dir, sub_dir, filename, data)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn save_exported_file_sync(
    target_dir: String,
    sub_dir: Option<String>,
    filename: String,
    data: Vec<u8>,
) -> Result<String, String> {
    let trimmed_dir = target_dir.trim();
    if trimmed_dir.is_empty() {
        return Err("目標目錄不能為空".to_string());
    }

    let safe_filename = validate_safe_filename(&filename)?;

    let mut dest_path = PathBuf::from(trimmed_dir);
    push_safe_sub_dir(&mut dest_path, sub_dir)?;

    // Ensure the entire directory tree exists
    if let Err(e) = fs::create_dir_all(&dest_path) {
        return Err(format!("建立目標目錄失敗 ({}): {}", dest_path.display(), e));
    }

    dest_path.push(safe_filename);

    // Write binary bytes directly to disk
    if let Err(e) = fs::write(&dest_path, &data) {
        return Err(format!("寫入檔案失敗 ({}): {}", dest_path.display(), e));
    }

    Ok(dest_path.to_string_lossy().to_string())
}

/// Delete photo file from physical disk with cross-platform Recycle Bin / Trash support.
/// - On Windows: moves to Recycle Bin via native Shell API (`SHFileOperationW`), avoiding PowerShell startup overhead.
/// - On macOS: attempts to move to Trash via native AppleScript (osascript).
/// - On Linux: attempts to move to Trash via FreeDesktop gio trash.
/// - Falls back to permanent removal (fs::remove_file) if trash is unavailable (e.g. FAT32 memory cards).
#[tauri::command]
pub async fn delete_photo_file(file_path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || delete_photo_file_sync(file_path))
        .await
        .map_err(|e| e.to_string())?
}

fn delete_photo_file_sync(file_path: String) -> Result<(), String> {
    let trimmed = file_path.trim();
    if trimmed.is_empty() {
        return Err("檔案路徑不能為空".to_string());
    }

    let path = PathBuf::from(trimmed);
    let metadata = fs::symlink_metadata(&path)
        .map_err(|_| "檔案不存在或無法存取".to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("僅允許刪除一般檔案，禁止操作目錄或符號連結".to_string());
    }

    // 1. Windows: 直接呼叫原生 SHFileOperationW 移入資源回收筒（避免每次啟動 PowerShell 的數百毫秒延遲）
    #[cfg(target_os = "windows")]
    {
        if send_to_recycle_bin_windows(&path) && !path.exists() {
            return Ok(());
        }
    }

    // 2. macOS: 優先透過 AppleScript 移入廢紙簍 (Trash)（透過 argv 傳遞路徑，避免指令注入）
    #[cfg(target_os = "macos")]
    {
        let script = "on run argv\ntell application \"Finder\" to delete POSIX file (item 1 of argv)\nend run";
        let status = std::process::Command::new("osascript")
            .args(["-e", script, "--"])
            .arg(path.as_os_str())
            .status();

        if let Ok(s) = status {
            if s.success() && !path.exists() {
                return Ok(());
            }
        }
    }

    // 3. Linux: 優先透過 FreeDesktop 的 gio trash 移入回收筒
    #[cfg(target_os = "linux")]
    {
        let status = std::process::Command::new("gio")
            .arg("trash")
            .arg(path.as_os_str())
            .status();

        if let Ok(s) = status {
            if s.success() && !path.exists() {
                return Ok(());
            }
        }
    }

    // 4. 降級：若不支援回收筒（例如外接 FAT32 記憶卡）或上述指令失敗，以標準 remove_file 永久刪除
    fs::remove_file(&path).map_err(|e| format!("刪除磁碟檔案失敗 ({}): {}", path.display(), e))
}

#[cfg(target_os = "windows")]
fn send_to_recycle_bin_windows(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;

    const FO_DELETE: u32 = 0x0003;
    const FOF_SILENT: u16 = 0x0004;
    const FOF_NOCONFIRMATION: u16 = 0x0010;
    const FOF_ALLOWUNDO: u16 = 0x0040;
    const FOF_NOERRORUI: u16 = 0x0400;

    #[repr(C)]
    struct ShFileOpStructW {
        hwnd: *mut std::ffi::c_void,
        w_func: u32,
        p_from: *const u16,
        p_to: *const u16,
        f_flags: u16,
        f_any_operations_aborted: i32,
        h_name_mappings: *mut std::ffi::c_void,
        lpsz_progress_title: *const u16,
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHFileOperationW(lp_file_op: *mut ShFileOpStructW) -> i32;
    }

    // SHFileOperationW 要求 pFrom 必須以兩個連續 null 字元 (\0\0) 結尾
    let wide_from: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain([0u16, 0u16])
        .collect();

    let mut op = ShFileOpStructW {
        hwnd: std::ptr::null_mut(),
        w_func: FO_DELETE,
        p_from: wide_from.as_ptr(),
        p_to: std::ptr::null(),
        f_flags: FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT,
        f_any_operations_aborted: 0,
        h_name_mappings: std::ptr::null_mut(),
        lpsz_progress_title: std::ptr::null(),
    };

    // Safety: wide_from 為 double-null 結尾的合法 UTF-16 緩衝區，且於呼叫期間保持有效
    let res = unsafe { SHFileOperationW(&mut op) };
    res == 0 && op.f_any_operations_aborted == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_traversal_in_sub_dir() {
        let mut base = PathBuf::from("exports");
        assert!(push_safe_sub_dir(&mut base, Some("../secret".to_string())).is_err());
        assert!(push_safe_sub_dir(&mut base, Some("/etc".to_string())).is_err());
    }

    #[test]
    fn allows_valid_nested_sub_dir() {
        let mut base = PathBuf::from("exports");
        assert!(push_safe_sub_dir(&mut base, Some("2026/film".to_string())).is_ok());
        assert_eq!(base, PathBuf::from("exports").join("2026").join("film"));
    }

    #[test]
    fn rejects_unsafe_filenames() {
        assert!(validate_safe_filename("").is_err());
        assert!(validate_safe_filename("..").is_err());
        assert!(validate_safe_filename("../a.jpg").is_err());
        assert!(validate_safe_filename("sub\\a.jpg").is_err());
        assert!(validate_safe_filename("photo.jpg").is_ok());
    }
}
