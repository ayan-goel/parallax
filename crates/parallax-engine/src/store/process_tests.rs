//! Exercise coordination across independent runtimes and file descriptors.

use super::{quarantine, read, write, QUARANTINED};
use std::{env, fs, path::Path, time::Duration};
use tokio::{process::Command, time};

const KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const ROLE: &str = "PARALLAX_STORE_TEST_ROLE";
const ORIGINAL: &[u8] = b"original proof";
const UPDATED: &[u8] = b"replacement proof";

async fn release_workers(dir: &Path, roles: &[&str]) {
    for role in roles {
        wait_for(&dir.join(format!("{role}.ready"))).await;
    }
    fs::write(dir.join("go"), []).unwrap();
}

async fn child(dir: &Path, role: &str) {
    let mut command = Command::new(env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "store::process_tests::concurrent_publishers_and_quarantine",
        ])
        .env(ROLE, role)
        .current_dir(dir)
        .kill_on_drop(true);
    let output = time::timeout(Duration::from_secs(20), command.output())
        .await
        .unwrap_or_else(|_| panic!("child {role} timed out"))
        .unwrap();
    assert!(output.status.success(), "{role}: {output:?}");
    // libtest exits successfully when a filter accidentally matches zero tests.
    assert!(dir.join(format!("{role}.finished")).exists(), "{role}");
}

async fn wait_for(path: &Path) {
    time::timeout(Duration::from_secs(10), async {
        while !path.try_exists().unwrap() {
            time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("missing barrier {path:?}"));
}

async fn denied(store: &Path) {
    assert!(store.join(format!("{KEY}.quarantine")).is_file());
    assert!(!store.join(format!("{KEY}.json")).try_exists().unwrap());
    assert_eq!(read(store, KEY).await.unwrap_err(), QUARANTINED);
    assert_eq!(write(store, KEY, UPDATED).await.unwrap_err(), QUARANTINED);
    assert!(!store.join(format!("{KEY}.json")).try_exists().unwrap());
}

async fn worker(role: &str) {
    let store = Path::new("proofs");
    match role {
        "interrupted" => {
            use std::io::Write;
            // Simulate a process exiting between staging and publication.
            // Exit without running the temporary file's cleanup handler.
            let _lock = super::lock(store).unwrap();
            let mut stage = tempfile::Builder::new()
                .prefix(super::maintenance::STAGE_PREFIX)
                .rand_bytes(super::maintenance::STAGE_RANDOM)
                .tempfile_in(store)
                .unwrap();
            stage.write_all(b"partial envelope").unwrap();
            fs::write(
                "interrupted.finished",
                stage.path().file_name().unwrap().as_encoded_bytes(),
            )
            .unwrap();
            std::process::exit(0);
        }
        "restart" => denied(store).await,
        "missing" => quarantine(store, KEY, "no published entry").await.unwrap(),
        "insert-a" | "insert-b" | "replace" => {
            let key = match role {
                "insert-a" => "a",
                "insert-b" => "b",
                _ => "c",
            }
            .repeat(64);
            let old = read(store, &key).await.unwrap();
            assert_eq!(old.as_deref(), (role == "replace").then_some(ORIGINAL));
            fs::write(format!("{role}.ready"), []).unwrap();
            wait_for(Path::new("go")).await;
            write(store, &key, UPDATED).await.unwrap();
        }
        "stale" | "writer" | "reader" | "conflict" => {
            // Everyone has seen the old proof before anyone is allowed to act.
            let old = read(store, KEY).await.unwrap().unwrap();
            assert_eq!(old, ORIGINAL);
            fs::write(format!("{role}.ready"), []).unwrap();
            wait_for(Path::new("go")).await;
            match role {
                "conflict" => quarantine(store, KEY, "conflicting evidence")
                    .await
                    .unwrap(),
                "stale" => {
                    wait_for(Path::new("conflict.finished")).await;
                    assert_eq!(write(store, KEY, &old).await.unwrap_err(), QUARANTINED);
                    denied(store).await;
                }
                "writer" => {
                    // The rename can win before quarantine, never after it.
                    if let Err(reason) = write(store, KEY, UPDATED).await {
                        assert_eq!(reason, QUARANTINED);
                        assert!(store.join(format!("{KEY}.quarantine")).is_file());
                    }
                }
                "reader" => match read(store, KEY).await {
                    Ok(Some(bytes)) => assert!(bytes == ORIGINAL || bytes == UPDATED),
                    Ok(None) => panic!("quarantine must not appear as an ordinary miss"),
                    Err(reason) => assert_eq!(reason, QUARANTINED),
                },
                _ => unreachable!(),
            }
        }
        _ => panic!("unexpected role {role}"),
    }
    fs::write(format!("{role}.finished"), []).unwrap();
}

#[tokio::test]
async fn concurrent_publishers_and_quarantine() {
    if let Ok(role) = env::var(ROLE) {
        return worker(&role).await;
    }
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let store = dir.join("proofs");
    write(&store, KEY, ORIGINAL).await.unwrap();
    let other = "a".repeat(64);
    write(&store, &other, UPDATED).await.unwrap();

    let release = release_workers(dir, &["stale", "writer", "reader", "conflict"]);
    tokio::join!(
        child(dir, "stale"),
        child(dir, "writer"),
        child(dir, "reader"),
        child(dir, "conflict"),
        release,
    );
    // Check again after all racing workers have exited, in a new process.
    child(dir, "restart").await;
    quarantine(&store, KEY, "second report").await.unwrap();
    let original = fs::read_to_string(store.join(format!("{KEY}.quarantine"))).unwrap();
    assert_eq!(original, "conflicting evidence");
    assert_eq!(read(&store, &other).await.unwrap().unwrap(), UPDATED);
}

#[tokio::test]
async fn quarantine_survives_without_any_prior_publication() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    child(dir, "missing").await;
    child(dir, "restart").await;
}

#[tokio::test]
async fn interrupted_staging_leaves_the_previous_proof_until_replacement() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let store = dir.join("proofs");
    write(&store, KEY, ORIGINAL).await.unwrap();
    child(dir, "interrupted").await;
    let orphan = store.join(fs::read_to_string(dir.join("interrupted.finished")).unwrap());
    assert!(orphan.is_file());
    assert_eq!(read(&store, KEY).await.unwrap().unwrap(), ORIGINAL);
    write(&store, KEY, UPDATED).await.unwrap();
    assert!(!orphan.try_exists().unwrap());
    assert_eq!(read(&store, KEY).await.unwrap().unwrap(), UPDATED);
}

// Use the production limits, independently of the constants in maintenance.
const MAX_ENTRIES: usize = 4096;
const MAX_BYTES: u64 = 64 * 1024 * 1024;

fn committed(store: &Path) -> (usize, u64) {
    let mut count = 0;
    let mut bytes = 0;
    for entry in fs::read_dir(store).unwrap() {
        let entry = entry.unwrap();
        if entry.path().extension().is_some_and(|ext| ext == "json") {
            count += 1;
            bytes += entry.metadata().unwrap().len();
        }
    }
    (count, bytes)
}

// The eviction scan charges all private envelopes by filename and length, even
// when damaged. Sparse ballast fills the real store without writing 64 MiB.
fn fill(store: &Path, count: usize, bytes: u64) {
    use std::os::unix::fs::OpenOptionsExt;

    for id in 0..count {
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(store.join(format!("{id:064x}.json")))
            .unwrap();
        let share = bytes / count as u64 + u64::from((id as u64) < bytes % count as u64);
        if share > 0 {
            file.set_len(share).unwrap();
        }
    }
}

enum Limit {
    Entries,
    Bytes,
}

async fn race_at_capacity(limit: Limit) {
    use std::time::UNIX_EPOCH;

    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let store = dir.join("proofs");
    let second = "2".repeat(64);
    let survivor = "3".repeat(64);
    let sealed = "4".repeat(64);
    quarantine(&store, &sealed, "earlier conflict")
        .await
        .unwrap();
    for key in [KEY, &second, &survivor, &"c".repeat(64)] {
        write(&store, key, ORIGINAL).await.unwrap();
    }
    // The two insertions must evict exactly these two oldest envelopes.
    for key in [KEY, &second] {
        fs::File::open(store.join(format!("{key}.json")))
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(1))
            .unwrap();
    }
    let (seed_count, seed_bytes) = committed(&store);
    // Both payloads contain only unescaped ASCII. Two insertions offset the
    // two evictions exactly, leaving three payload length deltas to absorb.
    let growth = 3 * (UPDATED.len() - ORIGINAL.len()) as u64;
    let (entries, bytes) = match limit {
        Limit::Entries => (MAX_ENTRIES, seed_bytes + growth),
        // Eight sparse files keep each below the 8 MiB envelope limit.
        Limit::Bytes => (seed_count + 8, MAX_BYTES),
    };
    fill(&store, entries - seed_count, bytes - seed_bytes - growth);
    assert_eq!(committed(&store), (entries, bytes - growth));

    let publish = async {
        tokio::join!(
            child(dir, "insert-a"),
            child(dir, "insert-b"),
            child(dir, "replace")
        );
        assert_eq!(committed(&store), (entries, bytes));
        for key in [KEY, &second] {
            assert!(read(&store, key).await.unwrap().is_none());
        }
        // The stale process saw the original before eviction. Its conflicting
        // key remains blocked even though there is no longer a proof file.
        quarantine(&store, KEY, "conflict after eviction")
            .await
            .unwrap();
        fs::write(dir.join("conflict.finished"), []).unwrap();
    };
    tokio::join!(
        child(dir, "stale"),
        publish,
        release_workers(dir, &["stale", "insert-a", "insert-b", "replace"]),
    );
    for digit in ["a", "b", "c"] {
        assert_eq!(
            read(&store, &digit.repeat(64)).await.unwrap().unwrap(),
            UPDATED
        );
    }
    assert_eq!(read(&store, &survivor).await.unwrap().unwrap(), ORIGINAL);
    assert_eq!(read(&store, &sealed).await.unwrap_err(), QUARANTINED);
    assert_eq!(
        fs::read(store.join(format!("{sealed}.quarantine"))).unwrap(),
        b"earlier conflict"
    );
    assert_eq!(
        fs::read(store.join(format!("{KEY}.quarantine"))).unwrap(),
        b"conflict after eviction"
    );
    assert_eq!(fs::read_dir(&store).unwrap().count(), entries + 2);
}

#[tokio::test]
async fn competing_publications_at_the_entry_limit() {
    race_at_capacity(Limit::Entries).await;
}

#[tokio::test]
async fn competing_publications_at_the_byte_limit() {
    race_at_capacity(Limit::Bytes).await;
}
