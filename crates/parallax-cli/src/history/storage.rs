//! Atomic no-clobber publication in a dedicated, caller-trusted local directory.

use std::{
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;

use crate::MAX_BYTES;

// The nested JSON texts can double in size when quotes, backslashes and
// whitespace are escaped. The remaining bytes hold the digest and metadata.
const LEGACY_LIMIT: u64 = 2 * (16 + 1 + 1) * MAX_BYTES + 1024;
// State snapshots add one escaped system document. Keep the older formats bounded as before.
const LIMIT: u64 = LEGACY_LIMIT + 2 * MAX_BYTES;

/// Flatten the variants so existing v1 model snapshots remain byte-compatible.
/// The variant rejects extra fields left after the common metadata is read.
#[derive(Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Inputs {
    State { model: String, system: String },
    Model { model: String },
    Source { base: String, candidate: String },
}

#[derive(Serialize, Deserialize)]
pub(super) struct Snapshot {
    version: u32,
    revision: String,
    pub spec: String,
    #[serde(flatten)]
    pub inputs: Inputs,
    pub report: String,
    pub sha256: String,
}

impl Snapshot {
    fn limit(&self) -> u64 {
        match self.inputs {
            Inputs::State { .. } => LIMIT,
            _ => LEGACY_LIMIT,
        }
    }

    fn checksum(&self) -> String {
        let mut hash = Sha256::new();
        let fields = match &self.inputs {
            Inputs::State { model, system } => {
                hash.update(b"parallax-history-v3");
                vec![&self.revision, &self.spec, model, system, &self.report]
            }
            Inputs::Model { model } => {
                hash.update(b"parallax-history-v1");
                vec![&self.revision, &self.spec, model, &self.report]
            }
            Inputs::Source { base, candidate } => {
                hash.update(b"parallax-history-v2");
                vec![&self.revision, &self.spec, base, candidate, &self.report]
            }
        };
        for value in fields {
            hash.update((value.len() as u64).to_be_bytes());
            hash.update(value.as_bytes());
        }
        format!("{:x}", hash.finalize())
    }

    fn decode(bytes: &[u8], revision: &str) -> io::Result<Self> {
        if bytes.len() as u64 > LIMIT || bytes.trim_ascii_start().first() != Some(&b'{') {
            return Err(invalid("oversized or malformed history snapshot"));
        }
        let saved: Self =
            serde_json::from_slice(bytes).map_err(|_| invalid("malformed history snapshot"))?;
        if bytes.len() as u64 > saved.limit() {
            return Err(invalid("oversized history snapshot"));
        }
        if !matches!(
            (&saved.inputs, saved.version),
            (Inputs::Model { .. }, 1) | (Inputs::Source { .. }, 2) | (Inputs::State { .. }, 3)
        ) {
            return Err(invalid("unsupported history snapshot version"));
        }
        if saved.revision != revision || saved.sha256 != saved.checksum() {
            return Err(invalid("history revision or checksum mismatch"));
        }
        Ok(saved)
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, message)
}

pub(super) fn label(input: &str) -> Result<String, String> {
    if !(1..=64).contains(&input.len())
        || !input
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("revision must be 1–64 ASCII letters, digits, underscores or hyphens".into());
    }
    Ok(input.to_owned())
}

fn path(dir: &Path, revision: &str) -> io::Result<PathBuf> {
    label(revision).map_err(|s| invalid(&s))?;
    Ok(dir.join(format!("revision-{revision}.json")))
}

fn private(meta: &fs::Metadata) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.uid() != rustix::process::geteuid().as_raw() || meta.mode() & 0o077 != 0 {
            return Err(invalid("history requires private, user-owned storage"));
        }
    }
    #[cfg(not(unix))]
    let _ = meta;
    Ok(())
}

// Remove trailing separators before checking the root for symlinks. All
// ancestors and writers must be trusted throughout the operation.
fn root(dir: &Path, create: bool) -> io::Result<PathBuf> {
    let dir: PathBuf = dir.components().collect();
    if create {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        match builder.create(&dir) {
            Ok(()) => (),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e),
        }
    }
    let meta = fs::symlink_metadata(&dir)?;
    if !meta.is_dir() {
        return Err(invalid("history root must be a directory, not a symlink"));
    }
    private(&meta)?;
    Ok(dir)
}

pub(super) fn load(dir: &Path, revision: &str) -> io::Result<Snapshot> {
    let path = path(&root(dir, false)?, revision)?;
    let meta = fs::symlink_metadata(&path)?;
    if !meta.is_file() {
        return Err(invalid("expected a regular history snapshot"));
    }
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    {
        use rustix::fs::OFlags;
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32);
    }
    let file = options.read(true).open(path)?;
    let metadata = file.metadata()?;
    private(&metadata)?;
    if !metadata.is_file() || metadata.len() > LIMIT {
        return Err(invalid("invalid or oversized history snapshot"));
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    Snapshot::decode(&bytes, revision)
}

/// Only called after a successful audit on these exact bytes.
pub(super) fn publish(
    dir: &Path,
    revision: String,
    spec: Vec<u8>,
    inputs: Inputs,
    report: Vec<u8>,
) -> io::Result<String> {
    let dir = root(dir, true)?;
    let destination = path(&dir, &revision)?;
    let text = |bytes| String::from_utf8(bytes).map_err(|_| invalid("snapshot must be UTF-8"));
    let mut snapshot = Snapshot {
        version: match &inputs {
            Inputs::Model { .. } => 1,
            Inputs::Source { .. } => 2,
            Inputs::State { .. } => 3,
        },
        revision,
        spec: text(spec)?,
        inputs,
        report: text(report)?,
        sha256: String::new(),
    };
    snapshot.sha256 = snapshot.checksum();
    let bytes = serde_json::to_vec(&snapshot)?;
    if bytes.len() as u64 > snapshot.limit() {
        return Err(invalid("history snapshot exceeds size limit"));
    }

    // Sync the full file before its final name appears. Competing publishers
    // can never replace a winner, even when its contents are identical.
    let mut stage = NamedTempFile::new_in(&dir)?;
    stage.write_all(&bytes)?;
    stage.as_file().sync_all()?;
    stage.persist_noclobber(destination).map_err(|e| e.error)?;
    #[cfg(unix)]
    fs::File::open(&dir)?.sync_all()?;
    Ok(snapshot.sha256)
}
