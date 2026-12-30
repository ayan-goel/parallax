//! Unsupported signatures need useful diagnostics even without a compiler.
use std::{fs, process::Command};

#[test]
fn explain_unsupported_rust_item_boundaries_without_executing_them() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fs::write(
        d.join("spec"),
        r#"{"version":1,"scope":"Synthetic dimensions",
        "inputs":[{"name":"width","type":"u64"}],"outputs":[],"requirements":[]}"#,
    )
    .unwrap();
    for (body, reason) in [
        (
            "impl Shape for Square { fn area(&self) -> u64 { 0 } }",
            "impl blocks",
        ),
        ("trait Shape { fn area(&self) -> u64; }", "traits"),
        (
            "fn area(&self, width: Width) -> Result<u64, Error> { width.get() }",
            "methods",
        ),
        (
            "pub fn area(&self, width: u64) -> u64 { width }",
            "receiver",
        ),
        (
            "pub fn area(width: Width) -> u64 { width.0 }",
            "bool or u64",
        ),
        (
            "pub fn area(width: u64) -> Result<u64, Error> { Ok(width) }",
            "return type",
        ),
        (
            "pub fn area(width: u64) -> u64 { width } pub fn extra() {}",
            "one standalone",
        ),
    ] {
        fs::write(d.join("source"), body).unwrap();
        for flags in [
            &[][..],
            &["--spans"][..],
            &["--inputs", r#"{"width":"3"}"#][..],
        ] {
            let out = Command::new(env!("CARGO_BIN_EXE_parallax"))
                .current_dir(d)
                .env("PATH", "")
                .args(["inspect-rust", "--spec", "spec", "--source", "source"])
                .args(flags)
                .output()
                .unwrap();
            assert_eq!(out.status.code(), Some(2));
            assert!(out.stdout.is_empty());
            let message = String::from_utf8(out.stderr).unwrap();
            assert!(message.contains(reason), "{reason}: {message}");
            assert!(message.starts_with("parallax: 1:"), "{message}");
        }
    }
}
