//! Configuration is read only from the resolved base. The proposal supplies
//! no commands, paths, approval flags or choices of which checks to run.
use super::{CheckRepo, Failure, Git, Revisions};
use crate::revisions::identity;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Config {
    version: u32,
    checks: Vec<Entry>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub id: String,
    kind: Kind,
    spec: String,
    path: String,
    candidate_path: Option<String>,
    trait_file: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Function,
    Result,
}

impl Entry {
    pub fn selection(&self, args: &CheckRepo, plan: &Plan) -> Revisions {
        Revisions {
            repo: args.repo.clone(),
            base: plan.base.clone(),
            candidate: plan.candidate.clone(),
            spec: self.spec.clone(),
            path: self.path.clone(),
            candidate_path: self.candidate_path.clone(),
            timeout_ms: args.timeout_ms,
            ci: false,
            fallible: matches!(self.kind, Kind::Result),
            trait_file: self.trait_file.clone(),
            audit: None,
        }
    }
}

#[derive(Serialize)]
pub(super) struct Plan {
    pub base: String,
    pub candidate: String,
    pub config: Value,
    pub timeout_ms: u64,
    pub selected: Vec<Entry>,
    pub changed_controls: BTreeSet<String>,
    pub uncovered_rust: BTreeSet<String>,
    pub changed_files: usize,
}

fn invalid(reason: &str) -> Failure {
    Failure::Input(reason.into())
}

impl Config {
    pub(super) fn parse(bytes: &[u8]) -> Result<Self, Failure> {
        let config: Self = serde_json::from_slice(bytes)
            .map_err(|e| Failure::Input(format!("invalid repository config: {e}")))?;
        // Serial comparison bounds solver work per invocation. Reject an
        // empty plan rather than treating absence of checks as a pass.
        if config.version != 1 || !(1..=16).contains(&config.checks.len()) {
            return Err(invalid("expected config version 1 and 1–16 checks"));
        }
        let mut seen = BTreeSet::new();
        for item in &config.checks {
            if !(1..=64).contains(&item.id.len())
                || !item
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                || !seen.insert(&item.id)
            {
                return Err(invalid(
                    "expected unique short check IDs using letters, digits, dash or underscore",
                ));
            }
            if matches!(item.kind, Kind::Function) && item.trait_file.is_some() {
                return Err(invalid("trait_file requires a result check"));
            }
            for p in [&item.spec, &item.path]
                .into_iter()
                .chain(item.candidate_path.iter())
                .chain(item.trait_file.iter())
            {
                if p.len() > 4096
                    || p.contains(['\\', '\0', '\r', '\n', '\t'])
                    || p.split('/').any(|c| matches!(c, "" | "." | ".."))
                {
                    return Err(invalid(
                        "expected literal repository paths up to 4096 bytes",
                    ));
                }
            }
        }
        Ok(config)
    }
}

impl Plan {
    pub async fn resolve(args: &CheckRepo) -> Result<Self, Failure> {
        let git = Git(&args.repo);
        let (base, candidate) = git.pair(&args.base, &args.candidate).await?;
        let file = git
            .blob(&base, &args.config)
            .await
            .map_err(|e| e.at("base configuration"))?;
        let config = identity(&base, &args.config, &file);
        let selected = Config::parse(&file.bytes)?.checks;
        let changes = git.changes(&base, &candidate).await?;
        let mut changed_controls = BTreeSet::new();
        let mut uncovered_rust = BTreeSet::new();
        for (deleted, path) in &changes {
            // A rename covers the old path only when it was actually deleted.
            // Changing a still-present old file requires its own candidate check.
            if path == &args.config
                || selected
                    .iter()
                    .any(|s| &s.spec == path || s.trait_file.as_ref() == Some(path))
            {
                changed_controls.insert(path.clone());
            } else if path.ends_with(".rs")
                && !selected.iter().any(|s| {
                    if *deleted {
                        &s.path == path && s.candidate_path.as_ref().is_some_and(|p| p != path)
                    } else {
                        s.candidate_path.as_ref().unwrap_or(&s.path) == path
                    }
                })
            {
                uncovered_rust.insert(path.clone());
            }
        }
        Ok(Self {
            base,
            candidate,
            config,
            timeout_ms: args.timeout_ms,
            selected,
            changed_controls,
            uncovered_rust,
            changed_files: changes.len(),
        })
    }
    pub fn review_required(&self) -> bool {
        !self.changed_controls.is_empty() || !self.uncovered_rust.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_partial_ambiguous_or_unbounded_plans() {
        let row = serde_json::json!({"id":"rule","kind":"function","spec":"s","path":"p"});
        let invalid = |checks: Value| {
            assert!(Config::parse(
                serde_json::json!({"version":1,"checks":checks})
                    .to_string()
                    .as_bytes()
            )
            .is_err())
        };
        invalid(serde_json::json!([]));
        invalid(serde_json::json!([row, row]));
        for key in ["command", "trait_file", "path", "spec", "id"] {
            let mut altered = row.clone();
            altered[key] = Value::from("../file");
            invalid(serde_json::json!([altered]));
        }
        assert!(Config::parse(br#"{"version":1,"checks":[],"checks":[]}"#).is_err());
    }
}
