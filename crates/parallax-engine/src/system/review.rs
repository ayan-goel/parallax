//! Compare both generated obligations and the state/event partition that
//! determines the meaning of a concrete history.
use crate::{
    review::{self, evidence, ReviewReport},
    verify::evidence::parse_document,
};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[derive(Serialize)]
struct Identity {
    spec_sha256: String,
    system_sha256: String,
    system: Value,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

struct Policy {
    identity: Identity,
    expanded: Vec<u8>,
}

impl Policy {
    fn new(spec: &[u8], system: &[u8]) -> Result<Self, String> {
        if spec.len().max(system.len()) > 1024 * 1024 {
            return Err("each policy input must fit 1 MiB".into());
        }
        let (typed, expanded) = super::expand(spec, system)?;
        if expanded.len() > 1024 * 1024 {
            return Err("expanded state policy exceeds 1 MiB".into());
        }
        Ok(Self {
            identity: Identity {
                spec_sha256: digest(spec),
                system_sha256: digest(system),
                system: json!(typed),
            },
            expanded,
        })
    }
}

#[derive(Serialize)]
pub struct Review {
    pub version: u32,
    pub target: &'static str,
    pub release_authority: bool,
    pub exit_code: u8,
    pub approval_retained: bool,
    before: Identity,
    after: Identity,
    pub system_changes: Vec<&'static str>,
    pub review: ReviewReport,
}

#[derive(Serialize)]
pub struct Audit {
    pub version: u32,
    pub target: &'static str,
    pub release_authority: bool,
    pub report_sha256: String,
    pub exit_code: u8,
    pub saved_exit_code: Option<u8>,
    pub review: Option<evidence::Audit>,
    pub diagnostic: Option<String>,
}

/// Two independent specification/system pairs. Neither model nor proposed
/// implementation controls which state obligations receive a comparison.
pub struct Pair {
    before: Policy,
    after: Policy,
    changes: Vec<&'static str>,
}

impl Pair {
    pub fn new(
        old_spec: &[u8],
        old_system: &[u8],
        spec: &[u8],
        system: &[u8],
    ) -> Result<Self, String> {
        let before = Policy::new(old_spec, old_system).map_err(|e| format!("baseline: {e}"))?;
        let after = Policy::new(spec, system).map_err(|e| format!("proposal: {e}"))?;
        // Event roles need separate review even if they leave both symbolic
        // formulas unchanged. Ignore whitespace, but keep the ordered lists.
        let changes = [
            "version",
            "revision",
            "approved",
            "state",
            "events",
            "invariant",
        ]
        .into_iter()
        .filter(|&key| before.identity.system[key] != after.identity.system[key])
        .collect();
        Ok(Self {
            before,
            after,
            changes,
        })
    }

    fn classify(&self, code: u8) -> u8 {
        if code == 0 && !self.changes.is_empty() {
            2
        } else {
            code
        }
    }

    pub async fn compare(self, timeout: u64) -> Result<Review, String> {
        let review = review::compare(&self.before.expanded, &self.after.expanded, timeout).await?;
        let exit_code = self.classify(review.exit_code);
        Ok(Review {
            version: 1,
            target: "state_review",
            release_authority: false,
            exit_code,
            approval_retained: exit_code == 0,
            before: self.before.identity,
            after: self.after.identity,
            system_changes: self.changes,
            review,
        })
    }

    pub async fn audit(&self, bytes: &[u8], timeout: u64) -> Audit {
        let mut result = Audit {
            version: 1,
            target: "state_review_replay",
            release_authority: false,
            report_sha256: digest(bytes),
            exit_code: 2,
            saved_exit_code: None,
            review: None,
            diagnostic: None,
        };
        match self.reconstruct(bytes) {
            Err(reason) => result.diagnostic = Some(reason),
            Ok((nested, code)) => {
                let checked = evidence::audit(
                    &nested,
                    &self.before.expanded,
                    &self.after.expanded,
                    timeout,
                )
                .await;
                result.exit_code = checked.exit_code;
                if checked.exit_code == 0 {
                    result.saved_exit_code = Some(code);
                } else {
                    result.diagnostic = Some("state requirement review did not replay".into());
                }
                result.review = Some(checked);
            }
        }
        result
    }

    fn reconstruct(&self, bytes: &[u8]) -> Result<(Vec<u8>, u8), String> {
        let mut saved = parse_document(bytes)?;
        let nested = saved
            .get_mut("review")
            .ok_or("missing state requirement review")?
            .take();
        let code = match nested["exit_code"].as_u64() {
            Some(inner @ (0 | 2)) => self.classify(inner as u8),
            _ => return Err("expected a completed review".into()),
        };
        // The nested outcome is provisional until its complete structural
        // review, witnesses and queries have been reconstructed separately.
        let expected = json!({"version":1,"target":"state_review","release_authority":false,
            "exit_code":code,"approval_retained":code==0,"before":self.before.identity,
            "after":self.after.identity,"system_changes":self.changes,"review":null});
        if saved != expected {
            return Err("state policy identities, changes or approval differ".into());
        }
        Ok((
            serde_json::to_vec(&nested).map_err(|e| e.to_string())?,
            code,
        ))
    }
}
