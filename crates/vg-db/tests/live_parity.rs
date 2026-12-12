//! `vg-db::shadow::compare_session` (the code the nightly shadow run uses) against what production STORED, on the live database, read-only.
//!
//! The statements run through `psql` (`VG_PSQL_CMD`), because the server does not allow port forwarding to the
//! database from a laptop; the row mapping is the same one `PgSource` uses (text cells). Set:
//!   VG_PSQL_CMD   a shell command that reads SQL on stdin and runs psql as a superuser or owner on the database, e.g.
//!                 ssh -i KEY -o IdentitiesOnly=yes -o BatchMode=yes USER@HOST 'sudo -n -u postgres psql -X -q -At -d vektorgauss -v ON_ERROR_STOP=1'
//!   VG_PARITY_SESSIONS   comma-separated session dates (default: none, the test is skipped)
//! Every statement is wrapped in a READ ONLY transaction under `SET LOCAL ROLE vg_ro` and rolled back.

use std::io::Write;
use std::process::{Command, Stdio};

use vg_core::Date;
use vg_db::shadow::compare_session;
use vg_db::{DbError, Rows, Source};

struct PsqlSource {
    cmd: String,
    statements: usize,
}

fn unescape(v: &str) -> String {
    let mut out = String::new();
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

impl Source for PsqlSource {
    fn query(&mut self, sql: &str) -> Result<Rows, DbError> {
        assert!(!sql.contains(';'), "one statement only");
        self.statements += 1;
        let script = format!(
            "BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;\nSET LOCAL ROLE vg_ro;\nSET LOCAL statement_timeout = '120s';\nCOPY ({sql}) TO STDOUT;\nROLLBACK;\n"
        );
        let mut child = Command::new("sh")
            .arg("-c")
            .arg(&self.cmd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| DbError::Source(e.to_string()))?;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(script.as_bytes())
            .map_err(|e| DbError::Source(e.to_string()))?;
        let out = child.wait_with_output().map_err(|e| DbError::Source(e.to_string()))?;
        if !out.status.success() {
            return Err(DbError::Source(String::from_utf8_lossy(&out.stderr).into_owned()));
        }
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| {
                l.split('\t')
                    .map(|c| if c == "\\N" { None } else { Some(unescape(c)) })
                    .collect()
            })
            .collect())
    }
}

fn date(s: &str) -> Date {
    let p: Vec<&str> = s.trim().split('-').collect();
    Date::new(p[0].parse().unwrap(), p[1].parse().unwrap(), p[2].parse().unwrap())
}

#[test]
fn loaded_from_the_database_matches_stored_values() {
    let (Ok(cmd), Ok(sessions)) = (std::env::var("VG_PSQL_CMD"), std::env::var("VG_PARITY_SESSIONS")) else {
        eprintln!("SKIPPED: set VG_PSQL_CMD and VG_PARITY_SESSIONS (see the header of this file)");
        return;
    };
    let mut src = PsqlSource { cmd, statements: 0 };
    let mut total_bad = 0usize;
    for s in sessions.split(',') {
        let o = compare_session(&mut src, date(s)).expect("compare");
        eprintln!(
            "{s}: rust {} python {} tickers, {} cells compared, {} different, {} tag differences, {} statements so far",
            o.tickers_rust, o.tickers_python, o.cells_compared, o.cells_different, o.tag_diffs, src.statements
        );
        for b in o.differences.iter().take(8) {
            eprintln!("   {b}");
        }
        total_bad += o.cells_different + o.tag_diffs;
    }
    assert_eq!(total_bad, 0);
}
