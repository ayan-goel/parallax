//! Direct Z3 subprocess integration for internally generated SMT-LIB queries.

use std::{io, process::Stdio, time::Duration};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{ChildStdin, ChildStdout, Command};
use tokio::time::timeout;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    Sat(Vec<String>),
    Unsat,
    Unknown(String),
    Error(String),
}

/// Capture the solver build before attributing any results to it.
pub(crate) async fn version(budget: Duration) -> Result<String, String> {
    let probe = async {
        let mut child = Command::new("z3")
            .arg("-version")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        tokio::try_join!(
            read_limited(child.stdout.take().expect("piped stdout"), 1024),
            read_limited(child.stderr.take().expect("piped stderr"), 8192),
            child.wait()
        )
    };
    let (version, diagnostics, exit) = timeout(budget, probe)
        .await
        .map_err(|_| "Z3 version probe timed out".to_owned())?
        .map_err(|e| format!("Z3 version probe failed: {e}"))?;
    let version = version.trim();
    if !exit.success()
        || !diagnostics.is_empty()
        || !version.starts_with("Z3 version ")
        || version.lines().count() != 1
    {
        return Err(format!("invalid Z3 version response ({exit})"));
    }
    Ok(version.to_owned())
}

/// Check one complete SMT query ending with check-sat. The caller must
/// replay a returned assignment before reporting a confirmed violation.
pub(crate) async fn solve(query: &str, inputs: usize, budget: Duration) -> Answer {
    let mut command = Command::new("z3");
    command.args(["-in", "-smt2"]);
    run(command, query, inputs, budget).await
}

async fn run(mut command: Command, query: &str, inputs: usize, budget: Duration) -> Answer {
    if inputs == 0 {
        return Answer::Error("Z3 requires at least one modeled input".into());
    }
    // A zero budget must never race a very fast process into a proof.
    if budget.is_zero() {
        return Answer::Unknown("Z3 time budget exhausted".into());
    }
    // Cover input, response, model extraction and exit with one deadline.
    // Cancellation drops the child and kills it, including on pipe errors.
    match timeout(budget, exchange(&mut command, query, inputs)).await {
        Ok(Ok(answer)) => answer,
        Ok(Err(error)) => Answer::Error(format!("Z3 communication failed: {error}")),
        Err(_) => Answer::Unknown(format!("Z3 exceeded {} ms", budget.as_millis())),
    }
}

async fn exchange(command: &mut Command, query: &str, inputs: usize) -> io::Result<Answer> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let stdin = child.stdin.take().expect("piped stdin");
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    // Drain both streams concurrently so diagnostics cannot block the solver.
    // A crash after printing "unsat" still invalidates that result.
    let ((status, body), diagnostics, exit) = tokio::try_join!(
        dialogue(stdin, stdout, query, inputs),
        read_limited(stderr, 8192),
        child.wait()
    )?;
    if !exit.success() || !diagnostics.trim().is_empty() {
        return Ok(Answer::Error(format!(
            "Z3 {exit}: {diagnostics}{status}{body}"
        )));
    }
    Ok(parse(&status, &body, inputs))
}

async fn dialogue(
    mut stdin: ChildStdin,
    stdout: ChildStdout,
    query: &str,
    inputs: usize,
) -> io::Result<(String, String)> {
    stdin.write_all(query.as_bytes()).await?;
    stdin.write_all(b"\n").await?;
    let mut reader = BufReader::new(stdout);
    let mut status = String::new();
    // A truncated first line must not be treated as a definitive status.
    (&mut reader).take(1024).read_line(&mut status).await?;
    if !status.ends_with('\n') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "missing or incomplete Z3 status",
        ));
    }
    // A model exists only after sat. Request it from the same process so
    // the witness belongs to this check even when several inputs satisfy it.
    if status.trim() == "sat" {
        let names: Vec<_> = (0..inputs).map(|i| format!("i{i}")).collect();
        let request = format!("(get-value ({}))\n", names.join(" "));
        stdin.write_all(request.as_bytes()).await?;
    }
    drop(stdin);
    // A 128-bit numeral takes 39 digits. Leave room for names and layout
    // while bounding memory on unexpected output from the executable.
    let body = read_limited(reader, 8192 + 128 * inputs as u64).await?;
    Ok((status, body))
}

async fn read_limited(stream: impl AsyncRead + Unpin, limit: u64) -> io::Result<String> {
    let mut value = String::new();
    if stream.take(limit + 1).read_to_string(&mut value).await? as u64 > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "oversized Z3 response",
        ));
    }
    Ok(value)
}

fn parse(status: &str, body: &str, inputs: usize) -> Answer {
    // INVARIANT: a stray second response or error can never establish a proof.
    match status.trim() {
        "unsat" if body.trim().is_empty() => Answer::Unsat,
        "unknown" if body.trim().is_empty() => Answer::Unknown("Z3 returned unknown".into()),
        "sat" => match parse_values(body, inputs) {
            Some(values) => Answer::Sat(values),
            None => Answer::Error("invalid Z3 get-value response".into()),
        },
        _ => Answer::Error(format!("unexpected Z3 response: {status}{body}")),
    }
}

fn parse_values(body: &str, inputs: usize) -> Option<Vec<String>> {
    // Our models have only Boolean and unsigned inputs. Reject unsupported
    // terms rather than guessing how to reproduce them in the interpreter.
    let mut rest = body.trim().strip_prefix('(')?.strip_suffix(')')?;
    let mut values = Vec::new();
    for index in 0..inputs {
        let (pair, tail) = rest.trim_start().strip_prefix('(')?.split_once(')')?;
        let mut terms = pair.split_ascii_whitespace();
        let name = terms.next()?;
        let value = terms.next()?;
        // Inputs are positional at replay time. Duplicates, omissions or
        // reordered bindings would test a different assignment.
        if name != format!("i{index}") || terms.next().is_some() {
            return None;
        }
        if !matches!(value, "true" | "false") && !value.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        values.push(value.to_owned());
        rest = tail;
    }
    rest.trim().is_empty().then_some(values)
}

#[cfg(test)]
mod tests;
