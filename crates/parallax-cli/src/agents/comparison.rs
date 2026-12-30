//! Compare two independently validated drafts without trusting either as approved.

use std::{collections::BTreeMap, path::PathBuf};

use anyhow::Result;
use clap::Args;
use parallax_agents::proposal::{self, Annotation, Proposal};
use parallax_engine::review::{self, ReviewReport};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::read;

#[derive(Args)]
pub(crate) struct CompareDrafts {
    /// Earlier unapproved v1 proposal, up to 64 KiB.
    #[arg(long)]
    before: PathBuf,
    /// Revised unapproved v1 proposal, up to 64 KiB.
    #[arg(long)]
    after: PathBuf,
    /// Original context for the earlier proposal, up to 16 KiB.
    #[arg(long)]
    before_context: PathBuf,
    /// Original context for the revised proposal, up to 16 KiB.
    #[arg(long)]
    after_context: PathBuf,
    /// Budget per semantic review query in milliseconds.
    #[arg(long, default_value_t = 5000)]
    timeout_ms: u64,
}

#[derive(Serialize)]
struct Identity {
    context_sha256: String,
    proposal_sha256: String,
}

struct Draft<'a> {
    identity: Identity,
    lines: Vec<&'a str>,
    proposal: Proposal,
}

impl<'a> Draft<'a> {
    fn parse(context: &'a [u8], raw: &[u8]) -> Result<Self> {
        let context = std::str::from_utf8(context)?;
        let proposal = proposal::validate(context, raw)?;
        Ok(Self {
            identity: Identity {
                context_sha256: format!("{:x}", Sha256::digest(context.as_bytes())),
                proposal_sha256: format!("{:x}", Sha256::digest(raw)),
            },
            lines: context.lines().collect(),
            proposal,
        })
    }

    fn index(&self) -> BTreeMap<&str, &Annotation> {
        self.proposal
            .annotations
            .iter()
            .map(|a| (a.id.as_str(), a))
            .collect()
    }

    fn citation(&self, item: &Annotation) -> &[&str] {
        // Each range has already been checked against this revision's own context.
        let [start, end] = item.source_lines;
        &self.lines[start - 1..end]
    }
}

#[derive(Serialize)]
struct AnnotationReview<'a> {
    id: &'a str,
    before: Option<&'a Annotation>,
    after: Option<&'a Annotation>,
    changes: Vec<&'static str>,
}

fn annotations<'a>(
    old: &'a Draft,
    new: &'a Draft,
    review: &'a ReviewReport,
) -> Vec<AnnotationReview<'a>> {
    let prior = old.index();
    let current = new.index();
    // Use the same union and ordering as the formal review so removed IDs stay visible.
    review
        .claims
        .iter()
        .map(|claim| {
            let id = claim.id.as_str();
            let before = prior.get(id).copied();
            let after = current.get(id).copied();
            let mut changes = Vec::new();
            match (before, after) {
                (None, _) => changes.push("added"),
                (_, None) => changes.push("deleted"),
                (Some(a), Some(b)) => {
                    if a.source_lines != b.source_lines {
                        changes.push("source_lines");
                    } else if old.citation(a) != new.citation(b) {
                        changes.push("citation");
                    }
                    if a.assumptions != b.assumptions {
                        changes.push("assumptions");
                    }
                    if a.positive != b.positive {
                        changes.push("positive");
                    }
                    if a.negative != b.negative {
                        changes.push("negative");
                    }
                }
            }
            AnnotationReview {
                id,
                before,
                after,
                changes,
            }
        })
        .collect()
}

fn outcome(
    review: &ReviewReport,
    annotations: &[AnnotationReview],
    context_changed: bool,
) -> (&'static str, u8) {
    // Drafts cannot retain approval. The nested review's ordinary exit 2 therefore
    // says nothing about whether any checks failed to resolve or the drafts differ.
    if review.exit_code == 3 {
        return ("error", 3);
    }
    if review.diagnostic.is_some()
        || review
            .claims
            .iter()
            .flat_map(|c| &c.checks)
            .any(|q| q.status == "unresolved")
    {
        return ("unresolved", 2);
    }
    if context_changed
        || review.before_context != review.after_context
        || review.claims.iter().any(|c| !c.changes.is_empty())
        || annotations.iter().any(|a| !a.changes.is_empty())
    {
        return ("changed", 2);
    }
    ("unchanged", 0)
}

impl CompareDrafts {
    pub(crate) async fn run(self) -> Result<u8> {
        let (old_text, new_text, old_raw, new_raw) = tokio::try_join!(
            read(&self.before_context, 16384),
            read(&self.after_context, 16384),
            read(&self.before, 65536),
            read(&self.after, 65536),
        )?;
        let old = match Draft::parse(&old_text, &old_raw) {
            Ok(d) => d,
            Err(e) => return super::invalid(format!("invalid earlier proposal: {e:#}")),
        };
        let new = match Draft::parse(&new_text, &new_raw) {
            Ok(d) => d,
            Err(e) => return super::invalid(format!("invalid revised proposal: {e:#}")),
        };
        let review = match review::compare(
            &serde_json::to_vec(&old.proposal.spec)?,
            &serde_json::to_vec(&new.proposal.spec)?,
            self.timeout_ms,
        )
        .await
        {
            Ok(r) => r,
            Err(e) => return super::invalid(e),
        };
        let annotations = annotations(&old, &new, &review);
        let context_changed = old_text != new_text;
        let (status, exit_code) = outcome(&review, &annotations, context_changed);
        let report = serde_json::json!({
            "version": 1, "target": "draft_comparison", "status": status,
            "exit_code": exit_code, "release_authority": false,
            "before": old.identity, "after": new.identity, "context_changed": context_changed,
            "review": review, "annotations": annotations,
        });
        println!("{}", serde_json::to_string_pretty(&report)?);
        Ok(exit_code)
    }
}
