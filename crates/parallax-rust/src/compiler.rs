//! Compile and run a finite harness built from the accepted tokens and typed assignments.

use std::{
    env,
    fmt::Write,
    path::Path,
    process::{Output, Stdio},
    time::Duration,
};

use serde::Serialize;
use tokio::{fs, process::Command, time::timeout};

use crate::digest;

pub(crate) const FLAGS: &[&str] = &[
    "--edition=2021",
    "-C",
    "overflow-checks=yes",
    "-C",
    "opt-level=0",
    "--crate-name",
    "parallax_replay",
];

#[derive(Serialize, Debug)]
pub struct Build {
    pub version: String,
    pub flags: &'static [&'static str],
    pub harness_sha256: String,
}

// Preserve the public Build type and the existing wire format on paths
// that compile only a standalone harness.
#[derive(Serialize)]
pub(crate) struct ResultBuild {
    #[serde(flatten)]
    pub build: Build,
    #[serde(skip_serializing_if = "Option::is_none")]
    external: Option<External>,
}

#[derive(Serialize, Debug)]
struct External {
    name: &'static str,
    source_sha256: String,
    tokens_sha256: String,
    flags: &'static [&'static str],
    link: &'static str,
}

pub(crate) struct Unit {
    pub name: String,
    pub tokens: String,
}

fn build_source(base: &Unit, candidate: &Unit, samples: &[Vec<String>]) -> String {
    // INVARIANT: only complete allowlisted token streams from parse::translate
    // and canonical bool/u64 values from the interpreter reach this harness.
    let mut program = format!(
        "mod base {{ {} }}\nmod candidate {{ {} }}\nfn main() {{\n",
        base.tokens, candidate.tokens
    );
    for point in samples {
        let args = point.join(",");
        writeln!(
            program,
            "println!(\"{{}} {{}}\", base::{}({args}), candidate::{}({args}));",
            base.name, candidate.name
        )
        .unwrap();
    }
    program.push_str("}\n");
    program
}

fn tool(binary: &Path) -> Command {
    let mut cmd = Command::new(binary);
    // Keep the pinned toolchain and native linker usable without passing
    // credentials, Cargo wrappers or arbitrary compiler flags to the child.
    cmd.env_clear();
    for var in [
        "HOME",
        "PATH",
        "RUSTUP_HOME",
        "RUSTUP_TOOLCHAIN",
        "SDKROOT",
        "TMPDIR",
        "SystemRoot",
    ] {
        if let Some(value) = env::var_os(var) {
            cmd.env(var, value);
        }
    }
    cmd
}

async fn run(command: &mut Command, step: &str, secs: u64) -> Result<Output, String> {
    // A separate deadline protects the driver if a tool stalls. A tool failure
    // invalidates source confirmation even when the model verification passed.
    let result = timeout(
        Duration::from_secs(secs),
        command
            .kill_on_drop(true)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output(),
    )
    .await
    .map_err(|_| format!("{step} exceeded {secs}s"))?
    .map_err(|e| format!("{step}: {e}"))?;
    if !result.status.success() {
        return Err(format!("{step} failed ({})", result.status));
    }
    Ok(result)
}

pub(crate) async fn observe(
    base: &Unit,
    candidate: &Unit,
    samples: &[Vec<String>],
) -> Result<(Build, Vec<[u64; 2]>), String> {
    let program = build_source(base, candidate, samples);
    let (build, stdout) = execute(program).await?;
    let mut pairs = Vec::new();
    for line in stdout.lines() {
        let (a, b) = line.split_once(' ').ok_or("malformed compiled output")?;
        pairs.push([
            a.parse().map_err(|_| "invalid baseline")?,
            b.parse().map_err(|_| "invalid candidate")?,
        ]);
    }
    if pairs.len() != samples.len() {
        return Err("unexpected observation count".into());
    }
    Ok((build, pairs))
}

// Keep harness construction private to this module. Only fully consumed,
// allowlisted source tokens and normalized observations may reach rustc.
async fn execute(program: String) -> Result<(Build, String), String> {
    execute_bound(program, None)
        .await
        .map(|(record, stdout)| (record.build, stdout))
}

async fn execute_bound(
    program: String,
    contract: Option<&crate::fallible::Contract>,
) -> Result<(ResultBuild, String), String> {
    let directory = tempfile::tempdir().map_err(|e| e.to_string())?;
    let dir = directory.path();
    let source = dir.join("replay.rs");
    let binary = dir.join(format!("replay{}", env::consts::EXE_SUFFIX));
    fs::write(&source, &program)
        .await
        .map_err(|e| e.to_string())?;

    // Resolve rustup's toolchain in the caller's workspace before switching
    // to the empty build directory. Both probes and compilation use this rustc.
    let root = run(
        tool(Path::new("rustc")).args(["--print", "sysroot"]),
        "rustc sysroot",
        5,
    )
    .await?;
    let root = String::from_utf8(root.stdout).map_err(|_| "invalid sysroot response")?;
    let compiler = Path::new(root.trim())
        .join("bin")
        .join(format!("rustc{}", env::consts::EXE_SUFFIX));
    if !compiler.is_absolute() {
        return Err("invalid rustc path".into());
    }
    let version = run(
        tool(&compiler).arg("-Vv").current_dir(dir),
        "rustc version",
        5,
    )
    .await?;
    let version = String::from_utf8(version.stdout).map_err(|_| "invalid rustc version")?;
    if !version.starts_with("rustc ") {
        return Err("missing rustc version".into());
    }
    let mut compile = tool(&compiler);
    compile.current_dir(dir).args(FLAGS);
    let external = if let Some(contract) = contract {
        // No Cargo, search path, build script or caller-selected library.
        // Only the signature-only crate built here can satisfy this link.
        const LIB_FLAGS: &[&str] = &[
            "--edition=2021",
            "--crate-type=rlib",
            "--crate-name",
            "contract",
        ];
        const LINK: &str = "contract=libcontract.rlib";
        fs::write(dir.join("contract.rs"), contract.source())
            .await
            .map_err(|e| e.to_string())?;
        run(
            tool(&compiler).current_dir(dir).args(LIB_FLAGS).args([
                "contract.rs",
                "-o",
                "libcontract.rlib",
            ]),
            "trait compilation",
            30,
        )
        .await?;
        compile.args(["--extern", LINK]);
        Some(External {
            name: "contract",
            source_sha256: contract.sha256.clone(),
            tokens_sha256: digest(contract.source().as_bytes()),
            flags: LIB_FLAGS,
            link: LINK,
        })
    } else {
        None
    };
    let build = Build {
        version,
        flags: FLAGS,
        harness_sha256: digest(program.as_bytes()),
    };
    run(
        compile.arg(&source).arg("-o").arg(&binary),
        "rustc compilation",
        30,
    )
    .await?;

    // The generated executable receives only checked literals. It has neither
    // a shell nor input from the parent environment.
    let result = run(
        Command::new(binary).env_clear().current_dir(dir),
        "compiled replay",
        5,
    )
    .await?;
    let stdout = String::from_utf8(result.stdout).map_err(|_| "invalid compiled output")?;
    Ok((ResultBuild { build, external }, stdout))
}

pub(crate) async fn observe_helper(
    helper: &Unit,
    samples: &[Vec<String>],
) -> Result<(Build, Vec<u64>), String> {
    // Only the existing restricted parser supplies this unit. The graph never
    // supplies code and all argument literals come from typed interpretation.
    let mut program = format!("mod subject {{ {} }}\nfn main() {{\n", helper.tokens);
    for sample in samples {
        writeln!(
            program,
            "println!(\"{{}}\", subject::{}({}));",
            helper.name,
            sample.join(",")
        )
        .unwrap();
    }
    program.push_str("}\n");
    let (build, stdout) = execute(program).await?;
    let values = stdout
        .lines()
        .map(|line| {
            line.parse::<u64>()
                .map_err(|_| "invalid compiled helper output")
        })
        .collect::<Result<Vec<_>, _>>()?;
    if values.len() != samples.len() {
        return Err("unexpected helper observation count".into());
    }
    Ok((build, values))
}

// Only the closed Result grammar can construct this type. Keep raw program
// execution private so other adapters cannot pass unchecked source strings.
pub(crate) async fn observe_results(
    program: crate::fallible::Harness,
    contract: Option<&crate::fallible::Contract>,
) -> Result<(ResultBuild, String), String> {
    execute_bound(program.into_source(), contract).await
}
