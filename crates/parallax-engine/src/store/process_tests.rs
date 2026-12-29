//! Exercise coordination across independent runtimes and file descriptors.

use super::{quarantine, read, write, QUARANTINED};
use std::{env, fs, path::Path, time::Duration};
use tokio::{process::Command, time};

const KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const ROLE: &str = "PARALLAX_STORE_TEST_ROLE";
const ORIGINAL: &[u8] = b"original proof";
const UPDATED: &[u8] = b"replacement proof";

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

    let release = async {
        for role in ["stale", "writer", "reader", "conflict"] {
            wait_for(&dir.join(format!("{role}.ready"))).await;
        }
        fs::write(dir.join("go"), []).unwrap();
    };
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
