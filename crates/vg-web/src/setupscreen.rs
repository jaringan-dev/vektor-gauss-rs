//! Screener tab "Setup": every stock that traded on a session with its flow state, trend, setup status and arms, with filters. The figures
//! are `vg_record::compute::compute_rows` (the frozen D rules, the same as `/setups`); this file only filters and orders them.

use vg_record::compute::Row;

pub const STATUSES: [&str; 7] = [
    "PRIME",
    "WATCH",
    "LATE_MARKUP",
    "DISTRIBUTION",
    "WASH",
    "NONE",
    "UNKNOWN",
];
pub const STATES: [&str; 5] = ["ACCUMULATING", "DISTRIBUTING", "WASH", "NEUTRAL", "UNKNOWN"];
pub const TRENDS: [&str; 3] = ["UP", "SIDE", "DOWN"];
pub const SORTS: [(&str, &str); 3] = [("value", "Traded value"), ("change", "Day change"), ("bpi", "BPI 3")];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Filter {
    /// None = any.
    pub status: Option<&'static str>,
    pub state: Option<&'static str>,
    pub trend: Option<&'static str>,
    /// Only stocks with a day value of at least Rp5B (the default).
    pub liquid: bool,
    pub sort: &'static str,
}

fn known(raw: Option<&str>, list: &[&'static str]) -> Option<&'static str> {
    list.iter().copied().find(|v| Some(*v) == raw)
}

impl Filter {
    /// From query values; anything unknown means "any" (or the default).
    pub fn parse(
        status: Option<&str>,
        state: Option<&str>,
        trend: Option<&str>,
        liquid: Option<&str>,
        sort: Option<&str>,
    ) -> Self {
        Filter {
            status: known(status, &STATUSES),
            state: known(state, &STATES),
            trend: known(trend, &TRENDS),
            liquid: liquid != Some("0"),
            sort: SORTS
                .iter()
                .map(|s| s.0)
                .find(|k| Some(*k) == sort)
                .unwrap_or(SORTS[0].0),
        }
    }

    fn keeps(&self, r: &Row) -> bool {
        (!self.liquid || r.liquid)
            && self.status.is_none_or(|s| s == r.status)
            && self.state.is_none_or(|s| s == r.flow_state)
            && self.trend.is_none_or(|t| r.trend == Some(t))
    }
}

/// The kept rows, largest first by the chosen figure (missing last), ties by ticker. `changes` is keyed by ticker.
pub fn apply<'a>(rows: &'a [Row], f: &Filter, changes: &std::collections::BTreeMap<String, f64>) -> Vec<&'a Row> {
    let key = |r: &Row| match f.sort {
        "change" => changes.get(&r.ticker).copied(),
        "bpi" => r.bpi3,
        _ => r.day_value,
    };
    let mut out: Vec<&Row> = rows.iter().filter(|r| f.keeps(r)).collect();
    out.sort_by(|a, b| {
        let (x, y) = (key(a), key(b));
        x.is_none()
            .cmp(&y.is_none())
            .then(y.unwrap_or(0.0).total_cmp(&x.unwrap_or(0.0)))
            .then(a.ticker.cmp(&b.ticker))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn row(t: &str, status: &'static str, trend: Option<&'static str>, value: Option<f64>) -> Row {
        Row {
            session: vg_record::export::parse_date("2026-12-09").unwrap(),
            ticker: t.into(),
            liquid: value.is_some_and(|v| v >= 5e9),
            flow_state: "NEUTRAL",
            bpi3: None,
            overlap3: None,
            trend,
            squeeze_recent: None,
            breakout: None,
            status,
            arm_a: false,
            arm_b: false,
            arm_c: false,
            close: None,
            day_value: value,
            zone: None,
        }
    }

    fn names(v: &[&Row]) -> Vec<String> {
        v.iter().map(|r| r.ticker.clone()).collect()
    }

    #[test]
    fn unknown_values_mean_any_and_liquid_is_the_default() {
        let f = Filter::parse(Some("x"), Some("'"), None, None, Some("nope"));
        assert_eq!(
            f,
            Filter {
                status: None,
                state: None,
                trend: None,
                liquid: true,
                sort: "value"
            }
        );
        assert!(!Filter::parse(None, None, None, Some("0"), None).liquid);
        assert_eq!(
            Filter::parse(Some("PRIME"), None, Some("UP"), None, Some("bpi")).status,
            Some("PRIME")
        );
    }

    #[test]
    fn filters_combine_and_missing_figures_sort_last() {
        let rows = vec![
            row("AAAA", "PRIME", Some("UP"), Some(6e9)),
            row("BBBB", "WATCH", Some("UP"), Some(9e9)),
            row("CCCC", "PRIME", Some("DOWN"), Some(8e9)),
            row("DDDD", "PRIME", None, Some(1e9)),
        ];
        let none = BTreeMap::new();
        let f = Filter::parse(Some("PRIME"), None, None, None, None);
        assert_eq!(names(&apply(&rows, &f, &none)), ["CCCC", "AAAA"]);
        let f = Filter::parse(Some("PRIME"), None, Some("UP"), Some("0"), None);
        assert_eq!(names(&apply(&rows, &f, &none)), ["AAAA"]);
        let f = Filter::parse(None, None, None, Some("0"), Some("change"));
        let ch = BTreeMap::from([("DDDD".to_string(), 0.1), ("BBBB".to_string(), -0.1)]);
        assert_eq!(names(&apply(&rows, &f, &ch)), ["DDDD", "BBBB", "AAAA", "CCCC"]);
    }
}
