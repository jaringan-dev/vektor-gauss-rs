//! `vg-db` + `vg-core` against what production STORED, on the live database, read-only.
//!
//! The statements run through `psql` (`VG_PSQL_CMD`), because the server does not allow port forwarding to the
//! database from a laptop; the row mapping is the same one `PgSource` uses (text cells). Set:
//!   VG_PSQL_CMD   a shell command that reads SQL on stdin and runs psql as a superuser or owner on the database, e.g.
//!                 ssh -i KEY -o IdentitiesOnly=yes -o BatchMode=yes USER@HOST 'sudo -n -u postgres psql -X -q -At -d vektorgauss -v ON_ERROR_STOP=1'
//!   VG_PARITY_SESSIONS   comma-separated session dates (default: none, the test is skipped)
//! Every statement is wrapped in a READ ONLY transaction under `SET LOCAL ROLE vg_ro` and rolled back.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::process::{Command, Stdio};

use vg_core::{Components, Date, Trend};
use vg_db::{load_session, DbError, Rows, Source};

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

fn trend(t: Trend) -> &'static str {
    match t {
        Trend::NoData => "nodata",
        Trend::Up => "up",
        Trend::Down => "down",
        Trend::Flat => "flat",
    }
}

fn close_enough(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-8 * a.abs().max(b.abs()) + 1e-12
}

const NUM: [&str; 40] = [
    "close",
    "atr14",
    "price_chg_5d",
    "nff_d0",
    "nff_w1",
    "nff_w2",
    "nff_w3",
    "nff_w4",
    "foreign_consistency_10d",
    "vol_surge",
    "rs_ihsg_5d",
    "rs_ihsg_10d",
    "rs_ihsg_20d",
    "nonreg_ratio",
    "ksei_foreign_d3m",
    "ksei_inst_d3m",
    "ksei_indiv_d3m",
    "avg_ticket",
    "avg_ticket_z",
    "bid_offer_imb",
    "float_ratio",
    "foreign_float_5d",
    "disclosure_5d",
    "disclosure_20d",
    "bkr_foreign_net_d0",
    "bkr_foreign_net_5d",
    "bkr_cr3",
    "bkr_foreign_inst_net",
    "bkr_dom_retail_net",
    "bkr_cr1",
    "bkr_foreign_net_lo",
    "bkr_foreign_net_hi",
    "bpi3",
    "bpi5",
    "bpi_overlap3",
    "aggr_haka_share",
    "aggr_ratio",
    "aggr_coverage",
    "retail_net_lo",
    "retail_net_hi",
];
const NUM2: [&str; 2] = ["finst_net_lo", "finst_net_hi"];
const TXT: [&str; 5] = [
    "ksei_foreign_trend_3m",
    "ksei_retail_trend_3m",
    "quadrant",
    "bkr_top_buyer",
    "retail_div_state",
];

fn got_num(c: &Components, name: &str) -> Option<f64> {
    Some(match name {
        "close" => c.close?,
        "atr14" => c.atr14?,
        "price_chg_5d" => c.price_chg_5d?,
        "nff_d0" => c.nff_d0?,
        "nff_w1" => c.nff_w1?,
        "nff_w2" => c.nff_w2?,
        "nff_w3" => c.nff_w3?,
        "nff_w4" => c.nff_w4?,
        "foreign_consistency_10d" => f64::from(c.foreign_consistency_10d?),
        "vol_surge" => c.vol_surge?,
        "rs_ihsg_5d" => c.rs_ihsg_5d?,
        "rs_ihsg_10d" => c.rs_ihsg_10d?,
        "rs_ihsg_20d" => c.rs_ihsg_20d?,
        "nonreg_ratio" => c.nonreg_ratio?,
        "ksei_foreign_d3m" => c.ksei_foreign_d3m?,
        "ksei_inst_d3m" => c.ksei_inst_d3m?,
        "ksei_indiv_d3m" => c.ksei_indiv_d3m?,
        "avg_ticket" => c.avg_ticket?,
        "avg_ticket_z" => c.avg_ticket_z?,
        "bid_offer_imb" => c.bid_offer_imb?,
        "float_ratio" => c.float_ratio?,
        "foreign_float_5d" => c.foreign_float_5d?,
        "disclosure_5d" => c.disclosure_5d? as f64,
        "disclosure_20d" => c.disclosure_20d? as f64,
        "bkr_foreign_net_d0" => c.bkr_foreign_net_d0?,
        "bkr_foreign_net_5d" => c.bkr_foreign_net_5d?,
        "bkr_cr3" => c.bkr_cr3?,
        "bkr_foreign_inst_net" => c.bkr_foreign_inst_net?,
        "bkr_dom_retail_net" => c.bkr_dom_retail_net?,
        "bkr_cr1" => c.bkr_cr1?,
        "bkr_foreign_net_lo" => c.bkr_foreign_net_lo?,
        "bkr_foreign_net_hi" => c.bkr_foreign_net_hi?,
        "bpi3" => c.bpi3?,
        "bpi5" => c.bpi5?,
        "bpi_overlap3" => c.bpi_overlap3? as f64,
        "aggr_haka_share" => c.aggr_haka_share?,
        "aggr_ratio" => c.aggr_ratio?,
        "aggr_coverage" => c.aggr_coverage?,
        "retail_net_lo" => c.retail_net_lo?,
        "retail_net_hi" => c.retail_net_hi?,
        "finst_net_lo" => c.finst_net_lo?,
        "finst_net_hi" => c.finst_net_hi?,
        other => panic!("{other}"),
    })
}

fn got_txt(c: &Components, name: &str) -> Option<String> {
    match name {
        "ksei_foreign_trend_3m" => Some(trend(c.ksei_foreign_trend_3m).into()),
        "ksei_retail_trend_3m" => Some(trend(c.ksei_retail_trend_3m).into()),
        "quadrant" => c.quadrant.map(str::to_string),
        "bkr_top_buyer" => c.bkr_top_buyer.clone(),
        "retail_div_state" => c.retail_div_state.clone(),
        other => panic!("{other}"),
    }
}

#[test]
fn loaded_from_the_database_matches_stored_values() {
    let (Ok(cmd), Ok(sessions)) = (std::env::var("VG_PSQL_CMD"), std::env::var("VG_PARITY_SESSIONS")) else {
        eprintln!("SKIPPED: set VG_PSQL_CMD and VG_PARITY_SESSIONS (see the header of this file)");
        return;
    };
    let mut src = PsqlSource { cmd, statements: 0 };
    let cols: Vec<&str> = NUM.iter().chain(NUM2.iter()).copied().collect();
    let mut total_bad = 0usize;
    for s in sessions.split(',') {
        let session = date(s);
        let data = load_session(&mut src, session).expect("load");
        let results: BTreeMap<String, _> = data.evaluate_all().into_iter().collect();

        let numeric = cols
            .iter()
            .map(|c| format!("{c}::float8"))
            .collect::<Vec<_>>()
            .join(", ");
        let texts = TXT.join(", ");
        let stored_rows = src
            .query(&format!("SELECT ticker, data_flags::text, {numeric}, {texts} FROM signal_components WHERE session_date = DATE '{s}'"))
            .expect("stored");
        let stored_tags = src
            .query(&format!(
                "SELECT ticker, tag FROM signal_log WHERE session_date = DATE '{s}'"
            ))
            .expect("tags");
        let mut want_tags: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for r in &stored_tags {
            want_tags
                .entry(r[0].clone().unwrap())
                .or_default()
                .insert(r[1].clone().unwrap());
        }

        let (mut bad, mut checked) = (Vec::<String>::new(), 0usize);
        let stored_tickers: BTreeSet<String> = stored_rows.iter().map(|r| r[0].clone().unwrap()).collect();
        for t in results.keys() {
            if !stored_tickers.contains(t) {
                bad.push(format!("{t}: computed, not stored"));
            }
        }
        for r in &stored_rows {
            let t = r[0].clone().unwrap();
            let Some(res) = results.get(&t) else {
                bad.push(format!("{t}: stored, not computed"));
                continue;
            };
            checked += 1;
            let c = &res.components;
            let flags: BTreeSet<&str> = c.data_flags.iter().copied().collect();
            let flags = format!("{{{}}}", flags.into_iter().collect::<Vec<_>>().join(","));
            if r[1].as_deref() != Some(flags.as_str()) {
                bad.push(format!("{t} data_flags: rust {flags} stored {:?}", r[1]));
            }
            for (i, name) in cols.iter().enumerate() {
                let want = r[2 + i].as_deref().map(|v| v.parse::<f64>().unwrap());
                let got = got_num(c, name);
                let ok = match (got, want) {
                    (None, None) => true,
                    (Some(a), Some(b)) => close_enough(a, b),
                    _ => false,
                };
                if !ok {
                    bad.push(format!("{t} {name}: rust {got:?} stored {want:?}"));
                }
            }
            for (i, name) in TXT.iter().enumerate() {
                let want = r[2 + cols.len() + i].clone();
                let got = got_txt(c, name);
                if got != want {
                    bad.push(format!("{t} {name}: rust {got:?} stored {want:?}"));
                }
            }
            let got: BTreeSet<String> = res.tags.iter().map(|x| x.to_string()).collect();
            let want = want_tags.remove(&t).unwrap_or_default();
            if got != want {
                bad.push(format!(
                    "{t} tags: rust-only {:?} stored-only {:?}",
                    got.difference(&want).collect::<Vec<_>>(),
                    want.difference(&got).collect::<Vec<_>>()
                ));
            }
        }
        eprintln!(
            "{s}: {} tickers loaded, {checked} compared, {} differences, {} statements so far",
            results.len(),
            bad.len(),
            src.statements
        );
        for b in bad.iter().take(8) {
            eprintln!("   {b}");
        }
        total_bad += bad.len();
    }
    assert_eq!(total_bad, 0);
}
