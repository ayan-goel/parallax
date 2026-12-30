//! Finite, deterministic simulation. No trace can authorize a release.
pub mod compare;
pub mod reduce;
pub mod search;

use serde::{
    de::{MapAccess, Visitor},
    Deserialize, Deserializer, Serialize,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use crate::{
    compile::compile,
    eval::{replay, Evaluation},
    ir::{Expr, Model, Program, Requirement, Specification, Type},
    system::System,
};

type Values = BTreeMap<String, String>;

#[derive(Debug, Serialize)]
pub struct Trace {
    pub version: u32,
    pub target: &'static str,
    pub release_authority: bool,
    pub system_revision: u32,
    pub system_approved: bool,
    pub spec_sha256: String,
    pub model_sha256: String,
    pub system_sha256: String,
    pub history_sha256: String,
    pub initial_state: Values,
    pub initial_invariant: Option<bool>,
    pub events_requested: usize,
    pub stopped_reason: Option<String>,
    pub steps: Vec<Step>,
    pub required_violations: usize,
    pub unresolved_required: usize,
}

#[derive(Debug, Serialize)]
pub struct Step {
    pub index: usize,
    pub evaluation: Evaluation,
    pub post_invariant: Option<bool>,
    pub violated: Vec<String>,
    pub unresolved: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct History {
    constants: Fields,
    events: Vec<Fields>,
}

struct Fields(Values);

impl<'de> Deserialize<'de> for Fields {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        // A map's default last-write-wins behavior would hide conflicting requests.
        struct Unique;
        impl<'de> Visitor<'de> for Unique {
            type Value = Fields;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object of distinct string fields")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Fields, A::Error> {
                let mut fields = Values::new();
                while let Some((key, value)) = map.next_entry()? {
                    if fields.insert(key, value).is_some() {
                        return Err(serde::de::Error::custom("duplicate history input"));
                    }
                }
                Ok(Fields(fields))
            }
        }
        d.deserialize_map(Unique)
    }
}

fn state(names: &[String], point: &Evaluation, phase: &str) -> Result<Values, String> {
    names
        .iter()
        .map(|name| {
            let field = format!("{phase}_{name}");
            let value = point
                .outputs
                .get(&field)
                .and_then(Option::as_ref)
                .ok_or_else(|| format!("undefined state output '{field}'"))?;
            Ok((name.clone(), value.clone()))
        })
        .collect()
}

fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

/// Constants are supplied once. Each event supplies exactly the event inputs.
/// Missing successor values halt replay and retain the failing step.
pub fn trace(
    spec_bytes: &[u8],
    model_bytes: &[u8],
    system_bytes: &[u8],
    history_bytes: &[u8],
) -> Result<Trace, String> {
    if history_bytes.len() > 1024 * 1024 {
        return Err("trace inputs may not exceed 1 MiB each".into());
    }
    let prepared = prepare(spec_bytes, model_bytes, system_bytes, || {
        serde_json::from_slice(history_bytes).map_err(|e| format!("invalid history: {e}"))
    })?;
    prepared.run(history_bytes, Vec::new(), 0..prepared.history.events.len())
}

// A preparation lives for one trace or search. Only indices into the fully
// validated event list are replayable. Each word starts from the same reset.
struct Prepared {
    history: History,
    spec: Specification,
    program: Program,
    predicate: Specification,
    checker: Program,
    state_names: Vec<String>,
    event_slots: Vec<usize>,
    initial_inputs: Vec<String>,
    initial_state: Values,
    initial_invariant: Option<bool>,
    system_revision: u32,
    system_approved: bool,
    spec_sha256: String,
    model_sha256: String,
    system_sha256: String,
}

fn check_observations(spec: &Specification, count: usize) -> Result<(), String> {
    let width = spec.inputs.len() + spec.outputs.len() + spec.requirements.len();
    if count > 256 || width.saturating_mul(count) > 32768 {
        return Err("trace exceeds 256 events or 32768 input/output/check observations".into());
    }
    Ok(())
}

fn prepare(
    spec_bytes: &[u8],
    model_bytes: &[u8],
    system_bytes: &[u8],
    load_history: impl FnOnce() -> Result<History, String>,
) -> Result<Prepared, String> {
    // Raw sizes limit parsing work. Observation count separately bounds
    // amplification from retaining a complete evaluation for every event.
    if [spec_bytes, model_bytes, system_bytes]
        .iter()
        .any(|b| b.len() > 1024 * 1024)
    {
        return Err("trace inputs may not exceed 1 MiB each".into());
    }
    let spec: Specification =
        serde_json::from_slice(spec_bytes).map_err(|e| format!("invalid specification: {e}"))?;
    let model: Model =
        serde_json::from_slice(model_bytes).map_err(|e| format!("invalid model: {e}"))?;
    let system: System =
        serde_json::from_slice(system_bytes).map_err(|e| format!("invalid system: {e}"))?;
    let history = load_history()?;
    check_observations(&spec, history.events.len())?;
    let program = compile(&spec, &model)?;
    system.validate(&spec)?;
    let events: BTreeSet<_> = system.events.iter().cloned().collect();
    let constants: BTreeSet<_> = spec
        .inputs
        .iter()
        .filter(|f| !events.contains(&f.name) && !system.state.contains(&f.name))
        .map(|f| f.name.clone())
        .collect();
    if !constants.iter().eq(history.constants.0.keys()) {
        return Err("history must supply exactly the constant inputs".into());
    }

    // No event has occurred at reset. Use canonical zero/false seeds only for
    // non-constant fields. No fabricated step is counted in the history.
    let mut inputs: Vec<_> = spec
        .inputs
        .iter()
        .map(|f| {
            history
                .constants
                .0
                .get(&f.name)
                .cloned()
                .unwrap_or_else(|| match f.ty {
                    Type::Bool => "false".into(),
                    _ => "0".into(),
                })
        })
        .collect();
    let reset = replay(&spec, &program, &inputs)?;
    let initial_state = state(&system.state, &reset, "initial")?;
    for (input, f) in inputs.iter_mut().zip(&spec.inputs) {
        *input = initial_state
            .get(&f.name)
            .unwrap_or(&reset.inputs[&f.name])
            .clone();
    }

    // Prevalidate every event, even if an earlier failure later stops execution.
    // The engine's own decoder enforces Boolean and integer widths.
    let event_slots: Vec<_> = spec
        .inputs
        .iter()
        .enumerate()
        .filter(|(_, f)| events.contains(&f.name))
        .map(|(i, _)| i)
        .collect();
    for (index, event) in history.events.iter().enumerate() {
        if !events.iter().eq(event.0.keys()) {
            return Err(format!(
                "event {} must supply exactly the event inputs",
                index + 1
            ));
        }
        let mut probe = inputs.clone();
        for &slot in &event_slots {
            probe[slot] = event.0[&spec.inputs[slot].name].clone();
        }
        replay(&spec, &program, &probe).map_err(|e| format!("event {}: {e}", index + 1))?;
    }

    // Compile the reviewed predicate as a guard. Its namespace excludes
    // candidate outputs and System validation excludes event-dependent terms.
    let mut predicate: Specification =
        serde_json::from_slice(spec_bytes).map_err(|e| e.to_string())?;
    predicate.requirements = vec![Requirement {
        id: "trace_invariant".into(),
        revision: system.revision,
        description: "State invariant".into(),
        required: true,
        approved: system.approved,
        when: system.invariant,
        assert: Expr::Bool(true),
    }];
    let checker = compile(&predicate, &model)?;
    let initial_invariant = invariant(&predicate, &checker, &inputs)?;
    Ok(Prepared {
        history,
        spec,
        program,
        predicate,
        checker,
        state_names: system.state,
        event_slots,
        initial_inputs: inputs,
        initial_state,
        initial_invariant,
        system_revision: system.revision,
        system_approved: system.approved,
        spec_sha256: digest(spec_bytes),
        model_sha256: digest(model_bytes),
        system_sha256: digest(system_bytes),
    })
}

fn invariant(
    predicate: &Specification,
    checker: &Program,
    args: &[String],
) -> Result<Option<bool>, String> {
    Ok(replay(predicate, checker, args)?.checks["trace_invariant"].when)
}

impl Prepared {
    fn set_state(&self, inputs: &mut [String], next: &Values) {
        for (slot, field) in self.spec.inputs.iter().enumerate() {
            if let Some(value) = next.get(&field.name) {
                inputs[slot].clone_from(value);
            }
        }
    }

    fn run(
        &self,
        history_bytes: &[u8],
        prefix: Vec<Step>,
        positions: impl ExactSizeIterator<Item = usize>,
    ) -> Result<Trace, String> {
        // Repetition can make a generated history larger than its alphabet.
        if history_bytes.len() > 1024 * 1024 {
            return Err("trace inputs may not exceed 1 MiB each".into());
        }
        let events_requested = prefix.len() + positions.len();
        check_observations(&self.spec, events_requested)?;
        let mut inputs = self.initial_inputs.clone();
        // Only a previously classified clean prefix is eligible. Restore just
        // the modeled state fields. Each event still supplies every event slot.
        if let Some(last) = prefix.last() {
            self.set_state(
                &mut inputs,
                &state(&self.state_names, &last.evaluation, "next")?,
            );
        }
        let mut result = Trace {
            version: 1,
            target: "finite_trace",
            release_authority: false,
            system_revision: self.system_revision,
            system_approved: self.system_approved,
            spec_sha256: self.spec_sha256.clone(),
            model_sha256: self.model_sha256.clone(),
            system_sha256: self.system_sha256.clone(),
            history_sha256: digest(history_bytes),
            initial_state: self.initial_state.clone(),
            initial_invariant: self.initial_invariant,
            events_requested,
            stopped_reason: None,
            required_violations: 0,
            unresolved_required: 0,
            steps: prefix,
        };
        for index in positions {
            let i = result.steps.len();
            let event = &self.history.events[index];
            for &slot in &self.event_slots {
                inputs[slot] = event.0[&self.spec.inputs[slot].name].clone();
            }
            let evaluation = replay(&self.spec, &self.program, &inputs)?;
            let mut step = Step {
                index: i + 1,
                evaluation,
                post_invariant: None,
                violated: vec![],
                unresolved: vec![],
            };
            for r in self.spec.requirements.iter().filter(|r| r.required) {
                let checked = &step.evaluation.checks[&r.id];
                match checked.when {
                    None => step.unresolved.push(r.id.clone()),
                    Some(true) if checked.assertion != Some(true) => {
                        step.violated.push(r.id.clone())
                    }
                    _ => {}
                }
            }
            result.required_violations += step.violated.len();
            result.unresolved_required += step.unresolved.len();
            // State is driven only by the previous successor. Never replace an
            // undefined successor with zero or let an event overwrite it.
            match state(&self.state_names, &step.evaluation, "next") {
                Ok(next) => {
                    self.set_state(&mut inputs, &next);
                    step.post_invariant = invariant(&self.predicate, &self.checker, &inputs)?;
                }
                Err(reason) => result.stopped_reason = Some(format!("event {}: {reason}", i + 1)),
            }
            result.steps.push(step);
            if result.stopped_reason.is_some() {
                break;
            }
        }
        Ok(result)
    }
}
