//! Runs every case of `cases.txt` through the CUBRID driver and through `csql`, and
//! prints the evidence table as Markdown.
//!
//! ```text
//! cargo run -- cubrid://dba:@localhost:33000/testdb docker exec cub114 \
//!     bash -lc 'exec csql "$@"' csql
//! ```
//!
//! Everything after the URL is the command that starts `csql`; the options are
//! appended to it. Without it only the driver column is filled in.

use std::process::{Command, ExitCode};

use cubrid_client::{Client, Error};
use cubrid_protocol::ProtocolError;

#[derive(Default)]
struct Case {
    id: String,
    transactional: bool,
    decides: String,
    setup: Vec<String>,
    probe: String,
    check: Option<String>,
    cleanup: Vec<String>,
}

fn parse(text: &str, run: &str) -> Vec<Case> {
    let mut cases: Vec<Case> = Vec::new();
    for line in text.lines() {
        let Some((kind, rest)) = line.split_once(' ') else {
            continue;
        };
        let rest = rest
            .trim()
            .replace("{t}", &format!("dzp_{run}_t"))
            .replace("{u}", &format!("dzp_{run}_u"));
        match kind {
            "@" => {
                let mut parts = rest.split(" | ").map(str::to_owned);
                let id = parts.next().expect("id");
                let transactional = parts.next().expect("mode") == "tran";
                let decides = parts.next().expect("decides");
                cases.push(Case { id, transactional, decides, ..Case::default() });
            }
            "+" => cases.last_mut().expect("case").setup.push(rest),
            "?" => cases.last_mut().expect("case").probe = rest,
            "!" => cases.last_mut().expect("case").check = Some(rest),
            "-" => cases.last_mut().expect("case").cleanup.push(rest),
            _ => {}
        }
    }
    cases
}

fn rows(client: &mut Client, sql: &str) -> Result<String, Error> {
    let result = client.query(sql, &[])?;
    let rows: Vec<String> = result.rows.iter().map(|row| format!("{row:?}")).collect();
    Ok(rows.join(" "))
}

/// Whether the driver accepted the probed statement, and its rows or error.
fn through_driver(url: &str, case: &Case) -> Result<(bool, String), String> {
    let mut client = Client::connect(url).map_err(|e| e.to_string())?;
    client.set_auto_commit(!case.transactional);
    for sql in &case.setup {
        client.query(sql, &[]).map_err(|e| format!("setup {sql}: {e}"))?;
    }
    let outcome = match rows(&mut client, &case.probe) {
        Ok(mut found) => {
            if let Some(check) = &case.check {
                let after = rows(&mut client, check).map_err(|e| format!("check: {e}"))?;
                found = format!("{found} then {after}").trim().to_owned();
            }
            (true, found)
        }
        Err(Error::Protocol(ProtocolError::ServerError { code, message })) => {
            (false, format!("{code} {}", message.trim()))
        }
        Err(error) => (false, error.to_string()),
    };
    if case.transactional {
        client.rollback().map_err(|e| format!("rollback: {e}"))?;
    } else {
        for sql in &case.cleanup {
            client.query(sql, &[]).map_err(|e| format!("cleanup {sql}: {e}"))?;
        }
    }
    Ok(outcome)
}

fn csql(command: &[String], database: &str, transactional: bool, sql: &str) -> (bool, String) {
    let mut run = Command::new(&command[0]);
    run.args(&command[1..]).args(["-u", "dba"]);
    if transactional {
        run.arg("--no-auto-commit");
    }
    let output = run.args([database, "-c", sql]).output().expect("csql starts");
    let text = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    match text.split_once("ERROR:") {
        Some((_, error)) => (false, error.split_whitespace().collect::<Vec<_>>().join(" ")),
        None => (output.status.success(), String::new()),
    }
}

fn through_csql(command: &[String], database: &str, case: &Case) -> (bool, String) {
    let mut script = case.setup.clone();
    script.push(case.probe.clone());
    let outcome = csql(command, database, case.transactional, &(script.join(";\n") + ";"));
    // csql stops at the first error and may already have undone the setup.
    let cleanup = case.cleanup.join(";\n").replace("DROP TABLE ", "DROP TABLE IF EXISTS ");
    if !case.transactional && !cleanup.is_empty() {
        let (clean, error) = csql(command, database, false, &(cleanup + ";"));
        assert!(clean, "csql cleanup of {}: {error}", case.id);
    }
    outcome
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(url) = args.first() else {
        eprintln!("usage: dialect-probe <url> [csql command...]");
        return ExitCode::FAILURE;
    };
    let command = &args[1..];
    let database = url.rsplit('/').next().unwrap_or_default().split('?').next().unwrap_or_default();
    let run = std::process::id().to_string();
    let cases = parse(include_str!("../cases.txt"), &run);

    let version = Client::connect(url).and_then(|mut c| c.ping()).expect("server version");
    println!("Server: CUBRID {version}. {} cases.\n", cases.len());
    println!("| Case | Decides | Statement | Driver | csql |\n|---|---|---|---|---|");
    let mut failures = 0;
    // Server messages can cut a table name short, so hide every prefix of the run id too.
    let hide = |text: String| {
        (1..=run.len()).rev().fold(text, |text, end| {
            let prefix = &run[..end];
            text.replace(&format!("dzp_{prefix}_"), "").replace(&format!("dzp_{prefix}..."), "...")
        })
    };
    for case in &cases {
        let driver = match through_driver(url, case) {
            Ok((accepted, detail)) => (accepted, detail),
            Err(problem) => {
                eprintln!("{}: {problem}", case.id);
                failures += 1;
                continue;
            }
        };
        let verdict = |(accepted, detail): &(bool, String)| {
            let word = if *accepted { "accepted" } else { "**rejected**" };
            if detail.is_empty() {
                word.to_owned()
            } else {
                format!("{word}: {}", cell(detail))
            }
        };
        let shell = if command.is_empty() {
            "not run".to_owned()
        } else {
            let shell = through_csql(command, database, case);
            if shell.0 == driver.0 {
                "same".to_owned()
            } else {
                format!("differs, {}", verdict(&shell))
            }
        };
        println!(
            "{}",
            hide(format!(
                "| `{}` | {} | `{}` | {} | {} |",
                case.id,
                case.decides,
                cell(&case.probe).replace('`', "&#96;"),
                verdict(&driver),
                shell
            ))
        );
    }

    let mut client = Client::connect(url).expect("connect");
    let left = client
        .query(&format!("SELECT class_name FROM db_class WHERE class_name LIKE 'dzp_{run}%'"), &[])
        .expect("catalog");
    println!("\nTables left on the server by this run: {}.", left.rows.len());
    if failures > 0 || !left.rows.is_empty() {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
