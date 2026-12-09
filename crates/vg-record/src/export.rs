//! Reading the TSV exports (`sql/freq_prices_*.sql`, `sql/forward_export.sql`): sections start with a line `#name`, NULL is `\N`.

use std::collections::BTreeMap;

use vg_core::setup::FlowState;
use vg_core::{Bar, Date};

#[derive(Clone, Debug)]
pub struct SnapRow {
    pub session: Date,
    pub ticker: String,
    pub liquid: bool,
    pub flow: FlowState,
    pub a: bool,
    pub b: bool,
    pub c: bool,
    pub zone: Option<(f64, f64, f64, f64)>,
}

#[derive(Default)]
pub struct Export {
    pub cal: Vec<Date>,
    pub bars: BTreeMap<String, BTreeMap<Date, Bar>>,
    /// Stored `bpi3` and overlap by session and ticker (`#flow` section of the frequency export).
    pub flow: BTreeMap<Date, BTreeMap<String, (f64, usize)>>,
    pub snap: Vec<SnapRow>,
}

pub fn parse_date(s: &str) -> Result<Date, String> {
    let p: Vec<&str> = s.split('-').collect();
    match p.as_slice() {
        [y, m, d] => Ok(Date::new(
            y.parse().map_err(|_| format!("bad date {s}"))?,
            m.parse().map_err(|_| format!("bad date {s}"))?,
            d.parse().map_err(|_| format!("bad date {s}"))?,
        )),
        _ => Err(format!("bad date {s}")),
    }
}

pub fn fmt(d: Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year, d.month, d.day)
}

fn num(s: &str) -> Result<Option<f64>, String> {
    if s == "\\N" || s.is_empty() {
        Ok(None)
    } else {
        s.parse().map(Some).map_err(|_| format!("not a number: {s}"))
    }
}

fn flag(s: &str) -> bool {
    s == "t" || s == "true"
}

fn flow_state(s: &str) -> FlowState {
    match s {
        "ACCUMULATING" => FlowState::Accumulating,
        "DISTRIBUTING" => FlowState::Distributing,
        "WASH" => FlowState::Wash,
        "NEUTRAL" => FlowState::Neutral,
        _ => FlowState::Unknown,
    }
}

/// `keep` filters rows by date while reading, so a caller can refuse to load a period at all (the sealed one).
pub fn parse(text: &str, keep: impl Fn(Date) -> bool) -> Result<Export, String> {
    let mut e = Export::default();
    let mut section = String::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix('#') {
            section = name.to_string();
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f.is_empty() || f[0].is_empty() {
            continue;
        }
        let d = parse_date(f[0])?;
        if !keep(d) {
            continue;
        }
        match section.as_str() {
            "cal" => e.cal.push(d),
            "price" if f.len() >= 9 => {
                e.bars.entry(f[1].to_string()).or_default().insert(
                    d,
                    Bar {
                        close: num(f[2])?,
                        prev: num(f[3])?,
                        high: num(f[4])?,
                        low: num(f[5])?,
                        volume: num(f[6])?,
                        value: num(f[7])?,
                        source_tier: f[8].parse().unwrap_or(0),
                        ..Bar::default()
                    },
                );
            }
            "flow" if f.len() >= 4 => {
                if let (Some(b), Some(o)) = (num(f[2])?, num(f[3])?) {
                    e.flow.entry(d).or_default().insert(f[1].to_string(), (b, o as usize));
                }
            }
            "snap" if f.len() >= 11 => {
                let zone = match (num(f[7])?, num(f[8])?, num(f[9])?, num(f[10])?) {
                    (Some(a), Some(b), Some(c), Some(d)) => Some((a, b, c, d)),
                    _ => None,
                };
                e.snap.push(SnapRow {
                    session: d,
                    ticker: f[1].to_string(),
                    liquid: flag(f[2]),
                    flow: flow_state(f[3]),
                    a: flag(f[4]),
                    b: flag(f[5]),
                    c: flag(f[6]),
                    zone,
                });
            }
            _ => {}
        }
    }
    e.cal.sort();
    Ok(e)
}
