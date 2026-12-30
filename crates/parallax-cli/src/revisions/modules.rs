//! Compare committed module bodies under one independently chosen call graph.

use std::path::PathBuf;

use clap::Args;
use parallax_engine::composition::graph::{
    assemble::{assemble, identity as contract_identity},
    discover::discover,
};
use serde_json::{json, Value};

use super::{ci, identity, Failure, Git};

#[derive(Args)]
pub(crate) struct DiscoverRevisions {
    /// Local Git repository root.
    #[arg(long, default_value = ".")]
    repo: PathBuf,
    /// Trusted commit supplying wiring, requirements and original modules.
    #[arg(long)]
    base: String,
    /// Commit supplying the new module files and optional caller source.
    #[arg(long)]
    candidate: String,
    /// Repository-relative path to the protected base wiring.
    #[arg(long)]
    wiring: String,
    /// Repeat once per distinct module, from 1 to 16 paths.
    #[arg(long = "module", required = true)]
    modules: Vec<String>,
    /// Complete replacement path list after renames. Defaults to the original paths.
    #[arg(long = "candidate-module")]
    candidate_modules: Vec<String>,
    /// Compare a straight-line Rust caller at both commits against the base wiring. JSON v2.
    #[arg(long)]
    caller: Option<String>,
    /// New caller path after a rename. Defaults to --caller.
    #[arg(long, requires = "caller")]
    candidate_caller: Option<String>,
    /// Wall clock limit per solver query in milliseconds.
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
}

struct Assembly {
    modules: Vec<Value>,
    graph: Vec<u8>,
}

async fn load(
    git: &Git<'_>,
    commit: &str,
    paths: &[String],
    wiring: &[u8],
) -> Result<Assembly, Failure> {
    let mut modules = Vec::new();
    let mut contents = Vec::new();
    for path in paths {
        let blob = git.blob(commit, path).await.map_err(|e| e.at(path))?;
        let mut source = identity(commit, path, &blob);
        let contract = contract_identity(&blob.bytes).map_err(|e| Failure::Input(e).at(path))?;
        source["contract"] = json!(contract);
        modules.push(source);
        contents.push(blob.bytes);
    }
    // Let assembly match modules by their pinned contracts. Argument positions
    // and filenames do not identify a dependency across a rename.
    let graph = assemble(wiring, &contents).map_err(Failure::Input)?;
    Ok(Assembly { modules, graph })
}

// Preserve both inspections when one file is missing. A successful model
// check cannot stand in for an unavailable or mismatched source selection.
async fn inspect(git: &Git<'_>, commit: &str, path: &str, graph: &[u8]) -> (u8, Value) {
    match git.blob(commit, path).await {
        Ok(blob) => {
            let inspection = parallax_rust::calls::inspect_calls(graph, &blob.bytes);
            let code = if inspection["matches"] == true { 0 } else { 2 };
            (
                code,
                json!({"exit_code":code,"source":identity(commit,path,&blob),"inspection":inspection,"diagnostic":null}),
            )
        }
        Err(error) => {
            let (code, reason) = match error {
                Failure::Input(reason) => (2, reason),
                Failure::Tool(reason) => (3, reason),
            };
            (
                code,
                json!({"exit_code":code,"source":null,"inspection":null,"diagnostic":reason,
                "requested":{"commit":commit,"path":path}}),
            )
        }
    }
}

impl DiscoverRevisions {
    fn paths(&self) -> &[String] {
        if self.candidate_modules.is_empty() {
            &self.modules
        } else {
            &self.candidate_modules
        }
    }

    async fn compare(&self) -> Result<(u8, Value), Failure> {
        // Bound Git reads before launching tools, including on malformed selections.
        if self.modules.len() > 16 || self.paths().len() > 16 {
            return Err(Failure::Input(
                "expected 1 to 16 modules per revision".into(),
            ));
        }
        let git = Git(&self.repo);
        git.root().await?;
        let base = git.commit(&self.base).await.map_err(|e| e.at("base"))?;
        let candidate = if self.base == self.candidate {
            base.clone()
        } else {
            git.commit(&self.candidate)
                .await
                .map_err(|e| e.at("candidate"))?
        };
        // INVARIANT: the proposed commit cannot supply the modeled caller,
        // requirements or contract pins. Its Rust source is inspection data only.
        let wiring = git
            .blob(&base, &self.wiring)
            .await
            .map_err(|e| e.at("wiring"))?;
        let before = load(&git, &base, &self.modules, &wiring.bytes)
            .await
            .map_err(|e| e.at("base"))?;
        let after = load(&git, &candidate, self.paths(), &wiring.bytes)
            .await
            .map_err(|e| e.at("candidate"))?;
        let discovery = discover(&before.graph, &after.graph, None, self.timeout_ms)
            .await
            .map_err(Failure::Input)?;
        let mut exit = discovery.exit_code;
        let mut result = json!({
            "wiring":identity(&base,&self.wiring,&wiring),
            "base_modules":before.modules,"candidate_modules":after.modules,
            "discovery":discovery,"diagnostic":null,
        });
        if let Some(path) = &self.caller {
            let new_path = self.candidate_caller.as_deref().unwrap_or(path);
            let (old_code, old) = inspect(&git, &base, path, &before.graph).await;
            let (new_code, new) = inspect(&git, &candidate, new_path, &after.graph).await;
            // These diagnostics have only 0, 2 and 3. Tool failures take priority
            // over missing or divergent source, even when one graph fails.
            exit = exit.max(old_code).max(new_code);
            result["base_caller"] = old;
            result["candidate_caller"] = new;
        }
        Ok((exit, result))
    }

    pub(crate) async fn run(self) -> anyhow::Result<u8> {
        let (exit, mut report) = match self.compare().await {
            Ok(result) => result,
            Err(error) => {
                let (code, diagnostic) = match error {
                    Failure::Input(e) => (2, e),
                    Failure::Tool(e) => (3, e),
                };
                // A missing module is a selection gap, never evidence of a removed edge.
                (
                    code,
                    json!({
                        "diagnostic": diagnostic, "discovery": null,
                        "requested": {"base": self.base, "candidate": self.candidate,
                            "wiring": self.wiring, "modules": self.modules, "candidate_modules":self.paths()},
                    }),
                )
            }
        };
        if let Some(path) = &self.caller {
            report["version"] = 2.into();
            if report["discovery"].is_null() {
                report["requested"]["caller"] = json!(path);
                report["requested"]["candidate_caller"] =
                    json!(self.candidate_caller.as_ref().unwrap_or(path));
                report["base_caller"] = Value::Null;
                report["candidate_caller"] = Value::Null;
            }
        } else {
            report["version"] = 1.into();
        }
        report["target"] = "git_dependency_discovery".into();
        report["release_authority"] = false.into();
        report["timeout_ms"] = self.timeout_ms.into();
        report["exit_code"] = exit.into();
        report["full_check_required"] = (exit != 0 || self.caller.is_some()).into();
        if self.caller.is_some() {
            println!("{}", ci::encode(&report)?);
        } else {
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        Ok(exit)
    }
}
