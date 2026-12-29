//! Storage limits cover committed proof envelopes. Quarantine markers must
//! outlive eviction, even when no proof for that key remains on disk.

use std::{fs, io, path::Path};

pub(super) const STAGE_PREFIX: &str = ".parallax-stage-";
pub(super) const STAGE_RANDOM: usize = 12;

const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PROOFS: usize = 4096;

/// Called with the exclusive directory lock held, before creating any staging
/// file. All matching staging files at this point belong to interrupted writes.
pub(super) fn reserve(root: &Path, path: &Path, incoming: usize) -> Result<(), String> {
    make_room(root, path, incoming, MAX_BYTES, MAX_PROOFS).map_err(|e| e.to_string())
}

fn make_room(
    root: &Path,
    destination: &Path,
    incoming: usize,
    max_bytes: u64,
    max_proofs: usize,
) -> io::Result<()> {
    if incoming as u64 > max_bytes || max_proofs == 0 {
        return Err(io::Error::other("proof exceeds cache capacity"));
    }
    let mut proofs = Vec::new();
    let mut bytes = incoming as u128;
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let stage = name.strip_prefix(STAGE_PREFIX).is_some_and(|suffix| {
            suffix.len() == STAGE_RANDOM && suffix.bytes().all(|b| b.is_ascii_alphanumeric())
        });
        let proof = name.strip_suffix(".json").is_some_and(|key| {
            key.len() == 64 && key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        });
        if !stage && !proof {
            continue;
        }
        // DirEntry::metadata does not follow symlinks. Leave unrelated,
        // non-private and non-regular entries untouched.
        let info = entry.metadata()?;
        if !info.is_file() || super::private(&info).is_err() {
            continue;
        }
        let path = entry.path();
        if stage {
            fs::remove_file(path)?;
        } else if path != destination {
            // The destination stays intact until atomic replacement succeeds.
            bytes += u128::from(info.len());
            proofs.push((info.modified()?, path, info.len()));
        }
    }

    let mut count = proofs.len() + 1;
    if count <= max_proofs && bytes <= u128::from(max_bytes) {
        return Ok(());
    }
    // The filename breaks ties on filesystems with coarse modification times.
    proofs.sort_unstable();
    for (_, path, size) in proofs {
        fs::remove_file(path)?;
        bytes -= u128::from(size);
        count -= 1;
        if count <= max_proofs && bytes <= u128::from(max_bytes) {
            break;
        }
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{
        os::unix::fs::{symlink, OpenOptionsExt, PermissionsExt},
        path::PathBuf,
        time::{Duration, SystemTime},
    };
    use tempfile::tempdir;

    fn proof(root: &Path, id: u8) -> PathBuf {
        root.join(format!("{id:064x}.json"))
    }

    fn create(path: &Path, size: u64, timestamp: u64) {
        let file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(path)
            .unwrap();
        file.set_len(size).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(timestamp))
            .unwrap();
    }

    #[test]
    fn count_limit_evicts_oldest_then_filename_and_preserves_destination() {
        let root = tempdir().unwrap();
        let paths = [0, 1, 2, 3, 4].map(|id| proof(root.path(), id));
        let [target, recent, tie_first, tie_second, oldest] = &paths;
        for (path, time) in paths.iter().zip([1, 4, 3, 3, 2]) {
            create(path, 1, time);
        }
        make_room(root.path(), target, 1, 10, 3).unwrap();
        assert!(!oldest.exists() && !tie_first.exists());
        assert!(recent.exists() && tie_second.exists() && target.exists());
    }

    #[test]
    fn byte_limit_counts_the_new_envelope_instead_of_the_old_one() {
        let root = tempdir().unwrap();
        let other = proof(root.path(), 0);
        let target = proof(root.path(), 1);
        create(&target, 4, 1);
        create(&other, MAX_BYTES - 2, 2);
        reserve(root.path(), &target, 2).unwrap();
        assert!(other.exists());
        reserve(root.path(), &target, 3).unwrap();
        assert!(!other.exists());
        assert_eq!(fs::metadata(&target).unwrap().len(), 4);
    }

    #[test]
    fn reap_only_private_staging_files_and_never_evict_quarantine() {
        let root = tempdir().unwrap();
        let root = root.path();
        let orphan = root.join(".parallax-stage-aBc123DeF456");
        create(&orphan, 8, 1);
        let keep = [
            proof(root, 0).with_extension("quarantine"),
            root.join(".parallax-stage-aBc123DeF45"),
            root.join(".parallax-stage-aBc123DeF4567"),
            root.join(".parallax-stage-aBc123DeF45_"),
            root.join(format!("{}.json", "A".repeat(64))),
            root.join("foreign.json"),
        ];
        for path in &keep {
            create(path, 8, 1);
        }
        let shared = root.join(".parallax-stage-aaaaaaaaaaaa");
        create(&shared, 8, 1);
        fs::set_permissions(&shared, fs::Permissions::from_mode(0o644)).unwrap();
        let link = root.join(".parallax-stage-bbbbbbbbbbbb");
        symlink(&keep[0], &link).unwrap();
        let dir = proof(root, 1);
        fs::create_dir(&dir).unwrap();
        make_room(root, &proof(root, 2), 1, 1, 1).unwrap();
        assert!(!orphan.exists());
        assert!(shared.exists() && link.is_symlink() && dir.is_dir());
        assert!(keep.iter().all(|path| path.exists()));
    }
}
