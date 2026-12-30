//! Resolve model impact under one base-owned policy. No proposed policy bytes
//! can enter the fresh comparison or its dependency graph.
use super::{ci, identity, Blob, Failure, Git};
use crate::impact::Impact;
use clap::Args;
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Args)]
pub(crate) struct Selection {
    /// Trusted revision for --spec, --before and optional --system.
    #[arg(long, requires = "candidate", conflicts_with = "after_spec")]
    base: Option<String>,
    /// Revision supplying only --after. Requires --base.
    #[arg(long, requires = "base", conflicts_with = "after_spec")]
    candidate: Option<String>,
    /// Local Git root for committed inputs. Defaults to the current directory.
    #[arg(long,requires_all=["base","candidate"])]
    repo: Option<PathBuf>,
}

#[derive(Serialize)]
pub(crate) struct Objects {
    spec: Value,
    system: Option<Value>,
    before: Value,
    after: Value,
}

pub(crate) struct Inputs {
    pub objects: Objects,
    pub spec: Vec<u8>,
    pub system: Option<Vec<u8>>,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
}

async fn resolve(
    git: &Git<'_>,
    commit: &str,
    path: &Path,
    role: &str,
) -> Result<(Value, Blob), Failure> {
    let path = path
        .to_str()
        .ok_or_else(|| Failure::Input(format!("expected UTF-8 path for {role}")))?;
    let blob = git.blob(commit, path).await.map_err(|e| e.at(role))?;
    Ok((identity(commit, path, &blob), blob))
}

impl Selection {
    pub fn requested(&self) -> bool {
        self.base.is_some() || self.candidate.is_some() || self.repo.is_some()
    }

    pub async fn load(&self, args: &Impact) -> Result<Inputs, (u8, String)> {
        self.read(args).await.map_err(|e| match e {
            Failure::Input(reason) => (2, ci::literal(&reason)),
            Failure::Tool(reason) => (3, ci::literal(&reason)),
        })
    }

    async fn read(&self, args: &Impact) -> Result<Inputs, Failure> {
        let (Some(base), Some(candidate)) = (&self.base, &self.candidate) else {
            return Err(Failure::Input("expected both selectors".into()));
        };
        let git = Git(self.repo.as_deref().unwrap_or_else(|| Path::new(".")));
        let (old, new) = git.pair(base, candidate).await?;
        let (spec_id, spec) = resolve(&git, &old, &args.spec, "specification").await?;
        let (system_id, system) = if let Some(path) = &args.system {
            let (id, file) = resolve(&git, &old, path, "system").await?;
            (Some(id), Some(file.bytes))
        } else {
            (None, None)
        };
        let (before_id, before) = resolve(&git, &old, &args.before, "original model").await?;
        let (after_id, after) = resolve(&git, &new, &args.after, "candidate model").await?;
        Ok(Inputs {
            objects: Objects {
                spec: spec_id,
                system: system_id,
                before: before_id,
                after: after_id,
            },
            spec: spec.bytes,
            system,
            before: before.bytes,
            after: after.bytes,
        })
    }
}

impl Objects {
    pub fn print(&self, report: &impl Serialize, code: u8) -> anyhow::Result<()> {
        #[derive(Serialize)]
        struct Diagnostic<'a, T> {
            version: u32,
            target: &'static str,
            release_authority: bool,
            exit_code: u8,
            #[serde(flatten)]
            objects: &'a Objects,
            impact: &'a T,
        }
        let diagnostic = Diagnostic {
            version: 1,
            target: "git_impact",
            release_authority: false,
            exit_code: code,
            objects: self,
            impact: report,
        };
        println!("{}", ci::encode(&diagnostic)?);
        Ok(())
    }

    pub fn summary(&self) {
        for (label, file) in [
            ("Base", &self.before),
            ("Proposal", &self.after),
            ("Policy", &self.spec),
        ]
        .into_iter()
        .chain(self.system.as_ref().map(|s| ("System", s)))
        {
            println!(
                "{label}  {}  {}",
                file["commit"],
                ci::literal(file["path"].as_str().unwrap_or_default())
            );
        }
    }
}

pub(crate) fn literal(value: &str) -> String {
    ci::literal(value)
}
