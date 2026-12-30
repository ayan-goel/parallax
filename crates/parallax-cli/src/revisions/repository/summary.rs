//! Text is for humans. Only the JSON report is replayable evidence.
use super::{ci::literal, Value};

fn status(code: &Value) -> &'static str {
    match code.as_u64() {
        Some(0) => "PASS",
        Some(1) => "FAIL",
        Some(2) => "INCOMPLETE",
        _ => "ERROR",
    }
}

pub(super) fn print(doc: &Value) {
    let replay = doc["target"] == "repository_replay";
    let label = if replay {
        "Repository audit"
    } else {
        "Repository checks"
    };
    println!("{label}  {}  ·  diagnostic only", status(&doc["exit_code"]));
    if let Some(reason) = doc["diagnostic"].as_str() {
        println!("{}", literal(reason));
        return;
    }
    if replay {
        if !doc["saved_exit_code"].is_null() {
            println!("Saved comparison  {}", status(&doc["saved_exit_code"]));
        }
    } else {
        println!(
            "{} → {}  ·  {} changed files",
            doc["base"].as_str().unwrap(),
            doc["candidate"].as_str().unwrap(),
            doc["changed_files"]
        );
        for (key, label) in [
            ("changed_controls", "Review protected input"),
            ("uncovered_rust", "Uncovered Rust path"),
        ] {
            for path in doc[key].as_array().unwrap() {
                println!("{label}  {}", literal(path.as_str().unwrap()));
            }
        }
    }
    for row in doc["checks"].as_array().unwrap() {
        println!(
            "\n{}  {}",
            status(&row["exit_code"]),
            literal(row["id"].as_str().unwrap())
        );
        if let Some(msg) = row["diagnostic"]
            .as_str()
            .or_else(|| row["audit"]["diagnostic"].as_str())
        {
            println!("  {}", literal(msg));
        }
        if replay || row["report"].is_null() {
            continue;
        }
        let report = &row["report"];
        if report["target"] == "rust_graph_sources" {
            println!(
                "  Caller {}  wiring match {}  (inspected only)",
                literal(report["git"]["caller"]["path"].as_str().unwrap_or("?")),
                report["caller"]["matches"]
            );
            println!("  Modeled graph  {}", status(&report["graph"]["exit_code"]));
            if let Some(helpers) = report["helpers"].as_object() {
                for (id, entry) in helpers {
                    let check = &entry["check"];
                    println!(
                        "  {}  {}  {}",
                        literal(id),
                        status(&check["exit_code"]),
                        literal(report["git"]["helpers"][id]["path"].as_str().unwrap_or("?"))
                    );
                    if let Some(reason) = check["diagnostic"].as_str() {
                        println!("    {}", literal(reason));
                    }
                    for observation in check["observations"].as_array().into_iter().flatten() {
                        if observation["purpose"] == "violation" {
                            println!("    {}", literal(&observation.to_string()));
                        }
                    }
                }
            }
            continue;
        }
        println!(
            "  {}",
            literal(report["candidate"]["path"].as_str().unwrap())
        );
        let source = &report["comparison"];
        let fallible = source["target"] == "fallible_rust";
        let proof = if fallible {
            &source["verification"]
        } else {
            &source["report"]
        };
        if let Some(scope) = proof["scope"].as_str() {
            println!("  Scope  {}", literal(scope));
        }
        if let Some(msg) = source["diagnostic"]
            .as_str()
            .or_else(|| proof["diagnostic"].as_str())
        {
            println!("  {}", literal(msg));
        }
        // Model-only outcomes must stay visibly separate from failed or
        // unavailable compiled correspondence.
        let results = if fallible {
            &proof["results"]
        } else {
            &source["results"]
        };
        for (i, claim) in results.as_array().into_iter().flatten().enumerate() {
            let id = literal(claim["id"].as_str().unwrap_or("?"));
            let outcome = literal(claim["outcome"].as_str().unwrap_or("unknown"));
            let pending = if claim["approved"] == true {
                ""
            } else {
                " (unapproved)"
            };
            let kind = if fallible { "model " } else { "" };
            let role = if claim["required"] == true {
                "required"
            } else {
                "advisory"
            };
            let revision = &claim["revision"];
            let detail = &proof["results"][i];
            println!("  {id} r{revision}  {role}  {kind}{outcome}{pending}");
            if outcome != "proven" || !pending.is_empty() {
                if let Some(reason) = claim["reason"]
                    .as_str()
                    .or_else(|| detail["description"].as_str())
                {
                    println!("    {}", literal(reason));
                }
            }
            let witness = &detail["witness"];
            if !witness.is_null() {
                println!("    inputs  {}", literal(&witness["inputs"].to_string()));
                println!("    outputs {}", literal(&witness["outputs"].to_string()));
            }
        }
    }
}
