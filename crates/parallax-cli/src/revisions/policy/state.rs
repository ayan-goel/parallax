//! Review the specification and system at each pinned revision as one policy.
use std::path::Path;

use parallax_engine::{
    system::review::{self as state, Pair},
    verify::evidence::parse_document,
};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{ci, identity, review, Failure, Git, Selection};
use crate::Format;

pub(crate) struct Paths<'a> {
    pub spec: &'a Path,
    pub system: &'a Path,
}

#[derive(Serialize)]
struct Objects {
    spec: Value,
    system: Value,
}

struct Bound {
    base: Objects,
    candidate: Objects,
    pair: Pair,
}

async fn read(git: &Git<'_>, commit: &str, path: &Path) -> Result<(Value, Vec<u8>), Failure> {
    let path = path
        .to_str()
        .ok_or_else(|| Failure::Input("expected a UTF-8 policy path".into()))?;
    let blob = git.blob(commit, path).await?;
    Ok((identity(commit, path, &blob), blob.bytes))
}

impl Selection {
    async fn bind_state(&self, old: Paths<'_>, new: Paths<'_>) -> Result<Bound, Failure> {
        let (Some(base), Some(candidate)) = (&self.base, &self.candidate) else {
            return Err(Failure::Input("supply both revisions".into()));
        };
        let git = Git(self.repo.as_deref().unwrap_or_else(|| Path::new(".")));
        let (base, tip) = git.pair(base, candidate).await?;
        // Each pair comes from a single immutable commit. The candidate may
        // propose different policy, but cannot supply its own trusted baseline.
        let (old_spec, spec) = read(&git, &base, old.spec)
            .await
            .map_err(|e| e.at("base specification"))?;
        let (old_system, system) = read(&git, &base, old.system)
            .await
            .map_err(|e| e.at("base system"))?;
        let (new_spec, proposal) = read(&git, &tip, new.spec)
            .await
            .map_err(|e| e.at("proposed specification"))?;
        let (new_system, definition) = read(&git, &tip, new.system)
            .await
            .map_err(|e| e.at("proposed system"))?;
        let pair = Pair::new(&spec, &system, &proposal, &definition).map_err(Failure::Input)?;
        Ok(Bound {
            base: Objects {
                spec: old_spec,
                system: old_system,
            },
            candidate: Objects {
                spec: new_spec,
                system: new_system,
            },
            pair,
        })
    }

    pub(crate) async fn state(
        &self,
        old: Paths<'_>,
        new: Paths<'_>,
        saved: Option<&[u8]>,
        timeout: u64,
        format: Format,
    ) -> anyhow::Result<u8> {
        let bound = match self.bind_state(old, new).await {
            Ok(bound) => bound,
            Err(reason) => return reject(reason),
        };
        if let Some(bytes) = saved {
            let audit = bound.replay(bytes, timeout).await;
            match format {
                Format::Json => println!("{}", ci::encode(&audit)?),
                Format::Text => {
                    println!(
                        "Git state review replay · exit {} · no release authority",
                        audit.exit_code
                    );
                    if let Some(code) = audit.review.as_ref().and_then(|r| r.saved_exit_code) {
                        println!("Saved review exit  {code}");
                    }
                    if let Some(reason) = audit.diagnostic {
                        println!("{}", ci::literal(&reason));
                    }
                }
            }
            return Ok(audit.exit_code);
        }
        let report = match bound.pair.compare(timeout).await {
            Ok(report) => report,
            Err(reason) => return reject(Failure::Input(reason)),
        };
        match format {
            Format::Json => {
                let value = json!({"target":"git_state_review","version":1,"release_authority":false,
                    "exit_code":report.exit_code,"base":bound.base,"candidate":bound.candidate,"review":report});
                println!("{}", ci::encode(&value)?);
            }
            Format::Text => {
                review::state_summary(&report)?;
                for (label, files) in [("Base", bound.base), ("Proposal", bound.candidate)] {
                    for file in [files.spec, files.system] {
                        println!(
                            "{label}  {}  {}",
                            file["commit"],
                            ci::literal(file["path"].as_str().unwrap_or_default())
                        );
                    }
                }
            }
        }
        Ok(report.exit_code)
    }
}

fn reject(error: Failure) -> anyhow::Result<u8> {
    let (code, reason) = match error {
        Failure::Input(s) => (2, s),
        Failure::Tool(s) => (3, s),
    };
    eprintln!("parallax: {}", ci::literal(&reason));
    Ok(code)
}

#[derive(Serialize)]
struct Audit {
    version: u32,
    target: &'static str,
    release_authority: bool,
    report_sha256: String,
    exit_code: u8,
    review: Option<state::Audit>,
    diagnostic: Option<String>,
}

impl Bound {
    async fn replay(&self, bytes: &[u8], timeout: u64) -> Audit {
        let mut audit = Audit {
            version: 1,
            target: "git_state_review_replay",
            release_authority: false,
            report_sha256: format!("{:x}", Sha256::digest(bytes)),
            exit_code: 2,
            review: None,
            diagnostic: None,
        };
        match self.nested(bytes) {
            Ok(nested) => {
                let result = self.pair.audit(&nested, timeout).await;
                audit.exit_code = result.exit_code;
                audit.diagnostic.clone_from(&result.diagnostic);
                audit.review = Some(result);
            }
            Err(reason) => audit.diagnostic = Some(reason),
        }
        audit
    }

    fn nested(&self, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let mut saved = parse_document(bytes)?;
        let review = saved
            .get_mut("review")
            .ok_or("missing state review")?
            .take();
        // Bind file roles, paths and both commits before asking the engine to
        // run any symbolic checks. Identical blob bytes alone cannot do that.
        let expected = json!({"target":"git_state_review","version":1,"release_authority":false,
            "exit_code":review["exit_code"],"base":self.base,"candidate":self.candidate,"review":null});
        if saved != expected {
            return Err("state policy objects or wrapper differ".into());
        }
        serde_json::to_vec(&review).map_err(|e| e.to_string())
    }
}
