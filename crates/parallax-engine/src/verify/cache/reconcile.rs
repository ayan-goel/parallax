//! A confirmed proof can arrive after another cold run found counterevidence.
//! Keep only the conflicting fact and origin for a non-proof. This metadata
//! can veto publication but can never answer a solver query.
use super::{CacheRecord, Context, Evidence, Goal, Proof, Session};
use crate::store;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Fact {
    Proven,
    Infeasible,
    Violation,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Observation {
    version: u8,
    fact: Fact,
    spec_sha256: String,
    model_sha256: String,
}

pub(super) enum PublishError {
    Skipped(String),
    Inconsistent(String),
}

pub(super) enum Entry {
    Proof(Proof),
    Observation(Observation),
}

impl Entry {
    pub(super) fn validated(
        bytes: &[u8],
        session: &Session<'_>,
        id: &str,
        goal: Goal,
        restored: Option<&mut Evidence>,
    ) -> Result<Self, String> {
        let entry = Self::parse(bytes)?;
        if let Self::Proof(proof) = &entry {
            let sample = proof.validate(session, id, goal)?;
            if let Some(evidence) = restored {
                // Validation already evaluated this assignment against all
                // current claims. Reuse that observation for the restored query.
                evidence.observe(session, &sample, 0);
            }
        }
        Ok(entry)
    }

    fn parse(bytes: &[u8]) -> Result<Self, String> {
        if let Ok(proof) = serde_json::from_slice(bytes) {
            return Ok(Self::Proof(proof));
        }
        let note: Observation =
            serde_json::from_slice(bytes).map_err(|_| "malformed proof record")?;
        let valid = |s: &str| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit());
        if note.version != 1
            || note.fact == Fact::Proven
            || !valid(&note.spec_sha256)
            || !valid(&note.model_sha256)
        {
            return Err("invalid conflict metadata".into());
        }
        Ok(Self::Observation(note))
    }

    pub(super) fn origin(&self) -> Observation {
        match self {
            Self::Proof(p) => Observation {
                version: 1,
                fact: Fact::Proven,
                spec_sha256: p.spec_sha256.clone(),
                model_sha256: p.model_sha256.clone(),
            },
            Self::Observation(note) => note.clone(),
        }
    }
}

impl Observation {
    pub(super) fn answer(ctx: &Context<'_>, evidence: &Evidence, proven: bool) -> Option<Self> {
        let answered = |purpose, status| {
            evidence
                .queries
                .iter()
                .any(|q| q.purpose == purpose && q.status == status)
        };
        let fact = if proven {
            Fact::Proven
        } else if answered("feasibility", "unsat") {
            Fact::Infeasible
        } else if answered("violation", "sat") || evidence.witness.is_some() {
            Fact::Violation
        } else {
            return None;
        };
        Some(Self {
            version: 1,
            fact,
            spec_sha256: ctx.spec_hash.into(),
            model_sha256: ctx.model_hash.into(),
        })
    }

    fn conflicts(&self, previous: &Self) -> bool {
        // A violation query is only issued after a feasible guard.
        self.fact != previous.fact
    }

    pub(super) async fn publish(
        self,
        ctx: &Context<'_>,
        record: &CacheRecord,
        id: &str,
        previous: Option<Observation>,
        proof: Option<Proof>,
        problem: (&Session<'_>, Goal),
    ) -> Result<(), PublishError> {
        use PublishError::{Inconsistent, Skipped};
        let data = match &proof {
            Some(p) => serde_json::to_vec(p),
            None => serde_json::to_vec(&self),
        }
        .map_err(|e| Skipped(e.to_string()))?;
        let mut details = serde_json::json!({
            "version":1,"key":record.key,"requirement":id,"solver":ctx.solver,
            "spec_sha256":self.spec_sha256,"model_sha256":self.model_sha256,"fact":self.fact,
        });
        let mut previous = previous;
        let mut inspected = None;
        // A known conflict survives eviction while the solver runs. When
        // another writer won a cold race, check their proof outside the lock.
        // Bound repeated replacement of malformed records under contention.
        for _ in 0..4 {
            if let Some(prior) = previous.take().filter(|p| self.conflicts(p)) {
                details["prior_spec_sha256"] = prior.spec_sha256.into();
                details["prior_model_sha256"] = prior.model_sha256.into();
                details["prior_fact"] = serde_json::json!(prior.fact);
                let mut reason = "fresh evidence contradicts a stored observation".to_owned();
                if let Err(e) =
                    store::quarantine(ctx.options.dir, &record.key, &details.to_string()).await
                {
                    reason.push_str(&format!(
                        "; failed to quarantine, retire this directory: {e}"
                    ));
                }
                return Err(Inconsistent(reason));
            }
            let fact = self.fact;
            let result = store::publish(ctx.options.dir, &record.key, &data, move |bytes| {
                // A matching fact cannot conflict, even when its assignment
                // is unusable. Replace with the independently checked result.
                if inspected.as_deref() == Some(bytes) {
                    return true;
                }
                Entry::parse(bytes).map_or(true, |entry| entry.origin().fact == fact)
            })
            .await;
            match result {
                Ok(store::Publication::Written) => return Ok(()),
                Ok(store::Publication::Recheck(bytes)) => {
                    if let Ok(entry) = Entry::validated(&bytes, problem.0, id, problem.1, None) {
                        previous = Some(entry.origin());
                    }
                    inspected = Some(bytes);
                }
                Err(e) if e == store::QUARANTINED => return Err(Inconsistent(e)),
                Err(e) => return Err(Skipped(e)),
            }
        }
        Err(Inconsistent(
            "cache entry changed repeatedly during reconciliation".into(),
        ))
    }
}
