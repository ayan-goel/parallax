//! Drafts are emitted on stdout only. Existing policies and the checkout are
//! never changed, even when the suggested path already exists.
use super::{ci, failure, plan::Config, Failure, Git};
use crate::revisions::identity;
use clap::Args;
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Args)]
pub(crate) struct InitCheck {
    /// Local Git root. No dependency or remote access.
    #[arg(long, default_value = ".")]
    repo: PathBuf,
    /// Trusted revision containing the source and optional shared trait.
    #[arg(long, default_value = "HEAD")]
    base: String,
    /// One complete supported Rust source file at the selected commit.
    #[arg(long)]
    path: String,
    /// Stable check ID and prefix for the proposed requirement IDs.
    #[arg(long)]
    id: String,
    /// Separate declaration-only contract for a Result implementation.
    #[arg(long)]
    trait_file: Option<String>,
}

impl InitCheck {
    async fn draft(&self) -> Result<Value, Failure> {
        let git = Git(&self.repo);
        git.root().await?;
        let base = git.commit(&self.base).await?;
        let source = git.blob(&base, &self.path).await?;
        let mut record = json!({"id":self.id,"kind":"result","spec":format!("policy/{}.json",self.id),"path":self.path});
        let mut extra = Value::Null;
        let contract = if let Some(path) = &self.trait_file {
            let file = git.blob(&base, path).await?;
            extra = identity(&base, path, &file);
            record["trait_file"] = json!(path);
            Some(file.bytes)
        } else {
            None
        };
        let starter =
            parallax_rust::fallible::starter(&source.bytes, contract.as_deref(), &self.id)
                .map_err(Failure::Input)?;
        record["kind"] = json!(starter.kind);
        let config = json!({"version":1,"checks":[record]});
        // Apply the actual repository schema before suggesting a path or ID.
        Config::parse(config.to_string().as_bytes())?;
        Ok(json!({
            "version":1,"target":"repository_draft","exit_code":0,"release_authority":false,
            "source":identity(&base,&self.path,&source),"trait_file":extra,"symbol":starter.symbol,
            "config":config,"spec":starter.spec,
            "review":["Confirm input units, ranges and assumptions.","Replace equality where a change is intentional.","Obtain independent review before approving requirements."]
        }))
    }

    pub async fn run(self) -> anyhow::Result<u8> {
        let (code, doc) = match self.draft().await {
            Ok(doc) => (0, doc),
            Err(e) => {
                let (code, reason) = failure(e);
                let doc = json!({"version":1,"target":"repository_draft","release_authority":false,"exit_code":code,"diagnostic":reason});
                (code, doc)
            }
        };
        println!("{}", ci::encode(&doc)?);
        Ok(code)
    }
}
