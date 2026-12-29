//! Opt-in evidence storage under a caller-trusted local directory.
//! The directory's ancestors and the account writing it must be trusted.
//! Checksums detect accidental corruption and misplaced entries, not forgery.

use std::{
    fs::{self, DirBuilder, Metadata, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use tokio::task::spawn_blocking;

// These limits bound memory during serialization and retrieval. A large
// obligation can still be checked from scratch without caching its evidence.
const MAX_PAYLOAD: usize = 4 * 1024 * 1024;
const MAX_ENVELOPE: usize = 8 * 1024 * 1024;
const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u32,
    key: String,
    checksum: String,
    payload: String,
}

fn checksum(key: &str, bytes: &[u8]) -> String {
    // Fixed-width version and key unambiguously bind these exact payload bytes.
    let digest = Sha256::new()
        .chain_update(VERSION.to_be_bytes())
        .chain_update(key)
        .chain_update(bytes);
    format!("{:x}", digest.finalize())
}

fn private(meta: &Metadata) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        // INVARIANT: never make someone else's cache trusted by changing permissions.
        if meta.uid() != rustix::process::geteuid().as_raw() || meta.mode() & 0o077 != 0 {
            return Err(
                "cache must be owned by the current user with no group or other permissions".into(),
            );
        }
    }
    #[cfg(not(unix))]
    let _ = meta;
    Ok(())
}

fn metadata(path: &Path) -> Result<Option<Metadata>, String> {
    match fs::symlink_metadata(path) {
        Ok(info) => Ok(Some(info)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

// Use a single blocking task for filesystem work and checksum computation.
// Normalize trailing slashes before inspecting the root to avoid following links.
async fn access<T: Send + 'static>(
    dir: &Path,
    key: &str,
    create: bool,
    action: impl FnOnce(&Path, &Path, &str) -> Result<T, String> + Send + 'static,
) -> Result<Option<T>, String> {
    // A key becomes one filename. Reject path components before any filesystem I/O.
    if key.len() != 64 || !key.bytes().all(|c| matches!(c,b'0'..=b'9'|b'a'..=b'f')) {
        return Err("expected a lowercase 64-character hexadecimal cache key".into());
    }
    let root: PathBuf = dir.components().collect();
    let key = key.to_owned();
    spawn_blocking(move || {
        let info = match metadata(&root)? {
            Some(info) => info,
            None if !create => return Ok(None),
            None => {
                let mut builder = DirBuilder::new();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::DirBuilderExt;
                    builder.mode(0o700);
                }
                builder
                    .recursive(true)
                    .create(&root)
                    .map_err(|e| e.to_string())?;
                fs::symlink_metadata(&root).map_err(|e| e.to_string())?
            }
        };
        if !info.is_dir() {
            return Err("cache root must be a directory, not a symlink".into());
        }
        private(&info)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            // Conflicts require invalidation, so a read-only store is ineligible.
            if info.mode() & 0o700 != 0o700 {
                return Err("cache root must allow owner read, write and search".into());
            }
        }
        let path = root.join(format!("{key}.json"));
        match metadata(&path)? {
            None if !create => return Ok(None),
            Some(info) if !info.is_file() => {
                return Err("expected a regular cache file, not a symlink".into())
            }
            Some(info) => private(&info)?,
            None => {}
        }
        action(&root, &path, &key).map(Some)
    })
    .await
    .map_err(|e| format!("cache task failed: {e}"))?
}

/// Return only intact, key-bound bytes. Missing or unusable evidence must trigger fresh work.
pub(crate) async fn read(dir: &Path, key: &str) -> Result<Option<Vec<u8>>, String> {
    access(dir, key, false, |_, path, key| {
        let mut options = OpenOptions::new();
        #[cfg(unix)]
        {
            use rustix::fs::OFlags;
            use std::os::unix::fs::OpenOptionsExt;
            // Refuse a leaf switched to a link or FIFO since the metadata check.
            options.custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32);
        }
        let file = options.read(true).open(path).map_err(|e| e.to_string())?;
        let info = file.metadata().map_err(|e| e.to_string())?;
        if !info.is_file() || info.len() > MAX_ENVELOPE as u64 {
            return Err("invalid or oversized cache file".into());
        }
        private(&info)?;
        // Recheck actual data length so a concurrent extension cannot turn an
        // oversized file into an apparently valid prefix.
        let mut bytes = Vec::new();
        file.take(MAX_ENVELOPE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > MAX_ENVELOPE {
            return Err("oversized cache file".into());
        }
        let entry: Envelope =
            serde_json::from_slice(&bytes).map_err(|_| "invalid cache envelope")?;
        if entry.version != VERSION
            || entry.key != key
            || entry.payload.len() > MAX_PAYLOAD
            || entry.checksum != checksum(key, entry.payload.as_bytes())
        {
            return Err("cache version, key, size or checksum mismatch".into());
        }
        Ok(entry.payload.into_bytes())
    })
    .await
}

/// Atomically replace an entry containing UTF-8 evidence, preserving the original payload bytes.
pub(crate) async fn write(dir: &Path, key: &str, data: &[u8]) -> Result<(), String> {
    if data.len() > MAX_PAYLOAD {
        return Err("cache payload exceeds 4 MiB".into());
    }
    let data = data.to_owned();
    access(dir, key, true, move |root, path, key| {
        let entry = Envelope {
            version: VERSION,
            key: key.to_owned(),
            checksum: checksum(key, &data),
            payload: String::from_utf8(data).map_err(|_| "expected UTF-8 cache evidence")?,
        };
        let bytes = serde_json::to_vec(&entry).map_err(|e| e.to_string())?;
        if bytes.len() > MAX_ENVELOPE {
            return Err("cache envelope exceeds 8 MiB".into());
        }
        // Staging beside the destination keeps the rename on one filesystem.
        // Interrupted writes cannot expose incomplete evidence to another run.
        let mut temp = NamedTempFile::new_in(root).map_err(|e| e.to_string())?;
        temp.write_all(&bytes)
            .and_then(|_| temp.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        temp.persist(path).map_err(|e| e.error.to_string())?;
        Ok(())
    })
    .await
    .map(|_| ())
}

/// Forget conflicting evidence. A missing file already satisfies invalidation.
pub(crate) async fn invalidate(dir: &Path, key: &str) -> Result<(), String> {
    access(dir, key, false, |_, path, _| match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    })
    .await
    .map(|_| ())
}

#[cfg(test)]
mod tests;
