//! Content-addressed SHA-256 binary blob storage with disk and in-memory backends.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error::{Result, StorageError};

/// Compute the lowercase 64-character hex SHA-256 digest of `bytes`.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex::encode(digest)
}

/// Validate that `hash` is a canonical 64-character lowercase hexadecimal SHA-256 string.
pub fn validate_hash(hash: &str) -> Result<()> {
    if hash.len() != 64 || !hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(StorageError::InvalidHash(format!(
            "expected 64 lowercase hex chars, got '{hash}'"
        )));
    }
    Ok(())
}

/// Storage backend for raw content-addressed blob bytes.
#[derive(Debug)]
pub enum BlobBackend {
    /// Disk-backed storage under `<data_dir>/blobs/<first2>/<sha256>`.
    Disk { blobs_root: PathBuf },
    /// In-memory fallback map used by `Storage::open_in_memory()`.
    Memory {
        blobs: Mutex<HashMap<String, Vec<u8>>>,
    },
}

impl BlobBackend {
    /// Create a disk-backed blob storerooted at `<data_dir>/blobs`.
    pub fn open_disk(data_dir: &Path) -> Result<Self> {
        let blobs_root = data_dir.join("blobs");
        fs::create_dir_all(&blobs_root)?;
        Ok(Self::Disk { blobs_root })
    }

    /// Create an empty in-memory blob store.
    #[must_use]
    pub fn open_in_memory() -> Self {
        Self::Memory {
            blobs: Mutex::new(HashMap::new()),
        }
    }

    /// Return the on-disk path `<data_dir>/blobs/<first2>/<sha256>` when disk-backed.
    pub fn disk_path(&self, hash: &str) -> Result<Option<PathBuf>> {
        validate_hash(hash)?;
        match self {
            Self::Disk { blobs_root } => Ok(Some(blobs_root.join(&hash[..2]).join(hash))),
            Self::Memory { .. } => Ok(None),
        }
    }

    /// Persist `bytes` under its SHA-256 digest if not already present (deduplicated).
    pub fn write_bytes(&self, hash: &str, bytes: &[u8]) -> Result<()> {
        validate_hash(hash)?;
        match self {
            Self::Disk { blobs_root } => {
                let prefix_dir = blobs_root.join(&hash[..2]);
                let target = prefix_dir.join(hash);
                if target.exists() {
                    return Ok(());
                }
                fs::create_dir_all(&prefix_dir)?;
                let tmp_path = prefix_dir.join(format!(".{hash}.{}.tmp", Uuid::new_v4()));
                let mut file = fs::File::create(&tmp_path)?;
                file.write_all(bytes)?;
                file.sync_all()?;
                drop(file);

                // If another writer raced and wrote the exact content-addressed file, rename
                // atomically replaces or we clean up our temp file.
                if let Err(err) = fs::rename(&tmp_path, &target) {
                    let _ = fs::remove_file(&tmp_path);
                    if !target.exists() {
                        return Err(err.into());
                    }
                }
                Ok(())
            }
            Self::Memory { blobs } => {
                let mut guard = blobs
                    .lock()
                    .map_err(|e| StorageError::LockPoisoned(e.to_string()))?;
                guard.entry(hash.to_owned()).or_insert_with(|| bytes.to_vec());
                Ok(())
            }
        }
    }

    /// Read raw blob bytes for `hash`, returning `Ok(None)` if absent.
    pub fn read_bytes(&self, hash: &str) -> Result<Option<Vec<u8>>> {
        validate_hash(hash)?;
        match self {
            Self::Disk { blobs_root } => {
                let target = blobs_root.join(&hash[..2]).join(hash);
                if !target.exists() {
                    return Ok(None);
                }
                Ok(Some(fs::read(target)?))
            }
            Self::Memory { blobs } => {
                let guard = blobs
                    .lock()
                    .map_err(|e| StorageError::LockPoisoned(e.to_string()))?;
                Ok(guard.get(hash).cloned())
            }
        }
    }

    /// Delete raw blob bytes for `hash` if present. Returns `true` if something was removed.
    pub fn remove_bytes(&self, hash: &str) -> Result<bool> {
        validate_hash(hash)?;
        match self {
            Self::Disk { blobs_root } => {
                let target = blobs_root.join(&hash[..2]).join(hash);
                if !target.exists() {
                    return Ok(false);
                }
                fs::remove_file(&target)?;
                // Best-effort cleanup of empty prefix directory.
                if let Some(parent) = target.parent() {
                    let _ = fs::remove_dir(parent);
                }
                Ok(true)
            }
            Self::Memory { blobs } => {
                let mut guard = blobs
                    .lock()
                    .map_err(|e| StorageError::LockPoisoned(e.to_string()))?;
                Ok(guard.remove(hash).is_some())
            }
        }
    }

    /// Remove any stored blobs not present in `live_hashes`. Returns count of removed blobs.
    pub fn gc_unreferenced(&self, live_hashes: &HashSet<String>) -> Result<usize> {
        let mut removed = 0usize;
        match self {
            Self::Disk { blobs_root } => {
                if !blobs_root.exists() {
                    return Ok(0);
                }
                for prefix_entry in fs::read_dir(blobs_root)? {
                    let prefix_entry = prefix_entry?;
                    let prefix_path = prefix_entry.path();
                    if !prefix_path.is_dir() {
                        continue;
                    }
                    for entry in fs::read_dir(&prefix_path)? {
                        let entry = entry?;
                        let path = entry.path();
                        if !path.is_file() {
                            continue;
                        }
                        if let Some(name) = path.file_name().and_then(|n| n.to_str())
                            && validate_hash(name).is_ok()
                            && !live_hashes.contains(name)
                        {
                            fs::remove_file(&path)?;
                            removed += 1;
                        }
                    }
                    let _ = fs::remove_dir(&prefix_path);
                }
            }
            Self::Memory { blobs } => {
                let mut guard = blobs
                    .lock()
                    .map_err(|e| StorageError::LockPoisoned(e.to_string()))?;
                let before = guard.len();
                guard.retain(|hash, _| live_hashes.contains(hash));
                removed = before.saturating_sub(guard.len());
            }
        }
        Ok(removed)
    }
}
