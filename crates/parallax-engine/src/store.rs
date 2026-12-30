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
#[cfg(unix)]
mod maintenance;

#[cfg(all(test, target_os = "linux"))]
mod process_tests;

pub(crate) const QUARANTINED: &str = "proof key quarantined after conflicting evidence";

#[derive(Clone, Copy, PartialEq)]
enum Operation {
    Read,
    Write,
    Quarantine,
}

#[cfg(unix)]
fn lock(root: &Path) -> Result<fs::File, String> {
    use rustix::fs::{flock, FlockOperation, OFlags};
    use std::os::unix::fs::OpenOptionsExt;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::DIRECTORY).bits() as i32)
        .open(root)
        .map_err(|e| e.to_string())?;
    private(&file.metadata().map_err(|e| e.to_string())?)?;
    flock(&file, FlockOperation::LockExclusive).map_err(|e| e.to_string())?;
    Ok(file)
}

fn sync_directory(root: &Path) -> Result<(), String> {
    #[cfg(unix)]
    fs::File::open(root)
        .and_then(|d| d.sync_all())
        .map_err(|e| e.to_string())?;
    #[cfg(not(unix))]
    let _ = root;
    Ok(())
}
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
    operation: Operation,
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
            None if operation == Operation::Read => return Ok(None),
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
        // Lock the directory inode itself. A replaced or evicted proof file
        // must not change the coordination point. Never hold this across Z3.
        #[cfg(unix)]
        let _guard = lock(&root)?;
        if operation != Operation::Quarantine
            && metadata(&root.join(format!("{key}.quarantine")))?.is_some()
        {
            return Err(QUARANTINED.into());
        }
        let path = root.join(format!("{key}.json"));
        match metadata(&path)? {
            None if operation == Operation::Read => return Ok(None),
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
    access(dir, key, Operation::Read, |_, path, key| {
        decode(&read_file(path)?, key)
    })
    .await
}

fn read_file(path: &Path) -> Result<Vec<u8>, String> {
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
    Ok(bytes)
}

fn decode(bytes: &[u8], key: &str) -> Result<Vec<u8>, String> {
    let entry: Envelope = serde_json::from_slice(bytes).map_err(|_| "invalid cache envelope")?;
    if entry.version != VERSION
        || entry.key != key
        || entry.payload.len() > MAX_PAYLOAD
        || entry.checksum != checksum(key, entry.payload.as_bytes())
    {
        return Err("cache version, key, size or checksum mismatch".into());
    }
    Ok(entry.payload.into_bytes())
}

#[cfg(test)]
pub(crate) async fn write(dir: &Path, key: &str, data: &[u8]) -> Result<(), String> {
    publish(dir, key, data, |_| true).await.map(|_| ())
}

pub(crate) enum Publication {
    Written,
    Recheck(Vec<u8>),
}

/// Reconcile a cold result with the latest intact entry under the same
/// directory lock as publication. No solver runs under this lock.
pub(crate) async fn publish(
    dir: &Path,
    key: &str,
    data: &[u8],
    replace: impl FnOnce(&[u8]) -> bool + Send + 'static,
) -> Result<Publication, String> {
    let data = (data.len() <= MAX_PAYLOAD).then(|| data.to_owned());
    access(dir, key, Operation::Write, move |root, path, key| {
        // Invalid envelopes are safe to replace. Preserve any unreadable
        // entry that could still contain a valid, contradictory result.
        if metadata(path)?.is_some_and(|m| m.len() <= MAX_ENVELOPE as u64) {
            let bytes = read_file(path)?;
            if let Ok(current) = decode(&bytes, key) {
                if !replace(&current) {
                    return Ok(Publication::Recheck(current));
                }
            }
        }
        let data = data.ok_or("cache payload exceeds 4 MiB")?;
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
        let mut builder = tempfile::Builder::new();
        #[cfg(unix)]
        {
            maintenance::reserve(root, path, bytes.len())?;
            builder
                .prefix(maintenance::STAGE_PREFIX)
                .rand_bytes(maintenance::STAGE_RANDOM);
        }
        let mut temp = builder.tempfile_in(root).map_err(|e| e.to_string())?;
        temp.write_all(&bytes)
            .and_then(|_| temp.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        temp.persist(path).map_err(|e| e.error.to_string())?;
        sync_directory(root)?;
        Ok(Publication::Written)
    })
    .await?
    .ok_or_else(|| "missing cache publication".into())
}

/// A marker takes precedence over proof bytes, even if a crash interrupted
/// its contents or prevented removal of the old entry. Never overwrite it.
pub(crate) async fn quarantine(dir: &Path, key: &str, details: &str) -> Result<(), String> {
    let details = details.to_owned();
    access(dir, key, Operation::Quarantine, move |root, path, key| {
        quarantine_locked(root, path, key, &details)
    })
    .await
    .map(|_| ())
}

fn quarantine_locked(root: &Path, path: &Path, key: &str, details: &str) -> Result<(), String> {
    let marker = root.join(format!("{key}.quarantine"));
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options.write(true).create_new(true).open(&marker) {
        Ok(mut file) => file
            .write_all(details.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e.to_string()),
    }
    sync_directory(root)?;
    match fs::remove_file(path) {
        Ok(()) => sync_directory(root),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// Test ordinary entry removal separately from durable quarantine.
#[cfg(test)]
pub(crate) async fn invalidate(dir: &Path, key: &str) -> Result<(), String> {
    access(
        dir,
        key,
        Operation::Read,
        |_, path, _| match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        },
    )
    .await
    .map(|_| ())
}

#[cfg(test)]
mod tests;
