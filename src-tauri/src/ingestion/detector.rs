use crate::ingestion::raw_extractor::RawExtractor;
use crate::models::{CameraMountInfo, MountDetectionReport, RawPhotoItem, ScanDirectoryResult};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

const RAW_EXTENSIONS: &[&str] = &[
    "arw", "srf", "sr2", // Sony
    "cr2", "cr3", "crw", // Canon
    "nef", "nrw", // Nikon
    "raf", // Fujifilm
    "rw2", // Panasonic / Lumix
    "orf", // Olympus / OM System
    "pef", "ptx", // Pentax / Ricoh
    "rwl", // Leica
    "3fr", "fff", // Hasselblad
    "iiq", // Phase One
    "srw", // Samsung
    "x3f", // Sigma
    "dng", // Adobe DNG
    "jpg", "jpeg", // Standard JPEG
    "png", "webp", // Standard Image
];

const RAW_ONLY_EXTENSIONS: &[&str] = &[
    "arw", "srf", "sr2", "cr2", "cr3", "crw", "nef", "nrw", "raf", "rw2", "orf", "pef", "ptx",
    "rwl", "3fr", "fff", "iiq", "srw", "x3f", "dng",
];

const STANDARD_IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp"];

pub struct StorageDetector;

impl StorageDetector {
    /// Unescape octal escape sequences in /proc/mounts paths (e.g. \040 -> space, \011 -> tab, \134 -> \)
    #[cfg(any(target_os = "linux", test))]
    fn unescape_proc_mounts_path(raw: &str) -> String {
        let bytes = raw.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'\\' && i + 3 < bytes.len() {
                let d1 = bytes[i + 1];
                let d2 = bytes[i + 2];
                let d3 = bytes[i + 3];
                if (b'0'..=b'7').contains(&d1)
                    && (b'0'..=b'7').contains(&d2)
                    && (b'0'..=b'7').contains(&d3)
                {
                    let val = ((d1 - b'0') << 6) | ((d2 - b'0') << 3) | (d3 - b'0');
                    out.push(val);
                    i += 4;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        }
        String::from_utf8_lossy(&out).to_string()
    }

    /// Locate DCIM folder directly under mount_path or one level deeper (common on MTP devices like store_00010001/DCIM)
    fn find_dcim_dir(mount_path: &Path) -> Option<PathBuf> {
        for name in ["DCIM", "dcim"] {
            let direct = mount_path.join(name);
            if direct.exists() && direct.is_dir() {
                return Some(direct);
            }
        }
        if let Ok(entries) = fs::read_dir(mount_path) {
            for entry in entries.flatten() {
                let sub = entry.path();
                if sub.is_dir() {
                    for name in ["DCIM", "dcim"] {
                        let nested = sub.join(name);
                        if nested.exists() && nested.is_dir() {
                            return Some(nested);
                        }
                    }
                }
            }
        }
        None
    }

    /// Detect external storage mounts and camera DCIM directories using OS mount tables
    /// Zero hardcoded vendor names, zero hardcoded path assumptions.
    pub fn detect_mounts() -> Vec<CameraMountInfo> {
        Self::detect_mounts_with_report().mounts
    }

    /// Detect mounts with diagnostic telemetry for interactive UI feedback
    pub fn detect_mounts_with_report() -> MountDetectionReport {
        let start = Instant::now();
        let mut results = Vec::new();
        let (mount_points, mut notes) = Self::get_system_mount_points_with_protocol();
        let checked_points = mount_points.len();

        for (mount_path, protocol) in mount_points {
            if !mount_path.exists() || !mount_path.is_dir() {
                continue;
            }

            let raw_dirname = mount_path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| mount_path.to_string_lossy().to_string());

            let dcim_path = Self::find_dcim_dir(&mount_path);
            let is_camera = dcim_path.is_some() || protocol == "mtp" || protocol == "ptp";
            let scan_root = dcim_path.as_deref().unwrap_or(&mount_path);

            let file_count = if dcim_path.is_some() {
                Self::count_raw_files(scan_root)
            } else {
                // For external disks without DCIM, only count genuine camera RAW files (exclude loose JPG/PNG/WebP)
                Self::count_shallow_raw_files(&mount_path, 2, false)
            };

            let mut resolved_camera_model: Option<String> = None;

            // Dynamically resolve real camera model from image binary EXIF header
            let volume_name = if file_count > 0 {
                if let Some(first_photo) = Self::find_first_image(scan_root, dcim_path.is_some()) {
                    if let Ok(preview) =
                        RawExtractor::extract_preview(&first_photo.to_string_lossy())
                    {
                        let model = preview.exif.camera_model.trim().to_string();
                        let is_fallback_label = model.is_empty()
                            || model.ends_with("相機檔案")
                            || model.ends_with("影像");
                        if !is_fallback_label {
                            resolved_camera_model = Some(model.clone());
                            format!("{} ({})", model, raw_dirname)
                        } else {
                            raw_dirname
                        }
                    } else {
                        raw_dirname
                    }
                } else {
                    raw_dirname
                }
            } else {
                raw_dirname
            };

            if is_camera || file_count > 0 {
                results.push(CameraMountInfo {
                    mount_path: mount_path.to_string_lossy().to_string(),
                    volume_name,
                    dcim_path: dcim_path.map(|p| p.to_string_lossy().to_string()),
                    file_count,
                    is_camera,
                    protocol: Some(protocol),
                    camera_model: resolved_camera_model,
                });
            }
        }

        if results.is_empty() {
            notes.push(format!(
                "已檢查 {} 個系統掛載點，未發現 DCIM 或相機相片目錄",
                checked_points
            ));
        } else {
            notes.push(format!(
                "已檢查 {} 個系統掛載點，發現 {} 個可用裝置",
                checked_points,
                results.len()
            ));
        }

        MountDetectionReport {
            mounts: results,
            checked_points,
            elapsed_ms: start.elapsed().as_millis() as u64,
            notes,
        }
    }

    fn count_shallow_raw_files(dir: &Path, max_depth: usize, include_standard_images: bool) -> usize {
        if max_depth == 0 {
            return 0;
        }
        let allowed_exts = if include_standard_images {
            RAW_EXTENSIONS
        } else {
            RAW_ONLY_EXTENSIONS
        };
        let mut count = 0;
        if let Ok(entries) = fs::read_dir(dir) {
            let mut stems = HashSet::new();
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                        if name.starts_with('.')
                            || name == "System Volume Information"
                            || name == "$RECYCLE.BIN"
                        {
                            continue;
                        }
                    }
                    count += Self::count_shallow_raw_files(&path, max_depth - 1, include_standard_images);
                } else if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
                    if allowed_exts.contains(&ext.to_lowercase().as_str()) {
                        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                            stems.insert(stem.to_uppercase());
                        } else {
                            count += 1;
                        }
                    }
                }
            }
            count += stems.len();
        }
        count
    }

    /// Read dynamic mount points directly from standard OS system tables and user-space MTP/GVFS mounts
    fn get_system_mount_points_with_protocol() -> (Vec<(PathBuf, String)>, Vec<String>) {
        let mut mount_points: Vec<(PathBuf, String)> = Vec::new();
        let mut seen: HashSet<PathBuf> = HashSet::new();
        let mut notes: Vec<String> = Vec::new();

        let mut push_unique = |path: PathBuf, protocol: &str| {
            if path.exists() && path.is_dir() && seen.insert(path.clone()) {
                mount_points.push((path, protocol.to_string()));
            }
        };

        #[cfg(target_os = "linux")]
        {
            // Read active kernel mount table from /proc/mounts (with octal unescaping)
            if let Ok(contents) = fs::read_to_string("/proc/mounts") {
                for line in contents.lines() {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 2 {
                        let dev = parts[0];
                        let target = Self::unescape_proc_mounts_path(parts[1]);

                        // 1. Real block devices (e.g., /dev/sd*, /dev/nvme*, /dev/mmcblk*)
                        if dev.starts_with("/dev/") {
                            let path = PathBuf::from(&target);
                            if target != "/"
                                && !target.starts_with("/boot")
                                && !target.starts_with("/sys")
                                && !target.starts_with("/proc")
                                && !target.starts_with("/dev")
                                && !target.starts_with("/snap")
                                && !target.starts_with("/var")
                                && !target.starts_with("/home")
                            {
                                push_unique(path, "usb-storage");
                            }
                        } else if dev == "gvfsd-fuse" || target.ends_with("/gvfs") {
                            // 2. GVFS user-space MTP / PTP (gphoto2) camera mounts
                            let gvfs_root = PathBuf::from(&target);
                            if let Ok(entries) = fs::read_dir(&gvfs_root) {
                                for entry in entries.flatten() {
                                    let p = entry.path();
                                    let name = entry.file_name().to_string_lossy().to_lowercase();
                                    if name.starts_with("gphoto2:") {
                                        push_unique(p, "ptp");
                                    } else if name.starts_with("mtp:") {
                                        push_unique(p, "mtp");
                                    } else {
                                        push_unique(p, "mtp");
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // 3. Fallback scan of /run/user/*/gvfs and /media/*, /run/media/* for automounted cards
            if let Ok(run_user) = fs::read_dir("/run/user") {
                for uid_entry in run_user.flatten() {
                    let gvfs_dir = uid_entry.path().join("gvfs");
                    if gvfs_dir.is_dir() {
                        if let Ok(entries) = fs::read_dir(&gvfs_dir) {
                            for entry in entries.flatten() {
                                let p = entry.path();
                                let name = entry.file_name().to_string_lossy().to_lowercase();
                                let proto = if name.starts_with("gphoto2:") {
                                    "ptp"
                                } else {
                                    "mtp"
                                };
                                push_unique(p, proto);
                            }
                        }
                    }
                }
            }

            for base in ["/media", "/run/media"] {
                let base_path = Path::new(base);
                if base_path.is_dir() {
                    if let Ok(users) = fs::read_dir(base_path) {
                        for user_entry in users.flatten() {
                            let u_path = user_entry.path();
                            if u_path.is_dir() {
                                if let Ok(vols) = fs::read_dir(&u_path) {
                                    for vol in vols.flatten() {
                                        push_unique(vol.path(), "usb-storage");
                                    }
                                }
                            }
                        }
                    }
                }
            }

            notes.push("Linux 偵測來源：/proc/mounts、GVFS (MTP/PTP)、/media".to_string());
        }

        #[cfg(target_os = "macos")]
        {
            if let Ok(entries) = fs::read_dir("/Volumes") {
                for entry in entries.flatten() {
                    let p = entry.path();
                    push_unique(p, "usb-storage");
                }
            }
            notes.push("macOS 偵測來源：/Volumes".to_string());
        }

        #[cfg(target_os = "windows")]
        {
            for drive_letter in b'D'..=b'Z' {
                let drive_str = format!("{}:\\", drive_letter as char);
                if Self::is_removable_drive(&drive_str) {
                    let path = PathBuf::from(&drive_str);
                    push_unique(path, "usb-storage");
                }
            }
            notes.push("Windows 偵測來源：可移除式磁碟機代號 D–Z (GetDriveTypeW)".to_string());
        }

        (mount_points, notes)
    }

    #[cfg(target_os = "windows")]
    fn is_removable_drive(drive_root: &str) -> bool {
        use std::os::windows::ffi::OsStrExt;
        const DRIVE_REMOVABLE: u32 = 2;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetDriveTypeW(lp_root_path_name: *const u16) -> u32;
        }
        let wide: Vec<u16> = std::ffi::OsStr::new(drive_root)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // Safety: wide is a null-terminated UTF-16 buffer valid for the duration of the FFI call.
        unsafe { GetDriveTypeW(wide.as_ptr()) == DRIVE_REMOVABLE }
    }

    /// Find the first image in directory recursively for binary EXIF extraction
    fn find_first_image(dir: &Path, include_standard_images: bool) -> Option<PathBuf> {
        let allowed_exts = if include_standard_images {
            RAW_EXTENSIONS
        } else {
            RAW_ONLY_EXTENSIONS
        };
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    if let Some(found) = Self::find_first_image(&path, include_standard_images) {
                        return Some(found);
                    }
                } else if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
                    if allowed_exts.contains(&ext.to_lowercase().as_str()) {
                        return Some(path);
                    }
                }
            }
        }
        None
    }

    /// Count supported RAW & JPEG images in directory recursively.
    /// Deduplicates RAW+JPEG pairs sharing the same file stem to report authentic shutter exposures.
    fn count_raw_files(dir: &Path) -> usize {
        let mut count = 0;
        if let Ok(entries) = fs::read_dir(dir) {
            let mut stems = HashSet::new();
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    count += Self::count_raw_files(&path);
                } else if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
                    if RAW_EXTENSIONS.contains(&ext.to_lowercase().as_str()) {
                        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                            stems.insert(stem.to_uppercase());
                        } else {
                            count += 1;
                        }
                    }
                }
            }
            count += stems.len();
        }
        count
    }

    /// Scan directory and list raw photos with diagnostic summary
    pub fn scan_directory_with_summary(dir_path: &str) -> Result<ScanDirectoryResult, String> {
        let path = Path::new(dir_path);
        if !path.exists() || !path.is_dir() {
            return Err(format!("Directory does not exist: {}", dir_path));
        }

        let mut items = Vec::new();
        let mut skipped_count = 0;
        let mut skipped_exts_set = HashSet::new();

        Self::collect_photos_with_stats(
            path,
            &mut items,
            &mut skipped_count,
            &mut skipped_exts_set,
            0,
        );

        let mut skipped_extensions: Vec<String> = skipped_exts_set.into_iter().collect();
        skipped_extensions.sort();

        Ok(ScanDirectoryResult {
            items,
            skipped_count,
            skipped_extensions,
        })
    }

    /// Scan directory and list raw photos (legacy compatible interface)
    pub fn scan_directory(dir_path: &str) -> Result<Vec<RawPhotoItem>, String> {
        Self::scan_directory_with_summary(dir_path).map(|res| res.items)
    }

    fn collect_photos_with_stats(
        dir: &Path,
        items: &mut Vec<RawPhotoItem>,
        skipped_count: &mut usize,
        skipped_exts: &mut HashSet<String>,
        depth: usize,
    ) {
        if depth > 4 {
            return; // prevent excessive depth recursion
        }

        if let Ok(entries) = fs::read_dir(dir) {
            // Group files in current directory by file stem to seamlessly pair RAW + JPEG/Image
            let mut sub_dirs = Vec::new();
            let mut stem_groups: HashMap<
                String,
                (
                    Option<(PathBuf, String, u64)>,
                    Option<(PathBuf, String, u64)>,
                ),
            > = HashMap::new();

            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    sub_dirs.push(path);
                } else if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
                    let ext_lower = ext.to_lowercase();
                    let is_raw = RAW_ONLY_EXTENSIONS.contains(&ext_lower.as_str());
                    let is_img = STANDARD_IMAGE_EXTENSIONS.contains(&ext_lower.as_str());

                    if is_raw || is_img {
                        let filename = entry.file_name().to_string_lossy().to_string();
                        let file_size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                        let stem = path
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string().to_uppercase())
                            .unwrap_or_else(|| filename.to_uppercase());

                        let entry_slot = stem_groups.entry(stem).or_insert((None, None));
                        if is_raw {
                            entry_slot.0 = Some((path, ext_lower, file_size));
                        } else if is_img {
                            entry_slot.1 = Some((path, ext_lower, file_size));
                        }
                    } else {
                        // 記錄未支援或略過的檔案格式，提供載入精準反饋
                        *skipped_count += 1;
                        skipped_exts.insert(ext_lower);
                    }
                } else {
                    *skipped_count += 1;
                }
            }

            // Convert pairs/singles into RawPhotoItem entries
            // Sort keys to maintain deterministic chronological / filename ordering
            let mut sorted_stems: Vec<String> = stem_groups.keys().cloned().collect();
            sorted_stems.sort();

            for stem in sorted_stems {
                if let Some((raw_opt, jpeg_opt)) = stem_groups.remove(&stem) {
                    let frame_no = format!("{:02}A", items.len() + 1);
                    match (raw_opt, jpeg_opt) {
                        (
                            Some((raw_path, raw_ext, raw_size)),
                            Some((jpg_path, _jpg_ext, _jpg_size)),
                        ) => {
                            // RAW + JPEG Pair (Prioritize RAW as primary plate, attach JPEG as sidecar)
                            let filename = raw_path
                                .file_name()
                                .map(|f| f.to_string_lossy().to_string())
                                .unwrap_or_default();
                            items.push(RawPhotoItem {
                                file_path: raw_path.to_string_lossy().to_string(),
                                filename,
                                file_size: raw_size,
                                extension: raw_ext,
                                frame_no,
                                exif: None,
                                sidecar_path: Some(jpg_path.to_string_lossy().to_string()),
                                format_type: "pair".to_string(),
                            });
                        }
                        (Some((raw_path, raw_ext, raw_size)), None) => {
                            // Single RAW
                            let filename = raw_path
                                .file_name()
                                .map(|f| f.to_string_lossy().to_string())
                                .unwrap_or_default();
                            items.push(RawPhotoItem {
                                file_path: raw_path.to_string_lossy().to_string(),
                                filename,
                                file_size: raw_size,
                                extension: raw_ext,
                                frame_no,
                                exif: None,
                                sidecar_path: None,
                                format_type: "raw".to_string(),
                            });
                        }
                        (None, Some((jpg_path, jpg_ext, jpg_size))) => {
                            // Single Image / JPEG
                            let filename = jpg_path
                                .file_name()
                                .map(|f| f.to_string_lossy().to_string())
                                .unwrap_or_default();
                            items.push(RawPhotoItem {
                                file_path: jpg_path.to_string_lossy().to_string(),
                                filename,
                                file_size: jpg_size,
                                extension: jpg_ext,
                                frame_no,
                                exif: None,
                                sidecar_path: None,
                                format_type: "image".to_string(),
                            });
                        }
                        (None, None) => {}
                    }
                }
            }

            for sub_dir in sub_dirs {
                Self::collect_photos_with_stats(
                    &sub_dir,
                    items,
                    skipped_count,
                    skipped_exts,
                    depth + 1,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StorageDetector;

    #[test]
    fn test_unescape_proc_mounts_path() {
        assert_eq!(
            StorageDetector::unescape_proc_mounts_path("/media/alvin/EOS\\040DIGITAL"),
            "/media/alvin/EOS DIGITAL"
        );
        assert_eq!(
            StorageDetector::unescape_proc_mounts_path("/media/alvin/NIKON\\040Z6\\011II"),
            "/media/alvin/NIKON Z6\tII"
        );
    }

    #[test]
    fn test_find_dcim_dir_nested_mtp() {
        let base = std::env::temp_dir().join("slipknot_test_mtp_mount");
        let nested_dcim = base.join("store_00010001").join("DCIM");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&nested_dcim).unwrap();

        let found = StorageDetector::find_dcim_dir(&base);
        assert_eq!(found, Some(nested_dcim));

        let _ = std::fs::remove_dir_all(&base);
    }
}
