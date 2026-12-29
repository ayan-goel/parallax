use super::*;
use tempfile::tempdir;

const KEY: &str = "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef";
const DATA: &[u8] = br#"{"proof": "first evidence\nquoted \"passage\""}"#;

#[tokio::test]
async fn round_trip_replacement_and_removal_preserve_exact_bytes() {
    let temp = tempdir().unwrap();
    let root = temp.path().join("local/proofs");
    assert!(read(&root, KEY).await.unwrap().is_none());
    invalidate(&root, KEY).await.unwrap();
    assert!(!root.exists());
    write(&root, KEY, DATA).await.unwrap();
    assert_eq!(read(&root, KEY).await.unwrap().unwrap(), DATA);
    write(&root, KEY, "new ₽\n".as_bytes()).await.unwrap();
    assert_eq!(
        read(&root, KEY).await.unwrap().unwrap(),
        "new ₽\n".as_bytes()
    );
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    invalidate(&root, KEY).await.unwrap();
    invalidate(&root, KEY).await.unwrap();
    assert!(read(&root, KEY).await.unwrap().is_none());
}

#[tokio::test]
async fn invalid_keys_never_create_paths() {
    let temp = tempdir().unwrap();
    let root = temp.path().join("proofs");
    for key in [
        "".to_string(),
        "../foo".to_string(),
        "a".repeat(63),
        "g".repeat(64),
        "A".repeat(64),
        "a".repeat(65),
    ] {
        assert!(read(&root, &key).await.is_err());
        assert!(write(&root, &key, DATA).await.is_err());
        assert!(invalidate(&root, &key).await.is_err());
    }
    assert!(!root.exists());
}

#[tokio::test]
async fn mixed_versions_copied_files_and_damaged_evidence_are_rejected() {
    let temp = tempdir().unwrap();
    let root = temp.path().join("proofs");
    write(&root, KEY, DATA).await.unwrap();
    let path = root.join(format!("{KEY}.json"));
    let other = "0".repeat(64);
    fs::copy(&path, root.join(format!("{other}.json"))).unwrap();
    assert!(read(&root, &other).await.is_err());
    let original = fs::read(&path).unwrap();
    for field in ["payload", "key", "checksum", "version", "extra"] {
        let mut envelope: serde_json::Value = serde_json::from_slice(&original).unwrap();
        envelope[field] = if field == "version" {
            2.into()
        } else {
            "changed".into()
        };
        fs::write(&path, serde_json::to_vec(&envelope).unwrap()).unwrap();
        assert!(read(&root, KEY).await.is_err());
    }
    fs::write(&path, &original[..original.len() / 2]).unwrap();
    assert!(read(&root, KEY).await.is_err());
    invalidate(&root, KEY).await.unwrap();
    assert!(!path.exists());
}

#[tokio::test]
async fn oversize_or_invalid_writes_cannot_destroy_valid_entries() {
    let temp = tempdir().unwrap();
    let root = temp.path().join("proofs");
    write(&root, KEY, DATA).await.unwrap();
    assert!(write(&root, KEY, &[255]).await.is_err());
    assert!(write(&root, KEY, &vec![b'x'; MAX_PAYLOAD + 1])
        .await
        .is_err());
    assert!(write(&root, KEY, &vec![0; MAX_ENVELOPE / 6 + 1])
        .await
        .is_err());
    assert_eq!(read(&root, KEY).await.unwrap().unwrap(), DATA);
    let path = root.join(format!("{KEY}.json"));
    fs::File::create(path)
        .unwrap()
        .set_len(MAX_ENVELOPE as u64 + 1)
        .unwrap();
    assert!(read(&root, KEY).await.is_err());
}

#[cfg(unix)]
#[tokio::test]
async fn symlinks_and_shared_paths_are_never_used_or_repaired() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let temp = tempdir().unwrap();
    let root = temp.path().join("proofs");
    write(&root, KEY, DATA).await.unwrap();
    let file = root.join(format!("{KEY}.json"));
    let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&root), 0o700);
    assert_eq!(mode(&file), 0o600);

    async fn reject(root: &Path) {
        assert!(read(root, KEY).await.is_err());
        assert!(write(root, KEY, b"overwrite").await.is_err());
        assert!(invalidate(root, KEY).await.is_err());
    }
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    reject(&root).await;
    assert_eq!(mode(&file), 0o644);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
    reject(&root).await;
    assert_eq!(mode(&root), 0o755);
    fs::set_permissions(&root, fs::Permissions::from_mode(0o500)).unwrap();
    reject(&root).await;
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();

    let alias = temp.path().join("alias");
    symlink(&root, &alias).unwrap();
    reject(&alias).await;
    reject(&alias.join(".")).await;

    let saved = root.join("saved");
    fs::rename(&file, &saved).unwrap();
    symlink(&saved, &file).unwrap();
    reject(&root).await;
    assert!(file.is_symlink());
    fs::remove_file(&file).unwrap();
    fs::rename(&saved, &file).unwrap();
    assert_eq!(read(&root, KEY).await.unwrap().unwrap(), DATA);
}

#[tokio::test]
async fn concurrent_readers_only_see_complete_entries() {
    let temp = tempdir().unwrap();
    let root = temp.path().join("proofs");
    let a = vec![b'a'; 64 * 1024];
    let b = vec![b'b'; 64 * 1024];
    write(&root, KEY, &a).await.unwrap();

    let observe = async {
        for _ in 0..10 {
            let content = read(&root, KEY).await.unwrap().unwrap();
            assert!(content == a || content == b);
        }
    };
    let (x, y, ()) = tokio::join!(write(&root, KEY, &a), write(&root, KEY, &b), observe);
    x.unwrap();
    y.unwrap();
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
}
