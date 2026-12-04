//! Minimal pure-Rust stored PKZIP writer and extractor for `package-win`.
//! Produces standard ZIP archives readable by `package_check::archive::list` and OS tools.
use std::fs;
use std::path::Path;

struct CentralEntry {
    name: String,
    crc: u32,
    size: u32,
    offset: u32,
}

/// Writes `(archive_path, file_bytes)` entries as a stored ZIP archive to `dest`.
pub(crate) fn write_stored_zip(dest: &Path, files: &[(String, Vec<u8>)]) -> Result<(), String> {
    let mut buf = Vec::new();
    let mut central = Vec::with_capacity(files.len());
    for (name, data) in files {
        let offset = u32::try_from(buf.len()).map_err(|_| "zip archive exceeds 4 GiB")?;
        let size = u32::try_from(data.len()).map_err(|_| format!("{name} exceeds 4 GiB"))?;
        let name_len =
            u16::try_from(name.len()).map_err(|_| format!("{name} exceeds max zip path len"))?;
        let crc = crc32(data);

        buf.extend_from_slice(&0x0403_4b50u32.to_le_bytes()); // Local file header
        buf.extend_from_slice(&20u16.to_le_bytes()); // Version needed (2.0)
        buf.extend_from_slice(&0u16.to_le_bytes()); // Flags
        buf.extend_from_slice(&0u16.to_le_bytes()); // Method: Stored
        buf.extend_from_slice(&0u16.to_le_bytes()); // Mod time
        buf.extend_from_slice(&0u16.to_le_bytes()); // Mod date
        buf.extend_from_slice(&crc.to_le_bytes());
        buf.extend_from_slice(&size.to_le_bytes());
        buf.extend_from_slice(&size.to_le_bytes());
        buf.extend_from_slice(&name_len.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes()); // Extra len
        buf.extend_from_slice(name.as_bytes());
        buf.extend_from_slice(data);

        central.push(CentralEntry {
            name: name.clone(),
            crc,
            size,
            offset,
        });
    }

    let cd_offset = u32::try_from(buf.len()).map_err(|_| "zip central dir offset overflow")?;
    for entry in &central {
        let name_len = entry.name.len() as u16;
        buf.extend_from_slice(&0x0201_4b50u32.to_le_bytes()); // Central directory header
        buf.extend_from_slice(&20u16.to_le_bytes()); // Version made by
        buf.extend_from_slice(&20u16.to_le_bytes()); // Version needed
        buf.extend_from_slice(&0u16.to_le_bytes()); // Flags
        buf.extend_from_slice(&0u16.to_le_bytes()); // Method: Stored
        buf.extend_from_slice(&0u16.to_le_bytes()); // Mod time
        buf.extend_from_slice(&0u16.to_le_bytes()); // Mod date
        buf.extend_from_slice(&entry.crc.to_le_bytes());
        buf.extend_from_slice(&entry.size.to_le_bytes());
        buf.extend_from_slice(&entry.size.to_le_bytes());
        buf.extend_from_slice(&name_len.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes()); // Extra len
        buf.extend_from_slice(&0u16.to_le_bytes()); // Comment len
        buf.extend_from_slice(&0u16.to_le_bytes()); // Disk start
        buf.extend_from_slice(&0u16.to_le_bytes()); // Internal attrs
        buf.extend_from_slice(&0u32.to_le_bytes()); // External attrs
        buf.extend_from_slice(&entry.offset.to_le_bytes());
        buf.extend_from_slice(entry.name.as_bytes());
    }

    let cd_size = u32::try_from(buf.len() - cd_offset as usize)
        .map_err(|_| "zip central dir size overflow")?;
    let count = u16::try_from(central.len()).map_err(|_| "too many zip entries")?;
    buf.extend_from_slice(&0x0605_4b50u32.to_le_bytes()); // End of central directory
    buf.extend_from_slice(&0u16.to_le_bytes()); // Disk num
    buf.extend_from_slice(&0u16.to_le_bytes()); // Disk with CD
    buf.extend_from_slice(&count.to_le_bytes());
    buf.extend_from_slice(&count.to_le_bytes());
    buf.extend_from_slice(&cd_size.to_le_bytes());
    buf.extend_from_slice(&cd_offset.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes()); // Comment len

    fs::write(dest, &buf).map_err(|e| format!("write {}: {e}", dest.display()))
}

/// Extracts all stored entries from a ZIP archive written by `write_stored_zip` into `dest_dir`.
pub(crate) fn extract_stored_zip(archive: &Path, dest_dir: &Path) -> Result<Vec<String>, String> {
    let bytes = fs::read(archive).map_err(|e| format!("read {}: {e}", archive.display()))?;
    let mut pos = 0usize;
    let mut extracted = Vec::new();
    while pos + 30 <= bytes.len() && &bytes[pos..pos + 4] == b"PK\x03\x04" {
        let method = u16::from_le_bytes([bytes[pos + 8], bytes[pos + 9]]);
        if method != 0 {
            return Err(format!("unsupported zip compression method {method}"));
        }
        let expected_crc = u32::from_le_bytes(bytes[pos + 14..pos + 18].try_into().unwrap());
        let size = u32::from_le_bytes(bytes[pos + 18..pos + 22].try_into().unwrap()) as usize;
        let name_len = u16::from_le_bytes([bytes[pos + 26], bytes[pos + 27]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
        let name_start = pos + 30;
        let data_start = name_start + name_len + extra_len;
        let data_end = data_start
            .checked_add(size)
            .ok_or("zip entry size overflow")?;
        if data_end > bytes.len() {
            return Err("truncated zip entry".into());
        }
        let name = std::str::from_utf8(&bytes[name_start..name_start + name_len])
            .map_err(|e| format!("invalid utf-8 entry name: {e}"))?
            .to_owned();
        if name.contains("..") || name.starts_with('/') || name.starts_with('\\') {
            return Err(format!("unsafe zip entry path: {name}"));
        }
        let data = &bytes[data_start..data_end];
        if crc32(data) != expected_crc {
            return Err(format!("crc32 mismatch for {name}"));
        }
        let target = dest_dir.join(&name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
        }
        fs::write(&target, data).map_err(|e| format!("write {}: {e}", target.display()))?;
        extracted.push(name);
        pos = data_end;
    }
    Ok(extracted)
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}
