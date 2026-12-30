//! Neither a source filename nor a claimed test result is a proof.
use std::{fs, process::Command};

#[test]
fn an_unpinned_module_never_reaches_the_parser_or_solver() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    for (path, _) in parallax_rust::modules::FILES {
        let path = d.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"unreviewed").unwrap();
    }
    fs::write(d.join("observations"), "{}").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_parallax"))
        .current_dir(d)
        .env("PATH", "")
        .args([
            "check-module",
            "--root",
            ".",
            "--contract",
            "identity",
            "--observations",
            "observations",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unreviewed module input"));
}
