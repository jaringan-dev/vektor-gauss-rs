//! Forward analysis shared by `vg-record eval` and the web `/eval`: measurable days with their outcomes, setup lifecycles (D.4/D.5), and the text report.
//! Returns are withheld until the F.2 minimum for B is met (FORWARD-QUESTIONS-1), so there is nothing to peek at.

use std::collections::BTreeMap;

use vg_core::setup::FlowState;
use vg_core::Date;

use crate::d5::{self, Life};
use crate::eval::{self, Market, Obs};
use crate::export::{self, Export};

/// Pre-registration of the forward questions; forward results are refused until it carries the owner's approval line.
pub const REGISTRY: &str = "docs/registry/FORWARD-QUESTIONS-1.md";

/// First session that counts as forward (FREEZE-1: after 2026-12-09, whose data existed at the freeze). Earlier records are kept, not counted.
pub const FIRST_SESSION: &str = "2026-12-10";

/// True when the text has a line `Disetujui pemilik: <date>` (a line with no digit, such as `(menunggu persetujuan)`, does not count).
pub fn registry_approved(text: &str) -> bool {
    text.lines()
        .any(|l| l.trim_start().starts_with("Disetujui pemilik:") && l.chars().any(|c| c.is_ascii_digit()))
}

#[derive(Default)]
pub struct Forward {
    /// Liquid ticker-days with a measurable outcome, per signal day.
    pub days: Vec<Vec<Obs>>,
    pub no_exit: usize,
    pub bad: usize,
    pub first_last: Option<(Date, Date)>,
    /// One per recorded B setup that has a zone.
    pub lives: Vec<Life>,
    /// Recorded sessions whose t+5 has not happened yet.
    pub waiting: usize,
}

/// Forward rows of an export (`#snap`), measured against its prices.
pub fn analyse(e: &Export) -> Forward {
    let market = Market::new(&e.cal, &e.bars);
    let mut f = Forward::default();
    let mut by_day: BTreeMap<Date, Vec<&export::SnapRow>> = BTreeMap::new();
    let first = export::parse_date(FIRST_SESSION).expect("a fixed date");
    for r in e.snap.iter().filter(|r| r.session >= first) {
        by_day.entry(r.session).or_default().push(r);
    }
    let mut later: BTreeMap<&str, BTreeMap<Date, FlowState>> = BTreeMap::new();
    for r in &e.snap {
        later.entry(r.ticker.as_str()).or_default().insert(r.session, r.flow);
    }
    for (t, rows) in &by_day {
        let Some(i) = e.cal.iter().position(|d| d == t) else {
            continue;
        };
        if i + eval::HORIZON >= e.cal.len() {
            f.waiting += 1; // t+5 has not happened yet
        } else {
            let (obs, n, b) = eval::observe(
                &market,
                i,
                rows.iter()
                    .filter(|r| r.liquid)
                    .map(|r| (r.ticker.as_str(), r.a, r.b, r.c)),
            );
            f.days.push(obs);
            f.no_exit += n;
            f.bad += b;
            f.first_last = Some((f.first_last.map_or(*t, |x| x.0), *t));
        }
        for r in rows.iter().filter(|r| r.b) {
            if let (Some(z), Some(tb)) = (r.zone, e.bars.get(&r.ticker)) {
                f.lives.push(d5::lifecycle(
                    &d5::zone_from(z.0, z.1, z.2, z.3),
                    i,
                    &e.cal,
                    tb,
                    later.get(r.ticker.as_str()).unwrap_or(&BTreeMap::new()),
                ));
            }
        }
    }
    f
}

/// The report as text. With `gate` on, no return figure is shown until the F.2 minimum for B is met.
pub fn text_report(f: &Forward, label: &str, gate: bool) -> String {
    let report = eval::evaluate(&f.days);
    let (lo, hi) = f
        .first_last
        .map_or(("-".into(), "-".into()), |(a, b)| (export::fmt(a), export::fmt(b)));
    let mut s = format!(
        "# {label} evaluation, signal days {lo} .. {hi} ({} measurable days; {} recorded sessions waiting for t+5)\n\n",
        report.days, f.waiting
    );
    s.push_str(&format!(
        "Entry VWAP t+1, exit close t+5, cost scenario B, liquid only, dividends not adjusted. Dropped: {} ticker-days without t+1 trade or t+5 price; {} with VWAP outside the day's range.\n\n",
        f.no_exit, f.bad
    ));
    if gate && !report.minimum_met {
        s.push_str(&eval::counts_table(&report));
        s.push_str(&format!(
            "\nResults WITHHELD: F.2 minimum for B not met ({} signals of {}, {} days of {}). Returns are not shown before that, so there is nothing to peek at.\n",
            report.signals[2], eval::MIN_SIGNALS, report.signal_days[2], eval::MIN_DAYS
        ));
        s.push_str(&format!("\nB setups so far: {}\n", f.lives.len()));
        return s;
    }
    s.push_str(&eval::full_table(&report));
    s.push_str(&format!(
        "\nF.2 minimum sample (300 signals and 60 days) for B: {} ({} signals, {} days).\n",
        if report.minimum_met { "met" } else { "NOT met" },
        report.signals[2],
        report.signal_days[2]
    ));
    if !f.lives.is_empty() {
        s.push_str(&format!("\nD.4/D.5 {}\n", d5::summary(&f.lives)));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_dated_approval_line_counts() {
        assert!(registry_approved("# x\nDisetujui pemilik: 2026-12-10\n"));
        assert!(!registry_approved("Disetujui pemilik: (menunggu persetujuan)\n"));
        assert!(!registry_approved("Disetujui pemilik: belum\n"));
        assert!(!registry_approved(
            "kata Disetujui pemilik: 2026-12-10 di tengah kalimat\n"
        ));
        assert!(!registry_approved(""));
    }
}
