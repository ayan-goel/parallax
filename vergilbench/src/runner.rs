//! VergilBench runner — Phase 3 deliverable.
//!
//! Walks `vergilbench/contracts/<name>/`, runs the Vergil pipeline (Phase 1
//! deterministic path by default) against each contract's `properties.yaml`,
//! and writes the aggregate result to `vergilbench/results/<timestamp>.json`.
//!
//! Per `tasks/plan.md` Slice 11:
//!   - per-property budget: $0.50 (intent path; Phase 4)
//!   - aggregate budget: $200 (intent path; Phase 4)
//!   - results go to `vergilbench/results/<timestamp>.json`
//!   - scoreboard written to `benchmarks/results/README.md`
//!
//! The Phase 3 seed corpus uses the Phase 1 deterministic path (zero LLM
//! cost) since the corpus contracts are the existing examples/ references
//! with hand-written `check_` functions. Phase 4 will switch to the intent
//! path once the corpus grows to 100 contracts.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use clap::Parser;
use serde::{Deserialize, Serialize};

#[derive(Parser, Debug)]
#[command(
    name = "vergilbench",
    about = "Run the Vergil verifier against the bench corpus",
    long_about = None,
)]
struct Cli {
    /// Path to the VergilBench root (contains contracts/, expected/, results/).
    #[arg(long, default_value = "vergilbench")]
    corpus: PathBuf,
    /// Maximum number of contracts to run (for smoke tests). When None,
    /// runs every contract in `<corpus>/contracts/`. Mutually exclusive
    /// with --contracts.
    #[arg(long)]
    max: Option<usize>,
    /// Run only the named contracts (comma-separated). Names must
    /// match directory names under `<corpus>/contracts/`. Phase 7
    /// Gate 3 uses this to curate a representative subset
    /// (e.g. oz-base64,erc20,erc721,vault-4626,lending) for cost
    /// calibration before the full sweep.
    #[arg(long, value_delimiter = ',', num_args = 0..)]
    contracts: Vec<String>,
    /// Path to the `vergil` binary. Defaults to `./target/release/vergil`.
    #[arg(long, default_value = "./target/release/vergil")]
    vergil: PathBuf,
    /// Print verbose per-contract output to stderr.
    #[arg(long, default_value_t = false)]
    verbose: bool,
    /// Run the LLM-driven intent (CEGIS) path instead of the $0 deterministic
    /// path. Each contract's `intent:` field from properties.yaml drives a
    /// `vergil verify --intent` run. Phase 4 Slice A9.
    #[arg(long, default_value_t = false)]
    intent: bool,
    /// Run V1.5 zero-config mode: the multi-oracle stack (catalog + tests +
    /// natspec + structural) per `vergil verify <c> --mode zero-config --yes`.
    /// Mutually exclusive with --intent. Used by Phase 7's sweep.
    #[arg(long, default_value_t = false)]
    zero_config: bool,
    /// After a --zero-config sweep, score each contract's proposed intents
    /// against the hand-written intent in properties.yaml. Emits
    /// `intent-quality.json` + `intent-quality-summary.md` next to the
    /// timestamped sweep result. Zero additional LLM cost.
    #[arg(long, default_value_t = false)]
    intent_quality: bool,
    /// Aggregate USD budget for the LLM-spending sweep (intent or
    /// zero-config). The sweep aborts gracefully (recording the contracts
    /// covered) once cumulative cost reaches this. Default $200 — well
    /// above Phase 7's projected $60-180 with headroom for outliers.
    #[arg(long, default_value_t = 200.0)]
    aggregate_budget: f64,
    /// Per-contract USD ceiling forwarded to `vergil verify --cost-budget`.
    #[arg(long, default_value_t = 2.5)]
    per_contract_budget: f64,
    /// Per-contract wall-clock cap in seconds. Halmos can hang on a
    /// pathological contract; the timeout kills the subprocess and the
    /// sweep continues to the next contract. The timed-out contract
    /// records exit_code=-2, verified=0, cost=0.
    #[arg(long, default_value_t = 600)]
    per_contract_timeout: u64,
    /// Resume a previous --zero-config sweep: skip contracts that
    /// already have a per-contract result file under
    /// `<corpus>/results/v1.5-sweep/per-contract/`. Final aggregate
    /// includes both resumed + newly-run contracts.
    #[arg(long, default_value_t = false)]
    resume_sweep: bool,
    /// Delete the v1.5-sweep per-contract checkpoint dir before
    /// starting. Mutually exclusive with --resume-sweep.
    #[arg(long, default_value_t = false)]
    clean_sweep: bool,
    /// Synthesis fan-out forwarded to `vergil verify --samples` in intent mode.
    /// Higher gives the critic more candidates (more verification yield) at
    /// higher cost; the kill-criterion sweep uses 16.
    #[arg(long, default_value_t = 8)]
    samples: usize,
    /// Minimum per-axis critique score forwarded to
    /// `vergil verify --min-critique-axis` in intent mode. Defaults to the
    /// kill-criterion's 0.4 (the CLI interactive default is 0.5).
    #[arg(long, default_value_t = 0.4)]
    min_critique_axis: f32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct ContractResult {
    contract: String,
    verified: u32,
    total: u32,
    wall_clock_ms: u64,
    exit_code: i32,
    /// USD cost of this contract's run (0.0 on the deterministic path).
    #[serde(default)]
    cost_usd: f64,
}

#[derive(Debug, Serialize)]
struct AggregateResult {
    started_at: String,
    finished_at: String,
    per_contract: Vec<ContractResult>,
    /// Sum of verified across all contracts.
    verified_total: u32,
    /// Sum of properties across all contracts.
    property_total: u32,
    /// Overall pass rate.
    pass_rate: f64,
    total_wall_clock_ms: u64,
    aborted_on_budget: bool,
    /// "deterministic" ($0 template-match) or "intent" (LLM CEGIS sweep).
    mode: String,
    /// Aggregate USD cost across all contracts (0.0 on the deterministic path).
    total_cost_usd: f64,
    /// Set when the sweep halted early on a provider credit/quota error.
    halted_on_credit_error: bool,
}

fn main() {
    let args = Cli::parse();
    if let Err(e) = run(&args) {
        // Phase 7 Gate 0 / A3: distinguish missing-toolchain from
        // sweep-runtime errors so CI can react to setup vs run failures.
        let exit_code = if let Some(rest) = e.strip_prefix("TOOLCHAIN: ") {
            eprintln!("vergilbench: {rest}");
            2
        } else {
            eprintln!("vergilbench: {e}");
            1
        };
        std::process::exit(exit_code);
    }
}

fn run(args: &Cli) -> Result<(), String> {
    if args.intent && args.zero_config {
        return Err("--intent and --zero-config are mutually exclusive".to_string());
    }
    if args.intent_quality && !args.zero_config {
        return Err(
            "--intent-quality requires --zero-config (overlay reads the multi-oracle stack's confirm/state.json)"
                .to_string(),
        );
    }
    if args.resume_sweep && args.clean_sweep {
        return Err("--resume-sweep and --clean-sweep are mutually exclusive".to_string());
    }

    // Phase 7 Gate 0 / A3: foundry + halmos + solc pre-flight check.
    // Better to fail with a clear "install X" message before any LLM
    // tokens are spent than to crash mid-sweep at Stage 3.
    // Gated to --zero-config since the intent + deterministic paths
    // have their own toolchain handling.
    if args.zero_config {
        check_toolchain().map_err(|e| {
            // Distinguish missing-toolchain (exit 2) from sweep-runtime
            // failures (exit 1) by sending a sentinel into the caller's
            // process exit logic. main() maps the "TOOLCHAIN:" prefix to
            // exit-code 2.
            format!("TOOLCHAIN: {e}")
        })?;
    }

    let contracts_dir = args.corpus.join("contracts");
    if !contracts_dir.is_dir() {
        return Err(format!(
            "no contracts directory at {}",
            contracts_dir.display()
        ));
    }

    let mut entries: Vec<PathBuf> = std::fs::read_dir(&contracts_dir)
        .map_err(|e| format!("read {}: {e}", contracts_dir.display()))?
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.path())
        .collect();
    entries.sort();

    // Phase 7 C1: --contracts filters to a specific named subset.
    // Mutually exclusive with --max (would be confusing combined).
    if !args.contracts.is_empty() {
        if args.max.is_some() {
            return Err("--contracts and --max are mutually exclusive".to_string());
        }
        let wanted: std::collections::HashSet<&str> =
            args.contracts.iter().map(String::as_str).collect();
        entries.retain(|p| {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            wanted.contains(name)
        });
        // Surface contracts that were requested but missing from the corpus.
        let found: std::collections::HashSet<String> = entries
            .iter()
            .filter_map(|p| p.file_name().and_then(|s| s.to_str()).map(String::from))
            .collect();
        for name in &args.contracts {
            if !found.contains(name) {
                eprintln!(
                    "[vergilbench] WARN --contracts: '{name}' not found under {}/contracts/",
                    args.corpus.display()
                );
            }
        }
    } else if let Some(max) = args.max {
        entries.truncate(max);
    }

    if entries.is_empty() {
        return Err("no contracts found in corpus".to_string());
    }

    eprintln!(
        "[vergilbench] running {} contracts from {}",
        entries.len(),
        contracts_dir.display()
    );

    if !args.vergil.is_file() {
        return Err(format!(
            "vergil binary not found at {} — build with `cargo build --release --bin vergil`",
            args.vergil.display()
        ));
    }

    // Phase 7 A5: per-contract checkpoint dir. Each completed contract
    // writes its result here BEFORE moving on, so --resume-sweep can
    // pick up after a crash without re-spending LLM tokens.
    let checkpoint_dir = args.corpus.join("results/v1.5-sweep/per-contract");
    if args.clean_sweep && checkpoint_dir.is_dir() {
        std::fs::remove_dir_all(&checkpoint_dir)
            .map_err(|e| format!("clean-sweep: rm {}: {e}", checkpoint_dir.display()))?;
    }
    std::fs::create_dir_all(&checkpoint_dir)
        .map_err(|e| format!("mkdir {}: {e}", checkpoint_dir.display()))?;

    // Resume: load existing per-contract results + filter the entries
    // list to skip them. The resumed results join the freshly-run ones
    // in the final aggregate.
    let mut per_contract: Vec<ContractResult> = Vec::new();
    let mut resumed_names: std::collections::HashSet<String> = std::collections::HashSet::new();
    if args.resume_sweep {
        for entry in std::fs::read_dir(&checkpoint_dir)
            .map_err(|e| format!("read {}: {e}", checkpoint_dir.display()))?
            .flatten()
        {
            let p = entry.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            let body = match std::fs::read_to_string(&p) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("[vergilbench] resume: skip {}: {e}", p.display());
                    continue;
                }
            };
            match serde_json::from_str::<ContractResult>(&body) {
                Ok(cr) => {
                    resumed_names.insert(cr.contract.clone());
                    per_contract.push(cr);
                }
                Err(e) => {
                    eprintln!("[vergilbench] resume: skip malformed {}: {e}", p.display());
                }
            }
        }
        let before = entries.len();
        entries.retain(|p| {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            !resumed_names.contains(name)
        });
        eprintln!(
            "[vergilbench] resume: loaded {} previous results; {} contracts left to run",
            resumed_names.len(),
            entries.len(),
        );
        if entries.is_empty() && before > 0 {
            eprintln!("[vergilbench] resume: nothing to do — all contracts already complete");
        }
    }

    let started = chrono::Utc::now();
    let started_instant = Instant::now();
    let mut total_cost: f64 = per_contract.iter().map(|c| c.cost_usd).sum();
    let mut aborted_on_budget = false;
    let mut halted_on_credit_error = false;

    for path in &entries {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("<unknown>")
            .to_string();

        // Aggregate-budget gate (intent + zero-config modes): refuse to
        // start a run that could push cumulative cost past the ceiling.
        // Phase 7 A4: extended from intent-only to also cover zero-config
        // so the SPEC §11.7 $200 cap (default) is hard-enforced. The
        // gate uses per_contract_budget as the projected worst-case for
        // intent mode; for zero-config we don't have a hard per-contract
        // ceiling, so we use a heuristic average ($3) instead — refines
        // after Gate 3 calibration data lands.
        let projected_per_contract = if args.intent {
            args.per_contract_budget
        } else {
            3.0
        };
        let llm_mode = args.intent || args.zero_config;
        if llm_mode && total_cost + projected_per_contract > args.aggregate_budget {
            eprintln!(
                "[vergilbench] aggregate budget ${:.2} reached (spent ${:.2}); stopping after {} contracts",
                args.aggregate_budget,
                total_cost,
                per_contract.len()
            );
            aborted_on_budget = true;
            break;
        }

        eprintln!("[vergilbench] >>> {name}");
        let prop_count = count_properties(path).unwrap_or(0);

        let mut cmd = Command::new(&args.vergil);
        cmd.arg("verify").arg(path);
        if args.intent {
            match read_intent(path) {
                Some(intent) => {
                    cmd.arg("--intent")
                        .arg(intent)
                        .arg("--cost-budget")
                        .arg(format!("{}", args.per_contract_budget))
                        .arg("--samples")
                        .arg(format!("{}", args.samples))
                        .arg("--min-critique-axis")
                        .arg(format!("{}", args.min_critique_axis));
                }
                None => {
                    eprintln!("[vergilbench]     SKIP {name}: no `intent:` in properties.yaml");
                    per_contract.push(ContractResult {
                        contract: name,
                        verified: 0,
                        total: prop_count,
                        wall_clock_ms: 0,
                        exit_code: -1,
                        cost_usd: 0.0,
                    });
                    continue;
                }
            }
        } else if args.zero_config {
            // V1.5 multi-oracle stack with Stage-2 auto-confirm so the sweep
            // is non-interactive. The unified runner writes the proposed
            // intents to <path>/vergil-out/confirm/state.json — that's the
            // input the intent-quality overlay reads post-sweep.
            cmd.arg("--mode").arg("zero-config").arg("--yes");
        }

        let one_started = Instant::now();
        // Phase 7 A4: per-contract timeout so a hung Halmos doesn't
        // wedge the whole sweep. wait-timeout handles the kill on
        // expiry; we still need to drain stdout/stderr after the
        // wait, which means capturing pipes manually.
        let (output, timed_out) = match spawn_with_timeout(
            &mut cmd,
            std::time::Duration::from_secs(args.per_contract_timeout),
        ) {
            Ok(o) => o,
            Err(e) => return Err(format!("spawn vergil: {e}")),
        };
        let wall = one_started.elapsed().as_millis() as u64;
        let exit = if timed_out {
            -2
        } else {
            output.status.code().unwrap_or(-1)
        };
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if timed_out {
            eprintln!(
                "[vergilbench]     TIMEOUT {name} after {}s — skipping",
                args.per_contract_timeout
            );
        }

        // Credit-exhaustion halt: never grind against a dead provider.
        if args.intent && exit != 0 && looks_like_credit_error(&stderr) {
            eprintln!(
                "[vergilbench] HALT: provider credit/quota error on {name}; stopping the sweep.\nstderr tail:\n{}",
                stderr.lines().rev().take(3).collect::<Vec<_>>().join("\n")
            );
            halted_on_credit_error = true;
            break;
        }

        let (verified, cost) = if args.intent {
            (
                parse_intent_verified(&stdout).unwrap_or(0),
                parse_cost(&stdout).unwrap_or(0.0),
            )
        } else if args.zero_config {
            // Phase 7 Gate 0 / A2: the unified runner writes
            // `<contract>/vergil-out/proof.json` with `verified_properties`
            // (a list of proven properties) + `cost.usd_estimate` (the
            // sum of all Stage-1 oracle + critique LLM spend). That's
            // the structured source of truth — read it first.
            //
            // Fall back to stdout parsing if proof.json is missing (e.g.
            // the run aborted before writing it) so the bench still
            // records something sensible.
            if let Some((v, c)) = read_proof_json(path) {
                (v, c)
            } else {
                (
                    parse_verified_count(&stdout).unwrap_or(0),
                    parse_cost(&stdout).unwrap_or(0.0),
                )
            }
        } else {
            // The `Summary: N verified, ...` line of the deterministic path.
            (parse_verified_count(&stdout).unwrap_or(0), 0.0)
        };
        total_cost += cost;

        eprintln!(
            "[vergilbench]     verified {verified}/{prop_count} exit={exit} wall={wall}ms cost=${cost:.4} (cum ${total_cost:.2})"
        );
        if args.verbose {
            eprintln!("--- stdout ---\n{stdout}");
        }
        let result = ContractResult {
            contract: name.clone(),
            verified,
            total: prop_count,
            wall_clock_ms: wall,
            exit_code: exit,
            cost_usd: cost,
        };
        // Phase 7 A5: persist the per-contract result BEFORE moving on,
        // so a crash mid-sweep loses at most the in-progress contract.
        // --resume-sweep reads these on next start to skip done work.
        if args.zero_config {
            let cp_path = checkpoint_dir.join(format!("{name}.json"));
            match serde_json::to_string_pretty(&result) {
                Ok(body) => {
                    if let Err(e) = std::fs::write(&cp_path, body) {
                        eprintln!(
                            "[vergilbench]     checkpoint write failed ({}): {e}",
                            cp_path.display()
                        );
                    }
                }
                Err(e) => eprintln!("[vergilbench]     checkpoint serialize failed: {e}"),
            }
        }
        per_contract.push(result);
    }

    let finished = chrono::Utc::now();
    let verified_total: u32 = per_contract.iter().map(|c| c.verified).sum();
    let property_total: u32 = per_contract.iter().map(|c| c.total).sum();
    // Cap per-contract verified at its property count so the intent path
    // (which can synthesize more candidates than ground-truth properties)
    // cannot push the aggregate pass-rate above 100%.
    let capped_verified: u32 = per_contract.iter().map(|c| c.verified.min(c.total)).sum();
    let pass_rate = if property_total == 0 {
        0.0
    } else {
        capped_verified as f64 / property_total as f64
    };
    let agg = AggregateResult {
        started_at: started.to_rfc3339(),
        finished_at: finished.to_rfc3339(),
        per_contract,
        verified_total,
        property_total,
        pass_rate,
        total_wall_clock_ms: started_instant.elapsed().as_millis() as u64,
        aborted_on_budget,
        mode: if args.intent {
            "intent".to_string()
        } else if args.zero_config {
            "zero-config".to_string()
        } else {
            "deterministic".to_string()
        },
        total_cost_usd: total_cost,
        halted_on_credit_error,
    };

    let results_dir = args.corpus.join("results");
    std::fs::create_dir_all(&results_dir).map_err(|e| format!("mkdir results: {e}"))?;
    let ts = started.format("%Y-%m-%dT%H-%M-%S-%6f%z").to_string();
    let out = results_dir.join(format!("{ts}.json"));
    let body = serde_json::to_string_pretty(&agg).map_err(|e| format!("serialize: {e}"))?;
    std::fs::write(&out, body).map_err(|e| format!("write {}: {e}", out.display()))?;
    eprintln!("[vergilbench] wrote {}", out.display());

    // Write scoreboard (Phase 3 SPEC §11.3 step 11): writes locally, no git push.
    write_scoreboard(&agg, args)?;

    eprintln!(
        "[vergilbench] DONE  verified {verified_total}/{property_total}  pass_rate={:.1}%  wall={total_ms}ms",
        pass_rate * 100.0,
        total_ms = agg.total_wall_clock_ms
    );

    if args.intent_quality {
        if let Err(e) = vergilbench::intent_quality::run_overlay(&args.corpus, &entries, &out) {
            eprintln!("[vergilbench] intent-quality overlay failed: {e}");
        }
    }

    Ok(())
}

/// Verify the toolchain Phase 7's zero-config sweep depends on. Each
/// tool's `--version` is invoked; missing-binary or non-zero-exit
/// errors are reported with the install command the user needs.
///
/// Returns `Ok(())` if every tool responds. Returns `Err(msg)` listing
/// every missing tool so the user fixes the whole environment at once
/// rather than re-running for each gap.
fn check_toolchain() -> Result<(), String> {
    let tools = [
        (
            "forge",
            "https://book.getfoundry.sh/getting-started/installation",
        ),
        ("halmos", "https://github.com/a16z/halmos#installation"),
        (
            "solc",
            "https://docs.soliditylang.org/en/latest/installing-solidity.html",
        ),
    ];
    let missing: Vec<String> = tools
        .iter()
        .filter_map(|(name, hint)| check_one_tool(name, hint))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Phase 7 zero-config sweep requires foundry + halmos + solc. Missing or unusable:\n{}",
            missing.join("\n")
        ))
    }
}

/// Spawn `cmd`, drain stdout/stderr, and wait with a wall-clock cap.
/// Returns `(output, timed_out)`. If `timed_out` is true, the child
/// was killed; `output.status` reflects the kill signal and stdout
/// contains whatever was emitted before the wall hit.
///
/// Phase 7 A4: bench needs this so a Halmos hang on one contract
/// doesn't wedge the whole sweep. Implemented over `wait_timeout` rather
/// than tokio because the bench runner is synchronous.
fn spawn_with_timeout(
    cmd: &mut Command,
    wall: std::time::Duration,
) -> std::io::Result<(std::process::Output, bool)> {
    use std::io::Read;
    use std::process::Stdio;
    use wait_timeout::ChildExt;

    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let status_opt = child.wait_timeout(wall)?;
    let (status, timed_out) = match status_opt {
        Some(s) => (s, false),
        None => {
            // Past wall — kill + reap so we don't leak the child.
            let _ = child.kill();
            let s = child.wait()?;
            (s, true)
        }
    };
    // Drain whatever output the child emitted.
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    if let Some(mut s) = child.stdout.take() {
        let _ = s.read_to_end(&mut stdout);
    }
    if let Some(mut s) = child.stderr.take() {
        let _ = s.read_to_end(&mut stderr);
    }
    let output = std::process::Output {
        status,
        stdout,
        stderr,
    };
    Ok((output, timed_out))
}

/// Per-tool version check. Returns `None` if the tool is present and
/// returns exit-0, `Some(error_message)` otherwise. Split out for
/// testability — unit tests call this with a known-missing binary name.
fn check_one_tool(name: &str, install_hint: &str) -> Option<String> {
    match Command::new(name).arg("--version").output() {
        Ok(out) if out.status.success() => None,
        Ok(out) => Some(format!(
            "  - {name}: exited {} ({})\n    install: {install_hint}",
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .next()
                .unwrap_or("")
        )),
        Err(e) => Some(format!("  - {name}: {e}\n    install: {install_hint}")),
    }
}

/// Read `<contract>/vergil-out/proof.json` and return
/// `(verified_count, cost_usd)`. Returns `None` if the file is missing
/// or unparseable — the caller falls back to stdout-line parsing.
///
/// Phase 7 Gate 0 / A2: structured artifact > grep on stdout. The
/// unified zero-config runner populates `verified_properties` (Vec) and
/// `cost.usd_estimate` (f64) reliably; the legacy intent + deterministic
/// paths still emit human-readable Summary/cost lines that the fallback
/// handles.
fn read_proof_json(contract_dir: &Path) -> Option<(u32, f64)> {
    let path = contract_dir.join("vergil-out").join("proof.json");
    let body = std::fs::read_to_string(&path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    let verified = u32::try_from(v.get("verified_properties")?.as_array()?.len()).ok()?;
    let cost_usd = v.get("cost")?.get("usd_estimate")?.as_f64()?;
    Some((verified, cost_usd))
}

fn count_properties(contract_dir: &Path) -> Option<u32> {
    let yaml = contract_dir.join("properties.yaml");
    let body = std::fs::read_to_string(&yaml).ok()?;
    // Crude count: each `  - name:` line at column 2 is one property.
    let n = body.lines().filter(|l| l.starts_with("  - name:")).count();
    Some(n as u32)
}

fn parse_verified_count(stdout: &str) -> Option<u32> {
    for line in stdout.lines() {
        let trimmed = line.trim();
        let stripped = strip_ansi(trimmed);
        if let Some(rest) = stripped.strip_prefix("Summary: ") {
            if let Some(num) = rest.split_whitespace().next() {
                return num.parse().ok();
            }
        }
    }
    None
}

/// Read the top-level `intent:` field from a contract's properties.yaml.
/// The intent drives the `vergil verify --intent` (CEGIS) path.
fn read_intent(contract_dir: &Path) -> Option<String> {
    let body = std::fs::read_to_string(contract_dir.join("properties.yaml")).ok()?;
    for line in body.lines() {
        if let Some(rest) = line.trim_start().strip_prefix("intent:") {
            let v = rest.trim();
            let v = v.strip_prefix('"').unwrap_or(v);
            let v = v.strip_suffix('"').unwrap_or(v);
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

/// Parse the `verified: N` line emitted by the intent (CEGIS) path. Distinct
/// from the deterministic path's `Summary: N verified` line.
fn parse_intent_verified(stdout: &str) -> Option<u32> {
    for line in stdout.lines() {
        let s = strip_ansi(line.trim());
        if let Some(rest) = s.strip_prefix("verified: ") {
            return rest.trim().parse().ok();
        }
    }
    None
}

/// Parse the `cost: $X.XXXX (...)` line emitted by the intent path.
fn parse_cost(stdout: &str) -> Option<f64> {
    for line in stdout.lines() {
        let s = strip_ansi(line.trim());
        if let Some(rest) = s.strip_prefix("cost: $") {
            let num: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            return num.parse().ok();
        }
    }
    None
}

/// Heuristic for provider credit/quota exhaustion in a failed run's stderr.
/// Per the project rule, the sweep HALTS rather than grinding against a dead
/// provider or silently switching providers.
fn looks_like_credit_error(stderr: &str) -> bool {
    let l = stderr.to_lowercase();
    [
        "insufficient",
        "quota",
        "payment_required",
        "payment required",
        "out of credit",
        "credit balance",
        "billing",
        "rate limit",
        "429",
    ]
    .iter()
    .any(|needle| l.contains(needle))
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        if chars.peek() != Some(&'[') {
            continue;
        }
        chars.next();
        for next in chars.by_ref() {
            if next.is_ascii_alphabetic() {
                break;
            }
        }
    }
    out
}

fn write_scoreboard(agg: &AggregateResult, args: &Cli) -> Result<(), String> {
    // Phase 7 A6: path migration — zero-config writes to the SPEC §11.7
    // `vergilbench/results/v1.5-sweep/README.md` location; intent +
    // deterministic continue to write the legacy
    // `benchmarks/results/README.md` for backward compat with V1.
    let sb_dir = if args.zero_config {
        args.corpus.join("results/v1.5-sweep")
    } else {
        std::path::PathBuf::from("benchmarks/results")
    };
    std::fs::create_dir_all(&sb_dir).map_err(|e| format!("mkdir scoreboard: {e}"))?;

    let mut md = String::new();
    md.push_str("# VergilBench scoreboard\n\n");
    md.push_str(&format!(
        "Last run: **{}** — mode **{}** — verified **{}/{}** ({:.1}%) in {:.2}s — cost **${:.2}**\n\n",
        agg.finished_at,
        agg.mode,
        agg.verified_total,
        agg.property_total,
        agg.pass_rate * 100.0,
        agg.total_wall_clock_ms as f64 / 1000.0,
        agg.total_cost_usd,
    ));
    if agg.aborted_on_budget {
        md.push_str("> ⚠️ Sweep aborted on aggregate budget — coverage is partial.\n\n");
    }
    if agg.halted_on_credit_error {
        md.push_str(
            "> ⛔ Sweep HALTED on a provider credit/quota error — coverage is partial.\n\n",
        );
    }

    // Phase 7 A6: per-source attribution summary for zero-config mode.
    // Read each contract's proof.json (when present) and sum
    // verified_properties[].source to show which Stage-1 oracle drove
    // the most verifications — the V1.5 thesis evidence.
    if args.zero_config {
        let mut per_source: std::collections::BTreeMap<String, u32> =
            std::collections::BTreeMap::new();
        for c in &agg.per_contract {
            let proof_path = args
                .corpus
                .join("contracts")
                .join(&c.contract)
                .join("vergil-out/proof.json");
            let Ok(body) = std::fs::read_to_string(&proof_path) else {
                continue;
            };
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) else {
                continue;
            };
            let Some(props) = v.get("verified_properties").and_then(|x| x.as_array()) else {
                continue;
            };
            for p in props {
                let source = p
                    .get("source")
                    .and_then(|x| x.as_str())
                    .unwrap_or("unknown");
                *per_source.entry(source.to_string()).or_insert(0) += 1;
            }
        }
        if !per_source.is_empty() {
            md.push_str("## Per-source verification attribution\n\n");
            md.push_str("Which Stage-1 oracle drove each verified property.\n\n");
            md.push_str("| Source | Verified |\n|---|---|\n");
            for (src, count) in &per_source {
                md.push_str(&format!("| `{src}` | {count} |\n"));
            }
            md.push('\n');
        }

        let n = agg.per_contract.len() as f64;
        if n > 0.0 {
            let mean_cost = agg.total_cost_usd / n;
            let mean_wall = agg.total_wall_clock_ms as f64 / n / 1000.0;
            md.push_str(&format!(
                "## Per-contract averages\n\nMean cost: **${mean_cost:.4}** — mean wall clock: **{mean_wall:.1}s**\n\n"
            ));
        }
    }

    md.push_str("## Per-contract results\n\n");
    md.push_str("| Contract | Verified | Total | Wall clock | Cost | Exit |\n");
    md.push_str("|---|---|---|---|---|---|\n");
    for c in &agg.per_contract {
        md.push_str(&format!(
            "| `{}` | {} | {} | {} ms | ${:.4} | {} |\n",
            c.contract, c.verified, c.total, c.wall_clock_ms, c.cost_usd, c.exit_code,
        ));
    }
    let out = sb_dir.join("README.md");
    std::fs::write(&out, md).map_err(|e| format!("write {}: {e}", out.display()))?;
    eprintln!("[vergilbench] wrote scoreboard {}", out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_ansi_removes_color_codes() {
        let input = "\x1b[32m[PASS]\x1b[0m foo";
        assert_eq!(strip_ansi(input), "[PASS] foo");
    }

    #[test]
    fn parse_verified_count_handles_summary_line() {
        let stdout = "\n  ✓ p1 — verified\n\nSummary: \x1b[32m4 verified\x1b[0m, 0 counterexample, 0 unknown, 0 error\n";
        assert_eq!(parse_verified_count(stdout), Some(4));
    }

    #[test]
    fn parse_verified_count_returns_none_for_no_summary() {
        assert_eq!(parse_verified_count("no summary here"), None);
    }

    #[test]
    fn parse_intent_verified_reads_verified_line() {
        let out = "intent: foo\niterations: 2\nsynthesized: 5 candidates\nverified: 3\n  ✓ check_x\ncost: $0.42 (1/2 tokens)\n";
        assert_eq!(parse_intent_verified(out), Some(3));
        assert_eq!(parse_intent_verified("synthesized: 5 candidates\n"), None);
    }

    #[test]
    fn parse_cost_reads_dollar_amount() {
        let out = "verified: 2\ncost: $1.2345 (100/200 tokens)\n";
        assert_eq!(parse_cost(out), Some(1.2345));
        assert_eq!(parse_cost("no cost here"), None);
    }

    #[test]
    fn parse_cost_handles_ansi_prefix() {
        let out = "\x1b[32mcost: $0.5000\x1b[0m (1/1 tokens)";
        assert_eq!(parse_cost(out), Some(0.5));
    }

    #[test]
    fn check_one_tool_reports_missing_binary_with_install_hint() {
        let r = check_one_tool(
            "definitely-not-a-real-binary-vergil-test-xyz",
            "https://example.invalid/install",
        );
        let msg = r.expect("missing binary must produce an error message");
        assert!(msg.contains("definitely-not-a-real-binary-vergil-test-xyz"));
        assert!(msg.contains("https://example.invalid/install"));
    }

    #[test]
    fn check_one_tool_returns_none_for_present_binary() {
        // `true` is the POSIX no-op; exists on every Unix dev box.
        // On Windows CI we'd use a different probe; gated below.
        #[cfg(unix)]
        {
            let r = check_one_tool("true", "https://example.invalid/install");
            assert!(r.is_none(), "expected `true` to be found, got {r:?}");
        }
    }

    #[test]
    #[cfg(unix)]
    fn spawn_with_timeout_kills_long_running_child() {
        let mut cmd = Command::new("sleep");
        cmd.arg("60");
        let started = Instant::now();
        let (out, timed_out) = spawn_with_timeout(&mut cmd, std::time::Duration::from_millis(200))
            .expect("spawn sleep");
        let elapsed = started.elapsed();
        assert!(timed_out, "sleep 60 should time out at 200ms");
        assert!(
            elapsed.as_secs() < 5,
            "wait should not run the full 60s (took {elapsed:?})"
        );
        // Killed processes don't have an exit code; status.code() returns None.
        assert!(
            out.status.code().is_none() || out.status.code() == Some(143),
            "expected SIGTERM-killed status, got {:?}",
            out.status
        );
    }

    #[test]
    #[cfg(unix)]
    fn spawn_with_timeout_returns_output_for_fast_child() {
        let mut cmd = Command::new("echo");
        cmd.arg("hello");
        let (out, timed_out) =
            spawn_with_timeout(&mut cmd, std::time::Duration::from_secs(5)).expect("spawn echo");
        assert!(!timed_out);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "hello");
    }

    #[test]
    fn credit_error_detection_flags_exhaustion_not_timeouts() {
        assert!(looks_like_credit_error(
            "Error: insufficient_quota for this key"
        ));
        assert!(looks_like_credit_error("provider returned HTTP 429"));
        assert!(looks_like_credit_error("payment required (402)"));
        assert!(looks_like_credit_error("Your credit balance is too low"));
        assert!(!looks_like_credit_error("halmos timed out after 120s"));
        assert!(!looks_like_credit_error(
            "intent run failed: synthesis produced no candidates"
        ));
    }
}
