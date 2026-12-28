//! Runs every case of `cases.txt` through the CUBRID driver and through `csql`, and
//! prints the evidence table as Markdown.
//!
//! ```text
//! cargo run -- cubrid://dba:@localhost:33000/testdb docker exec -i cub114 \
//!     bash -lc 'exec csql "$@" 2>&1' csql
//! ```
//!
//! Everything after the URL is the command that starts `csql`; the options are appended to it
//! and the statements go to its standard input. Without it only the driver column is filled in.

use std::io::Write;
use std::process::{Command, ExitCode, Stdio};

use cubrid_client::{Client, Error};
use cubrid_protocol::value::Value;
use cubrid_protocol::ProtocolError;

#[derive(Default)]
struct Case {
    id: String,
    transactional: bool,
    decides: String,
    setup: Vec<String>,
    probe: String,
    binds: Vec<i64>,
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
            "$" => {
                cases.last_mut().expect("case").binds =
                    rest.split(' ').map(|v| v.parse().expect("bind")).collect()
            }
            "-" => cases.last_mut().expect("case").cleanup.push(rest),
            _ => {}
        }
    }
    cases
}

/// What a statement did: its rows and the rows of the check, or the server's error.
#[derive(Default)]
struct Outcome {
    accepted: bool,
    rows: Vec<Vec<String>>,
    check: Vec<Vec<String>>,
    error: String,
}

impl Outcome {
    fn rejected(error: String) -> Self {
        Self { error, ..Self::default() }
    }

    fn describe(&self) -> String {
        if !self.accepted {
            return format!("**rejected**: {}", self.error);
        }
        let list = |rows: &[Vec<String>]| {
            rows.iter().map(|row| format!("[{}]", row.join(", "))).collect::<Vec<_>>().join(" ")
        };
        match (self.rows.is_empty(), self.check.is_empty()) {
            (true, true) => "accepted".to_owned(),
            (false, true) => format!("accepted: {}", list(&self.rows)),
            (true, false) => format!("accepted: then {}", list(&self.check)),
            (false, false) => format!("accepted: {} then {}", list(&self.rows), list(&self.check)),
        }
    }
}

fn rows(client: &mut Client, sql: &str, binds: &[Value]) -> Result<Vec<Vec<String>>, Error> {
    let result = client.query(sql, binds)?;
    Ok(result.rows.iter().map(|row| row.iter().map(ToString::to_string).collect()).collect())
}

/// An error of the server is an outcome. Everything else means that the probe did not run.
fn through_driver(url: &str, case: &Case) -> Result<Outcome, String> {
    let mut client = Client::connect(url).map_err(|e| e.to_string())?;
    client.set_auto_commit(!case.transactional);
    let outcome = run_case(&mut client, case);
    let undone = if case.transactional {
        client.rollback()
    } else {
        // The setup may have stopped halfway.
        case.cleanup.iter().try_for_each(|sql| client.execute(&if_exists(sql), &[]).map(drop))
    };
    let outcome = outcome?;
    undone.map_err(|e| format!("cleanup: {e}"))?;
    Ok(outcome)
}

fn run_case(client: &mut Client, case: &Case) -> Result<Outcome, String> {
    for sql in &case.setup {
        client.query(sql, &[]).map_err(|e| format!("setup {sql}: {e}"))?;
    }
    let binds: Vec<Value> = case.binds.iter().map(|&v| Value::Long(v)).collect();
    let rows_found = match rows(client, &case.probe, &binds) {
        Ok(rows) => rows,
        Err(Error::Protocol(ProtocolError::ServerError { code, message })) => {
            return Ok(Outcome::rejected(format!("{code} {}", message.trim())));
        }
        Err(error) => return Err(format!("probe: {error}")),
    };
    let check = match &case.check {
        Some(check) => rows(client, check, &[]).map_err(|e| format!("check: {e}"))?,
        None => Vec::new(),
    };
    Ok(Outcome { accepted: true, rows: rows_found, check, error: String::new() })
}

fn if_exists(sql: &str) -> String {
    sql.replace("DROP TABLE ", "DROP TABLE IF EXISTS ")
}

/// Runs one statement per line in one session and returns the rows and the errors as text, in
/// the order of the statements. `csql` ends with status 0 after a rejected statement, so any
/// other status is a failed run.
fn csql(
    command: &[String],
    database: &str,
    case: &Case,
    lines: &[String],
) -> Result<String, String> {
    let mut run = Command::new(&command[0]);
    run.args(&command[1..]).args(["-u", "dba", "--single-line", "--plain-output"]);
    run.args(["--skip-column-names", "--input-file", "/dev/stdin"]);
    if case.transactional {
        run.arg("--no-auto-commit");
    }
    run.arg(database).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = run.spawn().expect("csql starts");
    let script: String = lines.iter().map(|line| format!("{line};\n")).collect();
    // A command that ends early closes the pipe. Its status or the missing markers report that.
    let _ = child.stdin.take().expect("stdin").write_all(script.as_bytes());
    let output = child.wait_with_output().expect("csql ends");
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let (stdout, stderr) = (text(&output.stdout), text(&output.stderr));
    if !output.status.success() {
        Err(format!("csql ended with {}: {} {}", output.status, stdout.trim(), stderr.trim()))
    } else if stderr.contains("ERROR:") {
        // Its place among the statements is lost, so nobody can say which one it belongs to.
        Err(format!("the csql command must end with 2>&1, but got: {}", stderr.trim()))
    } else {
        Ok(stdout)
    }
}

const SETUP_DONE: &str = "dzp_setup_done";
const PROBE_DONE: &str = "dzp_probe_done";

fn csql_cleanup(command: &[String], database: &str, case: &Case) -> Result<(), String> {
    if case.transactional || case.cleanup.is_empty() {
        return Ok(());
    }
    let cleanup: Vec<String> = case.cleanup.iter().map(|sql| if_exists(sql)).collect();
    match csql(command, database, case, &cleanup)? {
        text if text.contains("ERROR:") => Err(format!("csql cleanup: {}", text.trim())),
        _ => Ok(()),
    }
}

/// The check is sent only when the driver's probe worked.
fn through_csql(
    command: &[String],
    database: &str,
    case: &Case,
    with_check: bool,
) -> Result<Outcome, String> {
    let outcome = csql_outcome(command, database, case, with_check);
    csql_cleanup(command, database, case)?;
    outcome
}

fn csql_outcome(
    command: &[String],
    database: &str,
    case: &Case,
    with_check: bool,
) -> Result<Outcome, String> {
    let marker = |name: &str| format!("SELECT '{name}'");
    let mut script = case.setup.clone();
    script.push(marker(SETUP_DONE));
    if case.binds.is_empty() {
        script.push(case.probe.clone());
    } else {
        let binds: Vec<String> = case.binds.iter().map(ToString::to_string).collect();
        script.push(format!("PREPARE dzp FROM '{}'", case.probe.replace('\'', "''")));
        script.push(format!("EXECUTE dzp USING {}", binds.join(", ")));
    }
    script.push(marker(PROBE_DONE));
    script.extend(case.check.clone().filter(|_| with_check));
    script.push(marker(PROBE_DONE));
    let text = csql(command, database, case, &script)?;

    // `csql` goes on after an error. What the setup, the probe and the check wrote, each ended by
    // a marker, so an error belongs to the part it stands in.
    let mut parts = vec![Vec::new()];
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        if line.contains(SETUP_DONE) || line.contains(PROBE_DONE) {
            parts.push(Vec::new());
        } else {
            parts.last_mut().expect("part").push(line);
        }
    }
    let [setup, probe, check, _] = &parts[..] else {
        return Err(format!("csql did not get to the end: {}", text.trim()));
    };
    for (name, part) in [("setup", setup), ("check", check)] {
        if part.iter().any(|line| line.contains("ERROR:")) {
            return Err(format!("csql {name}: {}", part.join(" ")));
        }
    }
    let probe_text = probe.join(" ");
    if let Some(error) = probe_text.split("ERROR:").nth(1) {
        return Ok(Outcome::rejected(error.split_whitespace().collect::<Vec<_>>().join(" ")));
    }
    let table = |lines: &[&str]| {
        let cells = |line: &&str| line.split('\t').map(|cell| cell.trim().to_owned()).collect();
        lines.iter().map(cells).collect()
    };
    Ok(Outcome { accepted: true, rows: table(probe), check: table(check), ..Outcome::default() })
}

/// Whether both ways gave the same result. The driver reports numbers in full and prefixes an
/// error with its number and kind, `csql` formats numbers and leaves the number out.
fn same(driver: &Outcome, shell: &Outcome) -> bool {
    let cell = |a: &String, b: &String| {
        let b = b.trim_matches('\'').replace("\\\\", "\\");
        a.trim_end() == b || same_number(a, &b)
    };
    let table = |a: &[Vec<String>], b: &[Vec<String>]| {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(a, b)| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| cell(a, b)))
    };
    driver.accepted == shell.accepted
        && table(&driver.rows, &shell.rows)
        && table(&driver.check, &shell.check)
        // The driver's text can go on with the statement as the server rewrote it.
        && error_text(&driver.error).starts_with(&error_text(&shell.error))
}

/// `csql` writes FLOAT and DOUBLE with an exponent and rounded, so only those are compared as
/// floating point. All other numbers must have the same digits.
fn same_number(driver: &str, shell: &str) -> bool {
    let (Ok(a), Ok(b)) = (driver.parse::<f64>(), shell.parse::<f64>()) else {
        return false;
    };
    if let Some((mantissa, _)) = shell.split_once(['e', 'E']) {
        let places = mantissa.split_once('.').map_or(0, |(_, fraction)| fraction.len());
        return format!("{a:.places$e}").parse() == Ok(b);
    }
    let digits = |text: &str| {
        let (sign, text) = match text.strip_prefix('-') {
            Some(text) => ("-", text),
            None => ("", text.strip_prefix('+').unwrap_or(text)),
        };
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        let (whole, fraction) = (whole.trim_start_matches('0'), fraction.trim_end_matches('0'));
        let sign = if whole.is_empty() && fraction.is_empty() { "" } else { sign };
        format!("{sign}{whole}.{fraction}")
    };
    digits(driver) == digits(shell)
}

/// What an error says, without the number and the place, which only one side reports or which
/// depends on the script around the statement.
fn error_text(error: &str) -> String {
    let error = error.split_whitespace().collect::<Vec<_>>().join(" ");
    // `csql` announces the place of a second error before it.
    let error = error.trim_end_matches(|c: char| c == ',' || c == ' ' || c.is_ascii_digit());
    let error = error.trim_end_matches(", column").trim_end_matches(char::is_numeric);
    let mut error = error.trim_end_matches("In line ").trim();
    if let Some((_, text)) = error.split_once("Syntax error: ") {
        error = text;
    }
    error = error.trim_start_matches(|c: char| c == '-' || c == ' ' || c.is_ascii_digit());
    for kind in ["Syntax: ", "Semantic: "] {
        error = error.strip_prefix(kind).unwrap_or(error);
    }
    if let Some((_, text)) =
        error.strip_prefix("before '").and_then(|statement| statement.split_once("' "))
    {
        error = text;
    }
    error.replace(';', "")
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
    // The time as well as the process id, which two runs in containers can share. The low 32 bits
    // are enough, and a fixed length keeps the columns in error messages the same.
    let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |time| time.as_micros());
    let run = format!("{:08x}", now as u32 ^ std::process::id());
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
            Ok(outcome) => outcome,
            Err(problem) => {
                eprintln!("{}: {problem}", case.id);
                failures += 1;
                continue;
            }
        };
        let shell = if command.is_empty() {
            "not run".to_owned()
        } else {
            match through_csql(command, database, case, driver.accepted) {
                Ok(shell) if same(&driver, &shell) => "same".to_owned(),
                Ok(shell) => {
                    failures += 1;
                    format!("differs, {}", cell(&shell.describe()))
                }
                Err(problem) => {
                    eprintln!("{}: {problem}", case.id);
                    failures += 1;
                    "failed".to_owned()
                }
            }
        };
        let mut statement = case.probe.clone();
        if !case.binds.is_empty() {
            statement += &format!(" with {:?}", case.binds);
        }
        println!(
            "{}",
            hide(format!(
                "| `{}` | {} | `{}` | {} | {} |",
                case.id,
                case.decides,
                cell(&statement).replace('`', "&#96;"),
                cell(&driver.describe()),
                shell
            ))
        );
    }

    let mut client = Client::connect(url).expect("connect");
    let left = client
        .query(
            "SELECT class_name FROM db_class WHERE class_name IN (?, ?)",
            &[format!("dzp_{run}_t").into(), format!("dzp_{run}_u").into()],
        )
        .expect("catalog");
    println!("\nTables left on the server by this run: {}.", left.rows.len());
    if failures > 0 || !left.rows.is_empty() {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rejected(error: &str) -> Outcome {
        Outcome::rejected(error.to_owned())
    }

    fn accepted(cell: &str) -> Outcome {
        Outcome { accepted: true, rows: vec![vec![cell.to_owned()]], ..Outcome::default() }
    }

    #[test]
    fn the_same_error_in_both_spellings() {
        for (driver, shell) in [
            (
                "-493 Syntax: In line 1, column 40 before ' id' Syntax error: unexpected 'x', \
                 expecting ';'",
                "In line 3, column 40 before ' id; ' Syntax error: unexpected 'x', expecting ';'",
            ),
            (
                "-494 Semantic: before '  VALUES ()'\nThe number is wrong. insert into [dba.t]",
                "before ' VALUES (); ' The number is wrong.",
            ),
            (
                "-493 Syntax: before ' x' invalid relational operator",
                "before ' x; ' invalid relational operator In line 3, column 26,",
            ),
            ("-458 Overflow occurred.", "Overflow occurred."),
        ] {
            assert!(same(&rejected(driver), &rejected(shell)), "{driver} / {shell}");
        }
    }

    #[test]
    fn different_results_are_not_the_same() {
        assert!(same(&accepted("1.5"), &accepted("1.500000000000000e+00")));
        assert!(same(&accepted("0.30000000000000004"), &accepted("3.000000000000000e-01")));
        assert!(!same(&accepted("0.31"), &accepted("3.000000000000000e-01")));
        assert!(same(&accepted("xy"), &accepted("'xy'")));
        assert!(!same(&accepted("1"), &accepted("2")));
        // Neighbours that are the same f64.
        assert!(!same(&accepted("9007199254740992"), &accepted("9007199254740993")));
        assert!(!same(&accepted("90071992547409.93"), &accepted("90071992547409.94")));
        assert!(same(&accepted("-1.50"), &accepted("-1.5")));
        assert!(same(&accepted("0.5"), &accepted(".5")));
        assert!(!same(&accepted("-1"), &accepted("1")));
        assert!(!same(&accepted("1"), &rejected("Overflow occurred.")));
        assert!(!same(&rejected("-458 Overflow occurred."), &rejected("Unknown class.")));
    }

    fn script(text: &str) -> Vec<String> {
        ["sh", "-c", text, "csql"].map(str::to_owned).to_vec()
    }

    fn one_table() -> Case {
        Case {
            setup: vec!["CREATE TABLE x (id INT)".to_owned()],
            probe: "SELECT id FROM x".to_owned(),
            ..Case::default()
        }
    }

    #[test]
    fn a_failed_command_is_not_an_outcome() {
        let all_markers = "echo dzp_setup_done; echo dzp_probe_done; echo dzp_probe_done; exit 3";
        let problem = through_csql(&script(all_markers), "db", &one_table(), true).err();
        assert!(problem.expect("a problem").contains("exit status: 3"));
    }

    #[test]
    fn an_error_belongs_to_the_part_it_stands_in() {
        let run = |text: &str| {
            let text = format!("cat >/dev/null; printf '{text}'");
            through_csql(&script(&text), "db", &one_table(), true)
        };
        let (setup, probe) = ("dzp_setup_done\\n", "dzp_probe_done\\n");
        let error = "ERROR: Unknown class.\\n";

        let problem = run(&format!("{error}{setup}1\\n{probe}{probe}")).err();
        assert_eq!(problem.as_deref(), Some("csql setup: ERROR: Unknown class."));
        // The probe fails with the same error as the setup.
        let problem = run(&format!("{error}{setup}{error}{probe}{probe}")).err();
        assert_eq!(problem.as_deref(), Some("csql setup: ERROR: Unknown class."));

        let outcome = run(&format!("{setup}{error}{probe}{probe}")).expect("an outcome");
        assert_eq!(outcome.error, "Unknown class.");
        let outcome = run(&format!("{setup}1\\n{probe}2\\n{probe}")).expect("an outcome");
        assert_eq!((outcome.rows, outcome.check), (vec![vec!["1".into()]], vec![vec!["2".into()]]));
    }

    #[test]
    fn errors_must_come_in_order_with_the_rows() {
        let apart = "cat >/dev/null; echo dzp_setup_done; echo dzp_probe_done; \
                     echo dzp_probe_done; echo 'ERROR: Unknown class.' >&2";
        let problem = through_csql(&script(apart), "db", &one_table(), true).err();
        assert!(problem.expect("a problem").contains("2>&1"));
    }
}
