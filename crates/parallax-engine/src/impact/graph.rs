//! Named dependencies survive reorderings that change compiler-local node indices.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::Serialize;
use serde_json::Value;

use crate::{
    ir::{Expr, Model, Specification},
    verify::Report,
};

/// A fact records its full expression and direct edges. The two graphs let a
/// reviewer inspect both versions of any change without decoding SMT symbols.
#[derive(Debug, Serialize, PartialEq)]
pub struct Fact {
    pub expression: Value,
    pub reads: Vec<String>,
}

#[derive(Debug, Default, Serialize)]
#[serde(transparent)]
pub struct Graph(BTreeMap<String, Fact>);

#[derive(Debug, Serialize)]
pub struct Dependencies {
    pub feasibility: Vec<String>,
    pub violation: Vec<String>,
}

impl Graph {
    pub(super) fn build(
        report: &Report,
        spec: &[u8],
        model: &[u8],
    ) -> Result<Option<Self>, String> {
        // Only analyze the exact files that passed whole-program verification
        // preflight. Even an unreachable broken binding invalidates a prediction.
        if report.diagnostic.is_some() || report.solver_version.is_none() {
            return Ok(None);
        }
        let spec: Specification = serde_json::from_slice(spec).map_err(|e| e.to_string())?;
        let model: Model = serde_json::from_slice(model).map_err(|e| e.to_string())?;
        Self::validated(&spec, &model).map(Some)
    }

    pub(crate) fn relevant(&self, id: &str) -> Vec<(String, &Fact)> {
        self.dependencies(id)
            .violation
            .into_iter()
            .map(|name| {
                let fact = &self.0[&name];
                (name, fact)
            })
            .collect()
    }

    pub(crate) fn validated(spec: &Specification, model: &Model) -> Result<Self, String> {
        let mut graph = Self::default();
        let mut names = BTreeMap::new();
        for field in &spec.inputs {
            let name = format!("input.{}", field.name);
            names.insert(field.name.as_str(), name.clone());
            graph.0.insert(
                name,
                Fact {
                    expression: serde_json::to_value(field.ty).map_err(|e| e.to_string())?,
                    reads: Vec::new(),
                },
            );
        }

        // Mirror the compiler's two namespaces. A helper and a reference
        // definition may have the same spelling but different meanings.
        let mut implementation = names.clone();
        for binding in &model.bindings {
            let name = format!("model.{}", binding.name);
            graph.insert(&implementation, &name, &binding.value)?;
            implementation.insert(&binding.name, name);
        }
        for binding in &spec.definitions {
            let name = format!("definition.{}", binding.name);
            graph.insert(&names, &name, &binding.value)?;
            names.insert(&binding.name, name);
        }
        for req in &spec.requirements {
            graph.insert(&names, &format!("requirement.{}.when", req.id), &req.when)?;
        }
        for field in &spec.outputs {
            names.insert(&field.name, format!("model.{}", field.name));
        }
        for req in &spec.requirements {
            graph.insert(
                &names,
                &format!("requirement.{}.assert", req.id),
                &req.assert,
            )?;
        }
        Ok(graph)
    }

    fn insert(
        &mut self,
        names: &BTreeMap<&str, String>,
        name: &str,
        expr: &Expr,
    ) -> Result<(), String> {
        let mut refs = BTreeSet::new();
        references(expr, &mut refs);
        let reads = refs
            .into_iter()
            .map(|r| {
                names
                    .get(r)
                    .cloned()
                    .ok_or_else(|| format!("unresolved dependency '{r}'"))
            })
            .collect::<Result<_, _>>()?;
        let fact = Fact {
            expression: serde_json::to_value(expr).map_err(|e| e.to_string())?,
            reads,
        };
        self.0.insert(name.to_owned(), fact);
        Ok(())
    }

    pub(super) fn dependencies(&self, id: &str) -> Dependencies {
        let guard = format!("requirement.{id}.when");
        let assertion = format!("requirement.{id}.assert");
        let feasibility = self
            .walk(&[&guard])
            .into_keys()
            .map(str::to_owned)
            .collect();
        let violation = self
            .walk(&[&guard, &assertion])
            .into_keys()
            .map(str::to_owned)
            .collect();
        Dependencies {
            feasibility,
            violation,
        }
    }

    // Traverse each named fact once. A diamond-shaped graph may have
    // exponentially many paths, so keep one shortest explanation per node.
    fn walk<'a>(&'a self, roots: &[&'a str]) -> BTreeMap<&'a str, Option<&'a str>> {
        let mut parents = BTreeMap::new();
        let mut queue: VecDeque<_> = roots.iter().map(|&name| (name, None)).collect();
        while let Some((name, parent)) = queue.pop_front() {
            if parents.contains_key(name) {
                continue;
            }
            parents.insert(name, parent);
            queue.extend(self.0[name].reads.iter().map(|r| (r.as_str(), Some(name))));
        }
        parents
    }

    pub(super) fn first_change(&self, old: &Graph, id: &str) -> Option<Vec<String>> {
        let guard = format!("requirement.{id}.when");
        let assertion = format!("requirement.{id}.assert");
        let parents = self.walk(&[&guard, &assertion]);
        let mut shortest: Option<Vec<String>> = None;
        for &name in parents.keys() {
            // Removing an edge changes the parent fact, so traversal of the
            // new graph also catches dependencies dropped from the old one.
            if old.0.get(name) == self.0.get(name) {
                continue;
            }
            let mut path = vec![name.to_owned()];
            let mut node = name;
            while let Some(parent) = parents[node] {
                if shortest.as_ref().is_some_and(|p| p.len() <= path.len()) {
                    break;
                }
                node = parent;
                path.push(node.to_owned());
            }
            if shortest.as_ref().is_none_or(|p| path.len() < p.len()) {
                path.reverse();
                shortest = Some(path);
            }
        }
        shortest
    }
}

fn references<'a>(expr: &'a Expr, out: &mut BTreeSet<&'a str>) {
    use Expr::*;
    match expr {
        Ref(name) => {
            out.insert(name);
        }
        U64(_) | Bool(_) => {}
        Wide(x) | Narrow(x) | Defined(x) | Not(x) | Mul(x, _) | Div(x, _) => references(x, out),
        Add(a, b) | Sub(a, b) | And(a, b) | Or(a, b) | Eq(a, b) | Le(a, b) | Lt(a, b) => {
            references(a, out);
            references(b, out);
        }
        // The selected branch can vary with input. Both must remain in scope.
        If(c, a, b) => {
            references(c, out);
            references(a, out);
            references(b, out);
        }
    }
}
