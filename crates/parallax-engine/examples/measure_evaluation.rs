//! Local microbenchmark for interpreting the same input batch on two models.
//! Excludes query generation, Z3, compiler harnesses and process startup.
use parallax_engine::{
    eval::{evaluate, Evaluator},
    ir::{Binding, Expr, Field, Model, Requirement, Specification, Type},
};
use std::{collections::BTreeMap, hint::black_box, time::Instant};

fn field(name: &str) -> Field {
    Field {
        name: name.into(),
        ty: Type::U64,
    }
}

fn manifest(count: usize, terms: usize) -> Specification {
    let requirements = (0..count)
        .map(|i| {
            let mut assertion = Expr::Bool(true);
            for j in 0..terms {
                let threshold = Box::new(Expr::U64((i * terms + j) as u64));
                let check = Expr::Le(threshold, Box::new(Expr::Ref("new".into())));
                assertion = Expr::And(Box::new(assertion), Box::new(check));
            }
            Requirement {
                id: format!("ID-{i}"),
                description: "Synthetic observation".into(),
                revision: 1,
                approved: false,
                required: true,
                when: Expr::Le(
                    Box::new(Expr::Ref("x".into())),
                    Box::new(Expr::U64((i + 1) as u64)),
                ),
                assert: assertion,
            }
        })
        .collect();
    Specification {
        version: 1,
        scope: "Synthetic interpretation cost".into(),
        inputs: vec![field("x")],
        outputs: vec![field("old"), field("new")],
        definitions: vec![],
        requirements,
    }
}

fn model(limit: u64) -> Model {
    let input = || Expr::Ref("x".into());
    let bound = || Box::new(Expr::U64(limit));
    let capped = Expr::If(
        Box::new(Expr::Lt(bound(), Box::new(input()))),
        bound(),
        Box::new(input()),
    );
    Model {
        version: 1,
        bindings: vec![
            Binding {
                name: "old".into(),
                value: input(),
            },
            Binding {
                name: "new".into(),
                value: capped,
            },
        ],
    }
}

fn measure(count: usize, terms: usize, points: usize) {
    let spec = manifest(count, terms);
    let models = [model(3), model(4)];
    let args: Vec<_> = (0..points).map(|x| [x.to_string()]).collect();
    let named = |input: &[String; 1]| BTreeMap::from([("x".into(), input[0].clone())]);
    // Compare every field before timing. An identical count of successes
    // would not detect a swapped output or a changed guard.
    for m in &models {
        let evaluator = Evaluator::new(&spec, m).unwrap();
        for input in &args {
            assert_eq!(
                evaluate(&spec, m, &named(input)).unwrap(),
                evaluator.ordered(input).unwrap()
            );
        }
    }
    // Alternate order to distribute warm-up costs. Include preparation once
    // per model in each batch and use the median to limit scheduler noise.
    let mut samples = [[0u128; 12]; 2];
    for i in 0..12 {
        for mode in [i % 2, 1 - i % 2] {
            let start = Instant::now();
            for m in &models {
                if mode == 0 {
                    for input in &args {
                        black_box(evaluate(&spec, m, &named(input)).unwrap());
                    }
                } else {
                    let evaluator = Evaluator::new(&spec, m).unwrap();
                    for input in &args {
                        black_box(evaluator.ordered(input).unwrap());
                    }
                }
            }
            samples[mode][i] = start.elapsed().as_nanos();
        }
    }
    let [fresh, prepared] = samples.map(|mut row| {
        row.sort_unstable();
        (row[5] + row[6]) / 2
    });
    println!("{count} claims, {terms} terms, {points} inputs per model: fresh {fresh} ns, prepared {prepared} ns");
}

fn main() {
    for (n, terms, points) in [(5, 1, 8), (32, 4, 64), (128, 1, 256), (128, 6, 512)] {
        measure(n, terms, points);
    }
}
