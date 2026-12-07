use crate::models::{EmbeddedPreviewMeta, ExifMetadata};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::Instant;

pub struct RawExtractor;

impl RawExtractor {
    /// Fast-path extractor that reads the embedded preview image and optical EXIF
    /// directly from headers/containers, avoiding expensive full RAW demosaicing.
    pub fn extract_preview_bytes(
        file_path_str: &str,
    ) -> Result<(EmbeddedPreviewMeta, Vec<u8>), String> {
        let start_time = Instant::now();
        let path = Path::new(file_path_str);

        if !path.exists() {
            return Err(format!("File does not exist: {}", file_path_str));
        }

        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();

        let mut file = File::open(path).map_err(|e| format!("Cannot open file: {}", e))?;
        let metadata = file
            .metadata()
            .map_err(|e| format!("Cannot read metadata: {}", e))?;
        let file_size = metadata.len();

        let (raw_buffer, jpeg_bytes, mime_type) = match ext.as_str() {
            "jpg" | "jpeg" => {
                let mut buffer = Vec::with_capacity(file_size as usize);
                file.read_to_end(&mut buffer).map_err(|e| e.to_string())?;
                (None, buffer, "image/jpeg".to_string())
            }
            "png" => {
                let mut buffer = Vec::with_capacity(file_size as usize);
                file.read_to_end(&mut buffer).map_err(|e| e.to_string())?;
                (None, buffer, "image/png".to_string())
            }
            "webp" => {
                let mut buffer = Vec::with_capacity(file_size as usize);
                file.read_to_end(&mut buffer).map_err(|e| e.to_string())?;
                (None, buffer, "image/webp".to_string())
            }
            "raf" => {
                let bytes = Self::extract_from_fuji_raf(&mut file)?;
                (None, bytes, "image/jpeg".to_string())
            }
            "cr3" => {
                let bytes = Self::extract_from_cr3(&mut file, file_size)?;
                (None, bytes, "image/jpeg".to_string())
            }
            _ => {
                // TIFF-based RAW files (ARW, NEF, CR2, DNG, RW2, ORF, PEF, RWL, 3FR, IIQ, etc.)
                let (buf, jpeg) = Self::extract_from_tiff_raw_with_buffer(&mut file, file_size)?;
                (Some(buf), jpeg, "image/jpeg".to_string())
            }
        };

        let extraction_time_ms = start_time.elapsed().as_millis() as u64;

        // Extract real optical EXIF metadata directly from RAW TIFF header, falling back to JPEG payload
        let exif = if ext == "png" || ext == "webp" {
            ExifMetadata {
                camera_model: format!("{} 影像", ext.to_uppercase()),
                lens_model: "標準鏡頭".to_string(),
                iso: 100,
                shutter_speed: "--".to_string(),
                aperture: "--".to_string(),
                focal_length: "--".to_string(),
                date_time: "--".to_string(),
                color_space: Some("sRGB".to_string()),
                exposure_bias: None,
                exposure_program: None,
                metering_mode: None,
                color_temp: None,
                tint: None,
                flash: None,
            }
        } else {
            Self::extract_comprehensive_exif(raw_buffer.as_deref(), &jpeg_bytes, path)
        };

        let meta = EmbeddedPreviewMeta {
            file_path: file_path_str.to_string(),
            mime_type,
            extraction_time_ms,
            exif,
        };

        Ok((meta, jpeg_bytes))
    }

    /// 將預覽圖 metadata JSON 與原始二進位影像封裝為單一 Binary Frame：
    /// `[4-byte LE u32 json_len][json_utf8_bytes][raw_image_bytes]`
    pub fn extract_preview_frame(file_path_str: &str) -> Result<Vec<u8>, String> {
        let (meta, image_bytes) = Self::extract_preview_bytes(file_path_str)?;
        Self::encode_preview_frame(&meta, &image_bytes)
    }

    /// 編碼 Binary Frame 供 Tauri `ipc::Response` 直接零 Base64 傳送給前端
    pub fn encode_preview_frame(
        meta: &EmbeddedPreviewMeta,
        image_bytes: &[u8],
    ) -> Result<Vec<u8>, String> {
        let meta_json = serde_json::to_vec(meta).map_err(|e| e.to_string())?;
        let meta_len = u32::try_from(meta_json.len())
            .map_err(|_| "Preview metadata exceeds 4GB limit".to_string())?;

        let mut frame = Vec::with_capacity(4 + meta_json.len() + image_bytes.len());
        frame.extend_from_slice(&meta_len.to_le_bytes());
        frame.extend_from_slice(&meta_json);
        frame.extend_from_slice(image_bytes);
        Ok(frame)
    }

    /// Extract embedded preview and raw header buffer from TIFF-based RAW files (ARW, NEF, CR2, DNG)
    fn extract_from_tiff_raw_with_buffer(
        file: &mut File,
        file_size: u64,
    ) -> Result<(Vec<u8>, Vec<u8>), String> {
        // 先只讀取前 1MB 解析 TIFF IFD 與 EXIF，大幅降低慢速 USB 相機 I/O 負擔
        let stage1_len = std::cmp::min(file_size, 1024 * 1024) as usize;
        let mut buffer = vec![0u8; stage1_len];
        file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        file.read_exact(&mut buffer).map_err(|e| e.to_string())?;

        // 1. Direct TIFF Preview Tag Resolution (Exact offset & length, zero guess work)
        if let Some((offset, length)) = Self::find_tiff_preview_tags(&buffer) {
            if offset + length <= buffer.len() {
                if let Some(valid_jpeg) =
                    Self::validate_or_trim_jpeg(&buffer[offset..offset + length])
                {
                    let valid_vec = valid_jpeg.to_vec();
                    return Ok((buffer, valid_vec));
                }
            } else if (offset as u64) < file_size {
                let actual_len = std::cmp::min(length as u64, file_size - offset as u64) as usize;
                let mut jpeg_bytes = vec![0u8; actual_len];
                if file.seek(SeekFrom::Start(offset as u64)).is_ok()
                    && file.read_exact(&mut jpeg_bytes).is_ok()
                {
                    if let Some(valid_len) =
                        Self::validate_or_trim_jpeg(&jpeg_bytes).map(|v| v.len())
                    {
                        let final_jpeg = if valid_len == jpeg_bytes.len() {
                            jpeg_bytes
                        } else {
                            jpeg_bytes[..valid_len].to_vec()
                        };
                        return Ok((buffer, final_jpeg));
                    }
                }
            }
        }

        // 2. Fallback: 若前 1MB 找不到有效預覽圖 Tag，再擴展讀取至 16MB 進行二進位 JPEG 掃描
        let largest_jpeg = Self::scan_embedded_jpegs_fallback(file, file_size, Some(&mut buffer))?;
        Ok((buffer, largest_jpeg))
    }

    /// Fallback: 讀取檔案前段最多 16MB 並掃描出最大的內嵌 JPEG
    fn scan_embedded_jpegs_fallback(
        file: &mut File,
        file_size: u64,
        existing_buf: Option<&mut Vec<u8>>,
    ) -> Result<Vec<u8>, String> {
        let stage2_len = std::cmp::min(file_size, 16 * 1024 * 1024) as usize;
        let mut owned_buf;
        let buffer = match existing_buf {
            Some(buf) => buf,
            None => {
                owned_buf = Vec::new();
                &mut owned_buf
            }
        };

        if stage2_len > buffer.len() {
            let prev_len = buffer.len();
            buffer.resize(stage2_len, 0);
            file.seek(SeekFrom::Start(prev_len as u64))
                .map_err(|e| e.to_string())?;
            file.read_exact(&mut buffer[prev_len..])
                .map_err(|e| e.to_string())?;
        }

        let candidates = Self::find_embedded_jpegs(buffer)?;
        candidates
            .into_iter()
            .max_by_key(|bytes| bytes.len())
            .ok_or_else(|| "Failed to find preview candidate".to_string())
    }

    /// 驗證擷取出的 JPEG 位元組切片是否完整（以 SOI 0xFF 0xD8 開頭且以 EOI 0xFF 0xD9 結尾）
    /// 若尾端有填充位元組（例如 0x00），嘗試透過 `parse_jpeg_end` 裁切至真實 EOI
    fn validate_or_trim_jpeg(bytes: &[u8]) -> Option<&[u8]> {
        if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
            return None;
        }
        let len = bytes.len();
        if bytes[len - 2] == 0xFF && bytes[len - 1] == 0xD9 {
            return Some(bytes);
        }
        if let Some(eoi) = Self::parse_jpeg_end(bytes, 0) {
            if eoi > 24 * 1024 {
                return Some(&bytes[..eoi]);
            }
        }
        None
    }

    /// Read preview offset and byte count from TIFF IFD0 and SubIFDs
    fn find_tiff_preview_tags(buf: &[u8]) -> Option<(usize, usize)> {
        if buf.len() < 16 {
            return None;
        }
        let is_little_endian = buf[0] == b'I' && buf[1] == b'I';
        if !is_little_endian && !(buf[0] == b'M' && buf[1] == b'M') {
            return None;
        }

        let read_u16 = |offset: usize| -> Option<u16> {
            if offset + 2 <= buf.len() {
                if is_little_endian {
                    Some(u16::from_le_bytes([buf[offset], buf[offset + 1]]))
                } else {
                    Some(u16::from_be_bytes([buf[offset], buf[offset + 1]]))
                }
            } else {
                None
            }
        };

        let read_u32 = |offset: usize| -> Option<u32> {
            if offset + 4 <= buf.len() {
                if is_little_endian {
                    Some(u32::from_le_bytes([
                        buf[offset],
                        buf[offset + 1],
                        buf[offset + 2],
                        buf[offset + 3],
                    ]))
                } else {
                    Some(u32::from_be_bytes([
                        buf[offset],
                        buf[offset + 1],
                        buf[offset + 2],
                        buf[offset + 3],
                    ]))
                }
            } else {
                None
            }
        };

        let ifd0_offset = read_u32(4)? as usize;
        let mut check_ifds = vec![ifd0_offset];
        let mut visited = std::collections::HashSet::new();
        let mut best_preview: Option<(usize, usize)> = None;

        while let Some(ifd_off) = check_ifds.pop() {
            if !visited.insert(ifd_off) || ifd_off + 2 > buf.len() {
                continue;
            }

            let entry_count = match read_u16(ifd_off) {
                Some(c) => c,
                None => continue,
            };

            let mut curr = ifd_off + 2;
            let mut jpeg_off = None;
            let mut jpeg_len = None;
            let mut strip_off = None;
            let mut strip_len = None;

            for _ in 0..entry_count {
                if let (Some(tag), Some(count), Some(val_offset)) =
                    (read_u16(curr), read_u32(curr + 4), read_u32(curr + 8))
                {
                    match tag {
                        0x0201 => {
                            // JPEGInterchangeFormat
                            jpeg_off = Some(val_offset as usize);
                        }
                        0x0202 => {
                            // JPEGInterchangeFormatLength
                            jpeg_len = Some(val_offset as usize);
                        }
                        0x0111 => {
                            // StripOffsets
                            let off = if count == 1 {
                                val_offset as usize
                            } else {
                                read_u32(val_offset as usize).unwrap_or(0) as usize
                            };
                            strip_off = Some(off);
                        }
                        0x0117 => {
                            // StripByteCounts
                            let len = if count == 1 {
                                val_offset as usize
                            } else {
                                read_u32(val_offset as usize).unwrap_or(0) as usize
                            };
                            strip_len = Some(len);
                        }
                        0x014A => {
                            // SubIFDs: count == 1 時 val_offset 本身即為偏移量，count > 1 時才是指向陣列的指標
                            if count == 1 {
                                if (val_offset as usize) < buf.len() {
                                    check_ifds.push(val_offset as usize);
                                }
                            } else {
                                for s in 0..count {
                                    let sub_ptr_off = val_offset as usize + (s as usize * 4);
                                    if let Some(sub_ifd) = read_u32(sub_ptr_off) {
                                        if (sub_ifd as usize) < buf.len() {
                                            check_ifds.push(sub_ifd as usize);
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                curr += 12;
            }

            if let (Some(off), Some(len)) = (jpeg_off, jpeg_len) {
                if len > 30000 {
                    if let Some((_, best_len)) = best_preview {
                        if len > best_len {
                            best_preview = Some((off, len));
                        }
                    } else {
                        best_preview = Some((off, len));
                    }
                }
            } else if let (Some(off), Some(len)) = (strip_off, strip_len) {
                if len > 30000 && off + 2 <= buf.len() && buf[off] == 0xFF && buf[off + 1] == 0xD8 {
                    if let Some((_, best_len)) = best_preview {
                        if len > best_len {
                            best_preview = Some((off, len));
                        }
                    } else {
                        best_preview = Some((off, len));
                    }
                }
            }
        }

        best_preview
    }

    /// Parse complete JPEG stream starting at `soi` without being misled by embedded Exif thumbnails
    fn parse_jpeg_end(buffer: &[u8], soi: usize) -> Option<usize> {
        let len = buffer.len();
        if soi + 4 > len || buffer[soi] != 0xFF || buffer[soi + 1] != 0xD8 {
            return None;
        }

        let mut pos = soi + 2;
        while pos + 1 < len {
            // Skip fill bytes 0xFF
            while pos < len && buffer[pos] == 0xFF {
                pos += 1;
            }
            if pos >= len {
                return None;
            }
            let marker = buffer[pos];
            pos += 1;

            if marker == 0xD9 {
                // EOI (End of Image)
                return Some(pos);
            }

            if marker == 0xDA {
                // SOS (Start of Scan) - compressed entropy data begins after SOS parameters
                if pos + 2 > len {
                    return None;
                }
                let sos_len = u16::from_be_bytes([buffer[pos], buffer[pos + 1]]) as usize;
                pos += sos_len;

                // Inside scan data, search for true EOI (0xFF 0xD9)
                while pos + 1 < len {
                    if buffer[pos] == 0xFF {
                        let next = buffer[pos + 1];
                        if next == 0xD9 {
                            return Some(pos + 2);
                        } else if next == 0xFF {
                            pos += 1;
                        } else {
                            pos += 2;
                        }
                        continue;
                    }
                    pos += 1;
                }
                return None;
            }

            // Standalone markers without payload
            if (0xD0..=0xD7).contains(&marker) || marker == 0x01 || marker == 0x00 {
                continue;
            }

            // Variable-length markers (APPn, SOFn, DQT, DHT, DRI, etc.)
            if pos + 2 > len {
                return None;
            }
            let segment_len = u16::from_be_bytes([buffer[pos], buffer[pos + 1]]) as usize;
            if segment_len < 2 {
                return None;
            }
            pos += segment_len;
        }

        None
    }

    /// Find all embedded JPEG streams in a buffer
    fn find_embedded_jpegs(buffer: &[u8]) -> Result<Vec<Vec<u8>>, String> {
        let mut jpeg_candidates = Vec::new();
        let mut i = 0;
        let buf_len = buffer.len();

        while i + 3 < buf_len {
            if buffer[i] == 0xFF && buffer[i + 1] == 0xD8 && buffer[i + 2] == 0xFF {
                let soi_index = i;
                if let Some(eoi_index) = Self::parse_jpeg_end(buffer, soi_index) {
                    let len = eoi_index - soi_index;
                    if len > 24 * 1024 {
                        jpeg_candidates.push(buffer[soi_index..eoi_index].to_vec());
                    }
                    i = eoi_index;
                    continue;
                }
            }
            i += 1;
        }

        if jpeg_candidates.is_empty() {
            Err("No valid embedded JPEG preview found in RAW stream".to_string())
        } else {
            Ok(jpeg_candidates)
        }
    }

    /// Fujifilm RAF embedded JPEG parser
    fn extract_from_fuji_raf(file: &mut File) -> Result<Vec<u8>, String> {
        let mut header = [0u8; 128];
        file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        file.read_exact(&mut header).map_err(|e| e.to_string())?;

        let jpeg_offset =
            u32::from_be_bytes([header[0x54], header[0x55], header[0x56], header[0x57]]) as u64;
        let jpeg_len =
            u32::from_be_bytes([header[0x58], header[0x59], header[0x5a], header[0x5b]]) as usize;

        if jpeg_offset > 0 && jpeg_len > 1024 {
            let mut jpeg_bytes = vec![0u8; jpeg_len];
            file.seek(SeekFrom::Start(jpeg_offset))
                .map_err(|e| e.to_string())?;
            file.read_exact(&mut jpeg_bytes)
                .map_err(|e| e.to_string())?;
            return Ok(jpeg_bytes);
        }

        let file_size = file.metadata().map(|m| m.len()).unwrap_or(12 * 1024 * 1024);
        Self::scan_embedded_jpegs_fallback(file, file_size, None)
    }

    /// Canon CR3 (ISOBMFF) embedded JPEG extractor
    /// 優先解析 ISOBMFF Box 樹定位 Canon UUID / PRVW 預覽圖，若無則 fallback 至前 16MB 掃描
    fn extract_from_cr3(file: &mut File, file_size: u64) -> Result<Vec<u8>, String> {
        if let Some(jpeg) = Self::parse_cr3_isobmff_preview(file, 0, file_size, 0) {
            return Ok(jpeg);
        }
        Self::scan_embedded_jpegs_fallback(file, file_size, None)
    }

    /// 遞迴巡覽 Canon CR3 ISOBMFF Box 結構尋找 PRVW 內嵌預覽圖
    fn parse_cr3_isobmff_preview<R: Read + Seek>(
        reader: &mut R,
        start: u64,
        end: u64,
        depth: usize,
    ) -> Option<Vec<u8>> {
        // Canon CR3 metadata UUID: 85c0b687-820f-11e0-8111-f4ce462b6a48
        const CANON_CR3_UUID: [u8; 16] = [
            0x85, 0xc0, 0xb6, 0x87, 0x82, 0x0f, 0x11, 0xe0, 0x81, 0x11, 0xf4, 0xce, 0x46, 0x2b,
            0x6a, 0x48,
        ];
        if depth > 8 || start + 8 > end {
            return None;
        }

        let mut pos = start;
        let mut hdr = [0u8; 8];
        while pos + 8 <= end {
            if reader.seek(SeekFrom::Start(pos)).is_err() || reader.read_exact(&mut hdr).is_err() {
                break;
            }

            let raw_size = u32::from_be_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]) as u64;
            let box_type = &hdr[4..8];

            let (box_size, header_len) = if raw_size == 1 {
                let mut ext = [0u8; 8];
                if pos + 16 > end || reader.read_exact(&mut ext).is_err() {
                    break;
                }
                (u64::from_be_bytes(ext), 16u64)
            } else if raw_size == 0 {
                (end - pos, 8u64)
            } else {
                (raw_size, 8u64)
            };

            if box_size < header_len || pos.saturating_add(box_size) > end {
                break;
            }

            let payload_start = pos + header_len;
            let box_end = pos + box_size;

            if box_type == b"PRVW" {
                let payload_len = (box_end - payload_start) as usize;
                if payload_len >= 20 && payload_len <= 32 * 1024 * 1024 {
                    let mut payload = vec![0u8; payload_len];
                    if reader.seek(SeekFrom::Start(payload_start)).is_ok()
                        && reader.read_exact(&mut payload).is_ok()
                    {
                        let search_limit = std::cmp::min(payload.len().saturating_sub(3), 64);
                        for i in 0..search_limit {
                            if payload[i] == 0xFF
                                && payload[i + 1] == 0xD8
                                && payload[i + 2] == 0xFF
                            {
                                if let Some(valid) = Self::validate_or_trim_jpeg(&payload[i..]) {
                                    return Some(valid.to_vec());
                                }
                            }
                        }
                    }
                }
            } else if box_type == b"uuid" && payload_start + 16 <= box_end {
                let mut uuid = [0u8; 16];
                if reader.seek(SeekFrom::Start(payload_start)).is_ok()
                    && reader.read_exact(&mut uuid).is_ok()
                {
                    if uuid == CANON_CR3_UUID {
                        if let Some(jpeg) = Self::parse_cr3_isobmff_preview(
                            reader,
                            payload_start + 16,
                            box_end,
                            depth + 1,
                        ) {
                            return Some(jpeg);
                        }
                    }
                }
            } else if matches!(box_type, b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl") {
                if let Some(jpeg) =
                    Self::parse_cr3_isobmff_preview(reader, payload_start, box_end, depth + 1)
                {
                    return Some(jpeg);
                }
            }

            pos = box_end;
        }

        None
    }

    /// 僅讀取檔案前段 EXIF 取得相機型號，避免偵測磁碟時提取整張預覽圖與進行 Base64 編碼
    pub fn extract_camera_model(path: &Path) -> Option<String> {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        if ext == "png" || ext == "webp" {
            return None;
        }

        let mut file = File::open(path).ok()?;
        let file_size = file.metadata().ok()?.len();
        let read_len = std::cmp::min(file_size, 1024 * 1024) as usize;
        if read_len < 16 {
            return None;
        }

        let mut buf = vec![0u8; read_len];
        file.read_exact(&mut buf).ok()?;

        let mut model = String::new();
        let mut dummy_lens = String::new();
        let mut dummy_iso = 0u32;
        let mut dummy_shutter = String::new();
        let mut dummy_aperture = String::new();
        let mut dummy_focal = String::new();
        let mut dummy_dt = String::new();
        let mut dummy_bias = None;
        let mut dummy_prog = None;
        let mut dummy_meter = None;
        let mut dummy_space = None;
        let mut dummy_temp = None;
        let mut dummy_tint = None;
        let mut dummy_flash = None;

        if (buf[0] == b'I' && buf[1] == b'I') || (buf[0] == b'M' && buf[1] == b'M') {
            Self::parse_tiff_exif(
                &buf,
                &mut model,
                &mut dummy_lens,
                &mut dummy_iso,
                &mut dummy_shutter,
                &mut dummy_aperture,
                &mut dummy_focal,
                &mut dummy_dt,
                &mut dummy_bias,
                &mut dummy_prog,
                &mut dummy_meter,
                &mut dummy_space,
                &mut dummy_temp,
                &mut dummy_tint,
                &mut dummy_flash,
            );
        } else if buf[0] == 0xFF && buf[1] == 0xD8 {
            let mut idx = 2;
            while idx + 4 < buf.len() {
                if buf[idx] == 0xFF && buf[idx + 1] == 0xE1 {
                    let app1_len = u16::from_be_bytes([buf[idx + 2], buf[idx + 3]]) as usize;
                    if app1_len < 2 {
                        break;
                    }
                    let payload_start = idx + 4;
                    let payload_end = std::cmp::min(payload_start + app1_len - 2, buf.len());
                    if payload_end > payload_start + 6
                        && buf[payload_start..payload_start + 6].starts_with(b"Exif\0\0")
                    {
                        Self::parse_tiff_exif(
                            &buf[payload_start + 6..payload_end],
                            &mut model,
                            &mut dummy_lens,
                            &mut dummy_iso,
                            &mut dummy_shutter,
                            &mut dummy_aperture,
                            &mut dummy_focal,
                            &mut dummy_dt,
                            &mut dummy_bias,
                            &mut dummy_prog,
                            &mut dummy_meter,
                            &mut dummy_space,
                            &mut dummy_temp,
                            &mut dummy_tint,
                            &mut dummy_flash,
                        );
                        break;
                    }
                    idx += 2 + app1_len;
                } else if buf[idx] == 0xFF && buf[idx + 1] == 0xDA {
                    break;
                } else if buf[idx] == 0xFF {
                    let seg_len = u16::from_be_bytes([buf[idx + 2], buf[idx + 3]]) as usize;
                    if seg_len < 2 {
                        break;
                    }
                    idx += 2 + seg_len;
                } else {
                    idx += 1;
                }
            }
        }

        let trimmed = model.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    }

    /// Pure binary parser extracting authentic EXIF without hardcoded values
    pub fn extract_real_exif(jpeg_bytes: &[u8], path: &Path) -> ExifMetadata {
        Self::extract_comprehensive_exif(None, jpeg_bytes, path)
    }

    /// Dual-stage parser extracting authentic EXIF directly from RAW TIFF header and embedded JPEG
    fn extract_comprehensive_exif(
        raw_buf: Option<&[u8]>,
        jpeg_bytes: &[u8],
        path: &Path,
    ) -> ExifMetadata {
        let _filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("RAW_IMAGE");
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_uppercase();

        let mut camera_model = format!("{} 相機檔案", ext);
        let mut lens_model = "標準光學鏡頭".to_string();
        let mut iso = 0u32;
        let mut shutter_speed = "--".to_string();
        let mut aperture = "--".to_string();
        let mut focal_length = "--".to_string();
        let mut date_time = "--".to_string();
        let mut exposure_bias: Option<f32> = None;
        let mut exposure_program: Option<String> = None;
        let mut metering_mode: Option<String> = None;
        let mut color_space: Option<String> = None;
        let mut color_temp: Option<u32> = None;
        let mut tint: Option<i32> = None;
        let mut flash: Option<String> = None;

        // Stage 1: Parse directly from RAW file binary header (e.g. Sony ARW, Nikon NEF, Canon CR2, DNG)
        if let Some(raw) = raw_buf {
            if raw.len() >= 8
                && ((raw[0] == b'I' && raw[1] == b'I') || (raw[0] == b'M' && raw[1] == b'M'))
            {
                Self::parse_tiff_exif(
                    raw,
                    &mut camera_model,
                    &mut lens_model,
                    &mut iso,
                    &mut shutter_speed,
                    &mut aperture,
                    &mut focal_length,
                    &mut date_time,
                    &mut exposure_bias,
                    &mut exposure_program,
                    &mut metering_mode,
                    &mut color_space,
                    &mut color_temp,
                    &mut tint,
                    &mut flash,
                );
            }
        }

        // Stage 2: Fallback / Merge from embedded JPEG APP1 marker if key tags are still missing
        if (shutter_speed == "--" || aperture == "--" || iso == 0 || lens_model == "標準光學鏡頭")
            && !jpeg_bytes.is_empty()
        {
            let mut j_camera = camera_model.clone();
            let mut j_lens = lens_model.clone();
            let mut j_iso = iso;
            let mut j_shutter = shutter_speed.clone();
            let mut j_aperture = aperture.clone();
            let mut j_focal = focal_length.clone();
            let mut j_date_time = date_time.clone();
            let mut j_bias = exposure_bias;
            let mut j_prog = exposure_program.clone();
            let mut j_meter = metering_mode.clone();
            let mut j_space = color_space.clone();
            let mut j_temp = color_temp;
            let mut j_tint = tint;
            let mut j_flash = flash.clone();

            let mut idx = 2;
            let len = jpeg_bytes.len();

            while idx + 4 < len {
                if jpeg_bytes[idx] == 0xFF && jpeg_bytes[idx + 1] == 0xE1 {
                    let app1_len =
                        u16::from_be_bytes([jpeg_bytes[idx + 2], jpeg_bytes[idx + 3]]) as usize;
                    if app1_len < 2 {
                        idx += 2;
                        continue;
                    }
                    let payload_start = idx + 4;
                    let payload_end = std::cmp::min(payload_start + app1_len - 2, len);

                    if payload_end > payload_start + 6 {
                        let header = &jpeg_bytes[payload_start..payload_start + 6];
                        if header.starts_with(b"Exif\0\0") {
                            let tiff_base = payload_start + 6;
                            Self::parse_tiff_exif(
                                &jpeg_bytes[tiff_base..payload_end],
                                &mut j_camera,
                                &mut j_lens,
                                &mut j_iso,
                                &mut j_shutter,
                                &mut j_aperture,
                                &mut j_focal,
                                &mut j_date_time,
                                &mut j_bias,
                                &mut j_prog,
                                &mut j_meter,
                                &mut j_space,
                                &mut j_temp,
                                &mut j_tint,
                                &mut j_flash,
                            );
                            break;
                        }
                    }
                    idx += 2 + app1_len;
                } else if jpeg_bytes[idx] == 0xFF && jpeg_bytes[idx + 1] == 0xDA {
                    break;
                } else if jpeg_bytes[idx] == 0xFF {
                    let seg_len =
                        u16::from_be_bytes([jpeg_bytes[idx + 2], jpeg_bytes[idx + 3]]) as usize;
                    if seg_len < 2 {
                        idx += 2;
                        continue;
                    }
                    idx += 2 + seg_len;
                } else {
                    idx += 1;
                }
            }

            if camera_model.ends_with("相機檔案") && !j_camera.ends_with("相機檔案") {
                camera_model = j_camera;
            }
            if lens_model == "標準光學鏡頭" && j_lens != "標準光學鏡頭" {
                lens_model = j_lens;
            }
            if iso == 0 && j_iso > 0 {
                iso = j_iso;
            }
            if shutter_speed == "--" && j_shutter != "--" {
                shutter_speed = j_shutter;
            }
            if aperture == "--" && j_aperture != "--" {
                aperture = j_aperture;
            }
            if focal_length == "--" && j_focal != "--" {
                focal_length = j_focal;
            }
            if date_time == "--" && j_date_time != "--" {
                date_time = j_date_time;
            }
            if exposure_bias.is_none() {
                exposure_bias = j_bias;
            }
            if exposure_program.is_none() {
                exposure_program = j_prog;
            }
            if metering_mode.is_none() {
                metering_mode = j_meter;
            }
            if color_space.is_none() {
                color_space = j_space;
            }
            if color_temp.is_none() {
                color_temp = j_temp;
            }
            if tint.is_none() {
                tint = j_tint;
            }
            if flash.is_none() {
                flash = j_flash;
            }
        }

        // If specific tags were missing from embedded header, fall back to file modified timestamp
        if date_time == "--" {
            if let Ok(meta) = path.metadata() {
                if let Ok(modified) = meta.modified() {
                    let secs = modified
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs();
                    date_time = format!("時間戳記: {}", secs);
                }
            }
        }

        // Default baseline color temperature if unextracted
        if color_temp.is_none() {
            color_temp = Some(5500);
            tint = Some(0);
        }

        ExifMetadata {
            camera_model,
            lens_model,
            iso,
            shutter_speed,
            aperture,
            focal_length,
            date_time,
            exposure_bias,
            exposure_program,
            metering_mode,
            color_space,
            color_temp,
            tint,
            flash,
        }
    }

    /// Parse TIFF structure inside EXIF payload
    fn parse_tiff_exif(
        buf: &[u8],
        camera: &mut String,
        lens: &mut String,
        iso: &mut u32,
        shutter: &mut String,
        aperture: &mut String,
        focal: &mut String,
        date_time: &mut String,
        exposure_bias: &mut Option<f32>,
        exposure_program: &mut Option<String>,
        metering_mode: &mut Option<String>,
        color_space: &mut Option<String>,
        color_temp: &mut Option<u32>,
        tint: &mut Option<i32>,
        flash: &mut Option<String>,
    ) {
        if buf.len() < 8 {
            return;
        }

        let is_little_endian = buf[0] == b'I' && buf[1] == b'I';

        let read_u16 = |offset: usize| -> Option<u16> {
            if offset + 2 <= buf.len() {
                if is_little_endian {
                    Some(u16::from_le_bytes([buf[offset], buf[offset + 1]]))
                } else {
                    Some(u16::from_be_bytes([buf[offset], buf[offset + 1]]))
                }
            } else {
                None
            }
        };

        let read_u32 = |offset: usize| -> Option<u32> {
            if offset + 4 <= buf.len() {
                if is_little_endian {
                    Some(u32::from_le_bytes([
                        buf[offset],
                        buf[offset + 1],
                        buf[offset + 2],
                        buf[offset + 3],
                    ]))
                } else {
                    Some(u32::from_be_bytes([
                        buf[offset],
                        buf[offset + 1],
                        buf[offset + 2],
                        buf[offset + 3],
                    ]))
                }
            } else {
                None
            }
        };

        let read_i32 = |offset: usize| -> Option<i32> {
            if offset + 4 <= buf.len() {
                if is_little_endian {
                    Some(i32::from_le_bytes([
                        buf[offset],
                        buf[offset + 1],
                        buf[offset + 2],
                        buf[offset + 3],
                    ]))
                } else {
                    Some(i32::from_be_bytes([
                        buf[offset],
                        buf[offset + 1],
                        buf[offset + 2],
                        buf[offset + 3],
                    ]))
                }
            } else {
                None
            }
        };

        let read_string = |offset: usize, count: usize| -> Option<String> {
            if offset < buf.len() {
                let actual_end = std::cmp::min(offset + count, buf.len());
                let slice = &buf[offset..actual_end];
                let clean: Vec<u8> = slice.iter().copied().take_while(|&c| c != 0).collect();
                let s = String::from_utf8_lossy(&clean).trim().to_string();
                if !s.is_empty() { Some(s) } else { None }
            } else {
                None
            }
        };

        let ifd0_offset = match read_u32(4) {
            Some(o) => o as usize,
            None => return,
        };

        let mut exif_subifd_offset = None;
        let mut make_str = String::new();
        let mut model_str = String::new();

        // Parse IFD0 Entries
        if let Some(entry_count) = read_u16(ifd0_offset) {
            let mut curr = ifd0_offset + 2;
            for _ in 0..entry_count {
                if let (Some(tag), Some(_type), Some(count), Some(val_offset)) = (
                    read_u16(curr),
                    read_u16(curr + 2),
                    read_u32(curr + 4),
                    read_u32(curr + 8),
                ) {
                    match tag {
                        0x010F => {
                            // Make (e.g. SONY, Canon, Nikon)
                            let str_offset = if count <= 4 {
                                curr + 8
                            } else {
                                val_offset as usize
                            };
                            if let Some(val) = read_string(str_offset, count as usize) {
                                make_str = val;
                            }
                        }
                        0x0110 => {
                            // Model (e.g. ZV-E10, ILCE-7M4)
                            let str_offset = if count <= 4 {
                                curr + 8
                            } else {
                                val_offset as usize
                            };
                            if let Some(val) = read_string(str_offset, count as usize) {
                                model_str = val;
                            }
                        }
                        0x0132 => {
                            // DateTime
                            let str_offset = if count <= 4 {
                                curr + 8
                            } else {
                                val_offset as usize
                            };
                            if let Some(val) = read_string(str_offset, count as usize) {
                                *date_time = val;
                            }
                        }
                        0x8769 => {
                            // ExifIFD pointer
                            exif_subifd_offset = Some(val_offset as usize);
                        }
                        _ => {}
                    }
                }
                curr += 12;
            }
        }

        // Formulate refined camera model name
        if !model_str.is_empty() {
            if !make_str.is_empty() && !model_str.to_lowercase().contains(&make_str.to_lowercase())
            {
                *camera = format!("{} {}", make_str, model_str);
            } else {
                *camera = model_str;
            }
        }

        // Parse Exif SubIFD if present
        if let Some(sub_offset) = exif_subifd_offset {
            if let Some(sub_entries) = read_u16(sub_offset) {
                let mut curr = sub_offset + 2;
                for _ in 0..sub_entries {
                    if let (Some(tag), Some(_typ), Some(count), Some(val_offset)) = (
                        read_u16(curr),
                        read_u16(curr + 2),
                        read_u32(curr + 4),
                        read_u32(curr + 8),
                    ) {
                        match tag {
                            0x8827 => {
                                // ISO Speed Ratings
                                *iso = if count == 1 {
                                    read_u16(curr + 8).unwrap_or(0) as u32
                                } else {
                                    read_u16(val_offset as usize).unwrap_or(0) as u32
                                };
                            }
                            0x829A => {
                                // ExposureTime (Rational: num/den)
                                let num = read_u32(val_offset as usize).unwrap_or(0);
                                let den = read_u32(val_offset as usize + 4).unwrap_or(1);
                                if num > 0 && den > 0 {
                                    if num < den {
                                        let speed = (den as f64 / num as f64).round() as u64;
                                        if speed > 1 {
                                            *shutter = format!("1/{}s", speed);
                                        } else {
                                            *shutter = "1s".to_string();
                                        }
                                    } else {
                                        let sec = num as f64 / den as f64;
                                        if (sec - sec.round()).abs() < 0.05 {
                                            *shutter = format!("{}s", sec.round() as u64);
                                        } else {
                                            *shutter = format!("{:.1}s", sec);
                                        }
                                    }
                                }
                            }
                            0x829D => {
                                // FNumber (Rational: num/den)
                                let num = read_u32(val_offset as usize).unwrap_or(0);
                                let den = read_u32(val_offset as usize + 4).unwrap_or(1);
                                if den > 0 && num > 0 {
                                    let f = num as f32 / den as f32;
                                    if (f - f.round()).abs() < 0.05 {
                                        *aperture = format!("f/{}", f.round() as u32);
                                    } else {
                                        *aperture = format!("f/{:.1}", f);
                                    }
                                }
                            }
                            0x920A => {
                                // FocalLength
                                let num = read_u32(val_offset as usize).unwrap_or(0);
                                let den = read_u32(val_offset as usize + 4).unwrap_or(1);
                                if den > 0 && num > 0 {
                                    let f = (num as f32 / den as f32).round() as u32;
                                    *focal = format!("{}mm", f);
                                }
                            }
                            0xA434 => {
                                // LensModel
                                let str_offset = if count <= 4 {
                                    curr + 8
                                } else {
                                    val_offset as usize
                                };
                                if let Some(val) = read_string(str_offset, count as usize) {
                                    *lens = val;
                                }
                            }
                            0xA432 => {
                                // LensSpecification fallback (min_focal, max_focal, min_f, max_f)
                                if *lens == "標準光學鏡頭" || lens.is_empty() {
                                    let off = val_offset as usize;
                                    let min_f_num = read_u32(off).unwrap_or(0);
                                    let min_f_den = read_u32(off + 4).unwrap_or(1);
                                    let max_f_num = read_u32(off + 8).unwrap_or(0);
                                    let max_f_den = read_u32(off + 12).unwrap_or(1);
                                    let min_fn_num = read_u32(off + 16).unwrap_or(0);
                                    let min_fn_den = read_u32(off + 20).unwrap_or(1);

                                    if min_f_den > 0 && max_f_den > 0 && min_f_num > 0 {
                                        let min_f = min_f_num / min_f_den;
                                        let max_f = max_f_num / max_f_den;
                                        let fn_val = if min_fn_den > 0 && min_fn_num > 0 {
                                            min_fn_num as f32 / min_fn_den as f32
                                        } else {
                                            0.0
                                        };

                                        let spec = if min_f == max_f {
                                            if fn_val > 0.0 {
                                                format!("{}mm f/{:.1}", min_f, fn_val)
                                            } else {
                                                format!("{}mm", min_f)
                                            }
                                        } else {
                                            if fn_val > 0.0 {
                                                format!("{}-{}mm f/{:.1}", min_f, max_f, fn_val)
                                            } else {
                                                format!("{}-{}mm", min_f, max_f)
                                            }
                                        };
                                        *lens = spec;
                                    }
                                }
                            }
                            0x9204 => {
                                // ExposureBiasValue (SRational: i32 / i32)
                                let num = read_i32(val_offset as usize).unwrap_or(0);
                                let den = read_i32(val_offset as usize + 4).unwrap_or(1);
                                if den != 0 {
                                    let ev = num as f32 / den as f32;
                                    *exposure_bias = Some(ev);
                                }
                            }
                            0x8822 => {
                                // ExposureProgram
                                let val = read_u16(curr + 8).unwrap_or(0);
                                *exposure_program = Some(match val {
                                    1 => "手動曝光 (M)".to_string(),
                                    2 => "程式自動 (P)".to_string(),
                                    3 => "光圈先決 (A)".to_string(),
                                    4 => "快門先決 (S)".to_string(),
                                    5 => "景深優先 (創意)".to_string(),
                                    6 => "動作模式 (高速)".to_string(),
                                    7 => "人像優先".to_string(),
                                    8 => "風景模式".to_string(),
                                    _ => "標準自動".to_string(),
                                });
                            }
                            0x9207 => {
                                // MeteringMode
                                let val = read_u16(curr + 8).unwrap_or(0);
                                *metering_mode = Some(match val {
                                    1 => "平均測光".to_string(),
                                    2 => "中央重點測光".to_string(),
                                    3 => "點測光".to_string(),
                                    4 => "多點測光".to_string(),
                                    5 => "多分割矩陣測光".to_string(),
                                    6 => "局部測光".to_string(),
                                    _ => "多重測光".to_string(),
                                });
                            }
                            0x9208 => {
                                // LightSource -> Calibrated Kelvin & Tint
                                let val = read_u16(curr + 8).unwrap_or(0);
                                let (temp, estimated_tint) = match val {
                                    1 => (Some(5500), Some(0)),    // 日光 (Daylight)
                                    2 => (Some(4200), Some(-8)),   // 螢光燈 (Fluorescent)
                                    3 => (Some(3200), Some(0)),    // 鎢絲燈 (Tungsten)
                                    4 => (Some(5400), Some(2)),    // 閃光燈 (Flash)
                                    9 => (Some(5200), Some(0)),    // 晴天晴朗 (Fine Weather)
                                    10 => (Some(6000), Some(6)),   // 多雲 (Cloudy)
                                    11 => (Some(7000), Some(12)),  // 陰影 (Shade)
                                    12 => (Some(6500), Some(-4)),  // 日光螢光燈
                                    13 => (Some(5000), Some(-10)), // 晝白色螢光燈
                                    14 => (Some(4200), Some(-12)), // 冷白色螢光燈
                                    15 => (Some(3000), Some(-6)),  // 白熾螢光燈
                                    17 => (Some(2856), Some(0)),   // 標準光 A
                                    20 => (Some(5500), Some(0)),   // D55
                                    21 => (Some(6500), Some(0)),   // D65
                                    22 => (Some(7500), Some(0)),   // D75
                                    23 => (Some(5000), Some(0)),   // D50
                                    _ => (None, None),
                                };
                                if temp.is_some() {
                                    *color_temp = temp;
                                    *tint = estimated_tint;
                                }
                            }
                            0x9209 => {
                                // Flash
                                let val = read_u16(curr + 8).unwrap_or(0);
                                let fired = (val & 0x01) != 0;
                                *flash = Some(if fired { "已擊發" } else { "未擊發" }.to_string());
                            }
                            0xA001 => {
                                // ColorSpace
                                let val = read_u16(curr + 8).unwrap_or(0);
                                *color_space = Some(match val {
                                    1 => "sRGB".to_string(),
                                    2 => "Adobe RGB".to_string(),
                                    _ => "Wide Gamut".to_string(),
                                });
                            }
                            0xA405 => {
                                // WhiteBalance (0 = Auto, 1 = Manual)
                                if color_temp.is_none() {
                                    *color_temp = Some(5500);
                                    *tint = Some(0);
                                }
                            }
                            _ => {}
                        }
                    }
                    curr += 12;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_parse_jpeg_end_skips_embedded_thumbnail() {
        // Construct a synthetic JPEG with an embedded thumbnail in APP1
        let mut jpeg = Vec::new();
        // SOI
        jpeg.extend_from_slice(&[0xFF, 0xD8]);

        // APP1 with nested thumbnail ending in FF D9
        jpeg.extend_from_slice(&[0xFF, 0xE1]);
        let app1_payload = vec![
            0xFF, 0xD8, // Nested thumbnail SOI
            0x12, 0x34, 0xFF, 0xD9, // Nested thumbnail EOI (This should be skipped!)
            0x00, 0x00,
        ];
        let app1_len = (app1_payload.len() + 2) as u16;
        jpeg.extend_from_slice(&app1_len.to_be_bytes());
        jpeg.extend_from_slice(&app1_payload);

        // SOS (Start of Scan)
        jpeg.extend_from_slice(&[0xFF, 0xDA]);
        let sos_payload = vec![0x00, 0x01, 0x02];
        let sos_len = (sos_payload.len() + 2) as u16;
        jpeg.extend_from_slice(&sos_len.to_be_bytes());
        jpeg.extend_from_slice(&sos_payload);

        // Entropy scan data with stuffed FF 00
        jpeg.extend_from_slice(&[0xAA, 0xBB, 0xFF, 0x00, 0xCC, 0xDD]);

        // True EOI
        jpeg.extend_from_slice(&[0xFF, 0xD9]);

        let end = RawExtractor::parse_jpeg_end(&jpeg, 0);
        assert_eq!(
            end,
            Some(jpeg.len()),
            "parse_jpeg_end must return exact end of full JPEG"
        );
    }

    #[test]
    fn test_validate_or_trim_jpeg_rejects_truncated_and_accepts_valid() {
        // 截斷的 JPEG（缺少 EOI 0xFF 0xD9）應被拒絕
        let truncated = vec![0xFF, 0xD8, 0xFF, 0xE1, 0x00, 0x04, 0x12, 0x34];
        assert!(RawExtractor::validate_or_trim_jpeg(&truncated).is_none());

        // 完整結尾的 JPEG 應通過驗證
        let valid = vec![0xFF, 0xD8, 0xFF, 0xD9];
        assert_eq!(
            RawExtractor::validate_or_trim_jpeg(&valid),
            Some(valid.as_slice())
        );
    }

    #[test]
    fn test_parse_cr3_isobmff_preview_extracts_prvw_box() {
        // 建構合成的 Canon CR3 ISOBMFF 結構: ftyp + uuid(Canon) -> PRVW -> JPEG
        let mut cr3 = Vec::new();
        let push_box = |target: &mut Vec<u8>, box_type: &[u8; 4], payload: &[u8]| {
            let size = (8 + payload.len()) as u32;
            target.extend_from_slice(&size.to_be_bytes());
            target.extend_from_slice(box_type);
            target.extend_from_slice(payload);
        };

        push_box(&mut cr3, b"ftyp", b"crx \x00\x00\x00\x00crx ");

        let fake_jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x02, 0xFF, 0xD9];
        let mut prvw_payload = vec![0u8; 16]; // Canon PRVW metadata header
        prvw_payload.extend_from_slice(&fake_jpeg);

        let mut prvw_box = Vec::new();
        push_box(&mut prvw_box, b"PRVW", &prvw_payload);

        let mut uuid_payload = vec![
            0x85, 0xc0, 0xb6, 0x87, 0x82, 0x0f, 0x11, 0xe0, 0x81, 0x11, 0xf4, 0xce, 0x46, 0x2b,
            0x6a, 0x48,
        ];
        uuid_payload.extend_from_slice(&prvw_box);
        push_box(&mut cr3, b"uuid", &uuid_payload);

        let total_len = cr3.len() as u64;
        let mut cursor = Cursor::new(cr3);
        let extracted = RawExtractor::parse_cr3_isobmff_preview(&mut cursor, 0, total_len, 0);
        assert_eq!(extracted, Some(fake_jpeg));
    }

    #[test]
    fn test_encode_preview_frame_layout() {
        let meta = EmbeddedPreviewMeta {
            file_path: "test.arw".to_string(),
            mime_type: "image/jpeg".to_string(),
            extraction_time_ms: 12,
            exif: ExifMetadata {
                camera_model: "SONY ILCE-7M4".to_string(),
                lens_model: "FE 35mm F1.4 GM".to_string(),
                iso: 400,
                shutter_speed: "1/250s".to_string(),
                aperture: "f/1.4".to_string(),
                focal_length: "35mm".to_string(),
                date_time: "2026:12:07 08:00:00".to_string(),
                exposure_bias: None,
                exposure_program: None,
                metering_mode: None,
                color_space: None,
                color_temp: None,
                tint: None,
                flash: None,
            },
        };
        let jpeg_payload = vec![0xFF, 0xD8, 0xFF, 0xD9];
        let frame = RawExtractor::encode_preview_frame(&meta, &jpeg_payload).unwrap();

        assert!(frame.len() > 4 + jpeg_payload.len());
        let json_len = u32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]) as usize;
        assert_eq!(frame.len(), 4 + json_len + jpeg_payload.len());

        let decoded_meta: EmbeddedPreviewMeta =
            serde_json::from_slice(&frame[4..4 + json_len]).unwrap();
        assert_eq!(decoded_meta.file_path, "test.arw");
        assert_eq!(decoded_meta.exif.camera_model, "SONY ILCE-7M4");
        assert_eq!(&frame[4 + json_len..], jpeg_payload.as_slice());
    }
}
