//! Indexed, read-only catalog artwork. Loose files remain overrides.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

const MAGIC: &[u8; 8] = b"PMCAT001";
const HEADER: usize = 24;

#[derive(Clone)]
struct Entry {
    offset: u64,
    size: u64,
    crc: u32,
}

struct Archive {
    modified: Option<SystemTime>,
    size: u64,
    entries: BTreeMap<String, Entry>,
}

fn archives() -> &'static Mutex<HashMap<PathBuf, Arc<Archive>>> {
    static ARCHIVES: OnceLock<Mutex<HashMap<PathBuf, Arc<Archive>>>> = OnceLock::new();
    ARCHIVES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn warned(path: &Path, error: Option<&io::Error>) {
    static WARNED: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    let mut warned = WARNED.get_or_init(|| Mutex::new(HashSet::new())).lock().unwrap_or_else(|e| e.into_inner());
    if let Some(error) = error {
        if warned.insert(path.to_path_buf()) { tracing::warn!("phone catalog: {}: {error}", path.display()); }
    } else { warned.remove(path); }
}

fn invalid(message: &str) -> io::Error { io::Error::new(io::ErrorKind::InvalidData, message) }

fn name(value: &str) -> bool {
    !value.is_empty() && !value.starts_with('/') && !value.contains('\\')
        && value.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
        && !value.chars().any(|c| c.is_control())
}

fn relative(path: &Path, root: &Path) -> Option<String> {
    let value = path.strip_prefix(root).ok()?.to_str()?.replace('\\', "/");
    name(&value).then_some(value)
}

fn archive_path(path: &Path) -> Option<(PathBuf, PathBuf)> {
    for parent in path.ancestors() {
        let archive = parent.join("catalog.pak");
        if archive.is_file() { return Some((parent.to_path_buf(), archive)); }
    }
    None
}

fn read_exact(file: &mut File, size: usize) -> io::Result<Vec<u8>> {
    let mut data = vec![0; size];
    file.read_exact(&mut data)?;
    Ok(data)
}

fn u16_at(data: &[u8], at: usize) -> u16 { u16::from_le_bytes([data[at], data[at + 1]]) }
fn u32_at(data: &[u8], at: usize) -> u32 { u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]) }
fn u64_at(data: &[u8], at: usize) -> u64 { u64::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3], data[at + 4], data[at + 5], data[at + 6], data[at + 7]]) }

fn parse(path: &Path) -> io::Result<Archive> {
    let mut file = File::open(path)?;
    let metadata = file.metadata()?;
    let size = metadata.len();
    if size < HEADER as u64 { return Err(invalid("catalog archive header is truncated")); }
    let header = read_exact(&mut file, HEADER)?;
    let (offset, count, reserved) = (u64_at(&header, 8), u32_at(&header, 16), u32_at(&header, 20));
    if &header[..8] != MAGIC || reserved != 0 || offset < HEADER as u64 || offset > size || count > 100_000 || size - offset > 16 * 1024 * 1024 {
        return Err(invalid("invalid catalog archive header"));
    }
    file.seek(SeekFrom::Start(offset))?;
    let index = read_exact(&mut file, (size - offset) as usize)?;
    let (mut at, mut entries) = (0usize, BTreeMap::new());
    for _ in 0..count {
        if at + 2 > index.len() { return Err(invalid("catalog archive index is truncated")); }
        let length = u16_at(&index, at) as usize;
        at += 2;
        if at + length + 20 > index.len() { return Err(invalid("catalog archive entry is truncated")); }
        let key = std::str::from_utf8(&index[at..at + length]).map_err(|_| invalid("invalid catalog archive name"))?;
        if !name(key) { return Err(invalid("unsafe catalog archive name")); }
        at += length;
        let entry = Entry { offset: u64_at(&index, at), size: u64_at(&index, at + 8), crc: u32_at(&index, at + 16) };
        at += 20;
        if entry.offset < HEADER as u64 || entry.offset.checked_add(entry.size).is_none_or(|end| end > offset) || entries.insert(key.to_owned(), entry).is_some() {
            return Err(invalid("invalid catalog archive entry"));
        }
    }
    if at != index.len() { return Err(invalid("catalog archive has trailing index data")); }
    Ok(Archive { modified: metadata.modified().ok(), size, entries })
}

fn open(path: &Path) -> io::Result<Arc<Archive>> {
    let metadata = std::fs::metadata(path)?;
    let modified = metadata.modified().ok();
    let mut cache = archives().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(cached) = cache.get(path) {
        if cached.modified == modified && cached.size == metadata.len() { return Ok(cached.clone()); }
    }
    let archive = Arc::new(parse(path)?);
    cache.insert(path.to_path_buf(), archive.clone());
    Ok(archive)
}

fn crc(bytes: &[u8]) -> u32 {
    let mut value = !0u32;
    for &byte in bytes {
        value ^= u32::from(byte);
        for _ in 0..8 { value = (value >> 1) ^ (0xedb8_8320 & (value & 1).wrapping_neg()); }
    }
    !value
}

pub fn exists(path: &Path) -> bool {
    if path.is_file() { return true; }
    let Some((root, archive)) = archive_path(path) else { return false; };
    let Some(name) = relative(path, &root) else { return false; };
    match open(&archive) {
        Ok(a) => { warned(&archive, None); a.entries.contains_key(&name) }
        Err(error) => { warned(&archive, Some(&error)); false }
    }
}

pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    if path.is_file() { return std::fs::read(path); }
    let (root, archive) = archive_path(path).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    let name = relative(path, &root).ok_or_else(|| invalid("invalid catalog path"))?;
    let archive_data = open(&archive)?;
    let entry = archive_data.entries.get(&name).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    if entry.size > 64 * 1024 * 1024 { return Err(invalid("catalog entry is too large")); }
    let mut file = File::open(archive)?;
    file.seek(SeekFrom::Start(entry.offset))?;
    let data = read_exact(&mut file, entry.size as usize)?;
    if crc(&data) != entry.crc { return Err(invalid("catalog entry checksum mismatch")); }
    Ok(data)
}

pub fn files(folder: &Path) -> Vec<PathBuf> {
    let mut files = BTreeMap::new();
    if let Ok(entries) = std::fs::read_dir(folder) {
        for entry in entries.flatten() {
            if entry.path().is_file() {
                if let Some(name) = entry.file_name().to_str().map(str::to_owned) { files.insert(name.clone(), folder.join(name)); }
            }
        }
    }
    if let Some((root, archive)) = archive_path(folder) {
        if let Ok(archive) = open(&archive) {
            let prefix = if folder == root { String::new() } else { relative(folder, &root).map(|p| format!("{p}/")).unwrap_or_default() };
            for name in archive.entries.keys() {
                if let Some(file) = name.strip_prefix(&prefix) {
                    if !file.contains('/') { files.entry(file.to_owned()).or_insert_with(|| folder.join(file)); }
                }
            }
        }
    }
    files.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut data, mut index) = (vec![0; HEADER], Vec::new());
        for (name, bytes) in entries {
            let at = data.len() as u64;
            data.extend_from_slice(bytes);
            index.extend_from_slice(&(name.len() as u16).to_le_bytes());
            index.extend_from_slice(name.as_bytes());
            index.extend_from_slice(&at.to_le_bytes());
            index.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            index.extend_from_slice(&crc(bytes).to_le_bytes());
        }
        let offset = data.len() as u64;
        data.extend_from_slice(&index);
        data[..8].copy_from_slice(MAGIC);
        data[8..16].copy_from_slice(&offset.to_le_bytes());
        data[16..20].copy_from_slice(&(entries.len() as u32).to_le_bytes());
        data
    }

    #[test]
    fn archive_reads_entries_and_keeps_loose_overrides() {
        let root = std::env::temp_dir().join(format!("pandamart-catalog-archive-{}", std::process::id()));
        std::fs::create_dir_all(root.join("vehicles")).unwrap();
        std::fs::write(root.join("catalog.pak"), archive(&[("vehicles/a.png", b"packed"), ("vehicles/b.png", b"second")])).unwrap();
        assert!(exists(&root.join("vehicles/a.png")));
        assert_eq!(read(&root.join("vehicles/a.png")).unwrap(), b"packed");
        std::fs::write(root.join("vehicles/a.png"), b"loose").unwrap();
        assert_eq!(read(&root.join("vehicles/a.png")).unwrap(), b"loose");
        assert_eq!(files(&root.join("vehicles")), vec![root.join("vehicles/a.png"), root.join("vehicles/b.png")]);
        assert!(!exists(&root.join("vehicles/missing.png")));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn archive_rejects_corrupt_entries_and_unsafe_names() {
        let root = std::env::temp_dir().join(format!("pandamart-catalog-corrupt-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("catalog.pak");
        let mut data = archive(&[("vehicles/a.png", b"packed")]);
        data[HEADER] ^= 1;
        std::fs::write(&path, data).unwrap();
        assert_eq!(read(&root.join("vehicles/a.png")).unwrap_err().kind(), io::ErrorKind::InvalidData);
        std::fs::write(&path, archive(&[("../escape.png", b"bad")])).unwrap();
        assert!(open(&path).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "set PANDAMART_TEST_CATALOG to a staged catalog"]
    fn staged_archive_reads_replacement_and_original_phone_images() {
        let root = std::env::var_os("PANDAMART_TEST_CATALOG").map(PathBuf::from).unwrap();
        for key in ["51957fdf", "4100255f"] {
            let path = root.join("vehicles").join(format!("{key}.png"));
            assert!(exists(&path));
            assert!(read(&path).unwrap().starts_with(b"\x89PNG\r\n\x1a\n"));
            assert!(super::super::picture(&path, 512).is_some());
        }
        assert!(!exists(&root.join("vehicles/aa1fd368.png")));
    }
}
