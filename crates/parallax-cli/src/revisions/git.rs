//! Read immutable objects through Git plumbing. No paths in the selected
//! revisions are opened in the working tree or passed through checkout filters.

use std::{env, path::Path, process::Stdio, time::Duration};

use tokio::{io::AsyncReadExt, process::Command, time::timeout};

use crate::MAX_BYTES;

#[derive(Debug)]
pub(super) enum Failure {
    Input(String),
    Tool(String),
}

impl From<std::io::Error> for Failure {
    fn from(e: std::io::Error) -> Self {
        Self::Tool(format!("local Git I/O failed: {e}"))
    }
}

type Result<T> = std::result::Result<T, Failure>;

pub(super) struct Git<'a>(pub &'a Path);

pub(super) struct Blob {
    pub id: String,
    pub bytes: Vec<u8>,
}

fn object_id(raw: &str) -> bool {
    matches!(raw.len(), 40 | 64) && raw.bytes().all(|c| c.is_ascii_hexdigit())
}

fn parse_id(raw: &[u8]) -> Result<&str> {
    std::str::from_utf8(raw)
        .ok()
        .and_then(|s| s.strip_suffix('\n'))
        .filter(|id| object_id(id))
        .ok_or_else(|| Failure::Tool("invalid Git ID response".into()))
}

impl Git<'_> {
    /// Some commands use status 1 for "no match". Never interpret a crash or
    /// an oversized response as an ordinary miss.
    async fn command(
        &self,
        args: &[&str],
        limit: u64,
        allow_missing: bool,
    ) -> Result<Option<Vec<u8>>> {
        let mut command = Command::new("git");
        command.current_dir(self.0).env_clear();
        for name in ["PATH", "SystemRoot"] {
            if let Some(value) = env::var_os(name) {
                command.env(name, value);
            }
        }
        command
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", "")
            .args(["--no-replace-objects", "--literal-pathspecs"])
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .kill_on_drop(true);
        timeout(Duration::from_secs(10), async {
            let mut child = command.spawn()?;
            let mut bytes = Vec::new();
            let stdout = child
                .stdout
                .take()
                .ok_or_else(|| Failure::Tool("Git stdout unavailable".into()))?;
            stdout.take(limit + 1).read_to_end(&mut bytes).await?;
            if bytes.len() as u64 > limit {
                return Err(Failure::Tool(format!(
                    "git {} output exceeds {limit} bytes",
                    args[0]
                )));
            }
            let status = child.wait().await?;
            if status.success() {
                Ok(Some(bytes))
            } else if allow_missing && status.code() == Some(1) {
                Ok(None)
            } else {
                Err(Failure::Tool(format!("git {} failed ({status})", args[0])))
            }
        })
        .await
        .map_err(|_| Failure::Tool(format!("git {} exceeded 10 seconds", args[0])))?
    }

    async fn required(&self, args: &[&str], limit: u64) -> Result<Vec<u8>> {
        self.command(args, limit, false)
            .await?
            .ok_or_else(|| Failure::Tool("missing Git output".into()))
    }

    pub async fn root(&self) -> Result<()> {
        // Prevent a misspelled repository directory from silently selecting
        // a different containing repository through Git's upward search.
        if self.required(&["rev-parse", "--show-prefix"], 4096).await? != b"\n" {
            return Err(Failure::Input("--repo must name a repository root".into()));
        }
        Ok(())
    }

    /// Resolve both selectors before reading bodies. Identical refs must
    /// describe one snapshot even if another process advances the branch.
    pub async fn pair(&self, base: &str, candidate: &str) -> Result<(String, String)> {
        self.root().await?;
        let first = self.commit(base).await.map_err(|e| e.at("base"))?;
        let second = if base == candidate {
            first.clone()
        } else {
            self.commit(candidate)
                .await
                .map_err(|e| e.at("candidate"))?
        };
        Ok((first, second))
    }

    pub async fn commit(&self, selector: &str) -> Result<String> {
        // Even rev-parse --verify may resolve a missing refs/heads/name to
        // refs/heads/refs/heads/name. Resolve named refs exactly before peeling.
        let resolved;
        let oid = if object_id(selector) {
            selector
        } else if selector == "HEAD" || selector.starts_with("refs/") {
            if self
                .command(
                    &["show-ref", "--verify", "--quiet", "--", selector],
                    0,
                    true,
                )
                .await?
                .is_none()
            {
                return Err(Failure::Input("ref unavailable".into()));
            }
            resolved = self
                .required(&["show-ref", "--verify", "--hash", "--", selector], 65)
                .await?;
            parse_id(&resolved)?
        } else {
            return Err(Failure::Input(
                "expected HEAD, a full refs/... name or a full commit ID".into(),
            ));
        };
        let peeled = format!("{oid}^{{commit}}");
        let raw = self
            .command(
                &[
                    "rev-parse",
                    "--quiet",
                    "--verify",
                    "--end-of-options",
                    &peeled,
                ],
                65,
                true,
            )
            .await?
            .ok_or_else(|| Failure::Input("commit unavailable".into()))?;
        let id = parse_id(&raw)?;
        if object_id(selector) && !id.eq_ignore_ascii_case(selector) {
            return Err(Failure::Input("expected a full commit ID".into()));
        }
        Ok(id.into())
    }

    pub async fn changes(&self, base: &str, candidate: &str) -> Result<Vec<(bool, String)>> {
        // Use tree objects alone. Rename detection would hide the old path,
        // and line-based output would misinterpret legal Git filenames.
        let raw = self
            .required(
                &[
                    "diff-tree",
                    "--no-commit-id",
                    "--no-renames",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--ignore-submodules=none",
                    "--name-status",
                    "-r",
                    "-z",
                    base,
                    candidate,
                    "--",
                ],
                MAX_BYTES,
            )
            .await?;
        if raw.is_empty() {
            return Ok(Vec::new());
        }
        let mut changes = vec![];
        let mut fields = raw
            .strip_suffix(&[0])
            .ok_or_else(|| Failure::Tool("truncated Git change list".into()))?
            .split(|b| *b == 0);
        while let Some(status) = fields.next() {
            if !matches!(status, b"A" | b"M" | b"D" | b"T") {
                return Err(Failure::Input("unsupported change status".into()));
            }
            let path = fields
                .next()
                .ok_or_else(|| Failure::Tool("missing Git path".into()))?;
            let path = std::str::from_utf8(path)
                .map_err(|_| Failure::Input("non-UTF-8 change path".into()))?;
            changes.push((status == b"D", path.to_owned()));
        }
        Ok(changes)
    }

    pub async fn blob(&self, commit: &str, path: &str) -> Result<Blob> {
        if path.contains(['\\', '\n', '\r', '\t'])
            || path.split('/').any(|s| matches!(s, "" | "." | ".."))
        {
            return Err(Failure::Input(
                "expected a literal repository-relative path".into(),
            ));
        }
        let raw = self
            .required(
                &["ls-tree", "-z", "--full-tree", commit, "--", path],
                path.len() as u64 + 128,
            )
            .await?;
        if raw.is_empty() {
            return Err(Failure::Input("path absent at selected commit".into()));
        }
        // Match the exact returned path even when Git path handling differs
        // across platforms. Reject symlinks, directories and submodules.
        let (entry, found) = std::str::from_utf8(&raw)
            .ok()
            .and_then(|s| s.strip_suffix('\0'))
            .and_then(|s| s.split_once('\t'))
            .ok_or_else(|| Failure::Tool("invalid Git tree response".into()))?;
        if found != path {
            return Err(Failure::Input("path did not match exactly".into()));
        }
        let id = entry
            .strip_prefix("100644 blob ")
            .or_else(|| entry.strip_prefix("100755 blob "))
            .filter(|id| object_id(id))
            .ok_or_else(|| Failure::Input("expected a regular file".into()))?;
        let bytes = self.required(&["cat-file", "blob", id], MAX_BYTES).await?;
        Ok(Blob {
            id: id.into(),
            bytes,
        })
    }
}
