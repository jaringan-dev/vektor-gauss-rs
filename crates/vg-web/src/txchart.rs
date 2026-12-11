//! Transaction chart: for one stock, the running net of each GROUP of broker houses over a period, counted from zero on the first day.
//! Same rules as production `txchart.py`: groups are by the house a trade went through (an estimate, never the end client), only
//! complete broker tables are counted, an incomplete day is a gap, and "Sultan" is an overlay of the houses that ended highest, so it
//! says who accumulated and nothing about what comes next. Production's proprietary ("zombi") list is empty, so that group is not built.
//! Pure functions. Descriptive only: Not tested as a signal.

use std::collections::BTreeMap;

use crate::inventory::{is_foreign, DayRow};

pub const SULTAN_TOP: usize = 3;
pub const GROUPS: [&str; 3] = ["Foreign", "Retail", "Institution"];

/// Index into `GROUPS`. Foreign is decided first, then retail; every other house is Institution.
pub fn group_of(code: &str) -> usize {
    if is_foreign(code) {
        0
    } else if vg_core::cohort::brokers::RETAIL_BROKERS.contains(&code) {
        1
    } else {
        2
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tx {
    /// Running net per period day for each of `GROUPS`; NaN on a day without a complete table.
    pub groups: [Vec<f64>; 3],
    pub sultan: Vec<f64>,
    /// (code, net over the period), largest first.
    pub sultan_codes: Vec<(String, f64)>,
}

/// Running sum from zero; a day that is not present is NaN and its net is not counted.
pub fn cumulate(nets: &[f64], present: &[bool]) -> Vec<f64> {
    let mut run = 0.0;
    nets.iter()
        .zip(present)
        .map(|(v, ok)| {
            if !ok {
                return f64::NAN;
            }
            run += v;
            run
        })
        .collect()
}

/// `rows` are indexed on the period days; rows of days that are not `present` are ignored.
pub fn build(present: &[bool], rows: &[DayRow]) -> Tx {
    let n = present.len();
    let mut per_code: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for (i, code, bv, sv, _, _) in rows {
        if *i < n && present[*i] {
            per_code.entry(code).or_insert_with(|| vec![0.0; n])[*i] += bv - sv;
        }
    }
    let mut groups: [Vec<f64>; 3] = std::array::from_fn(|_| vec![0.0; n]);
    for (code, nets) in &per_code {
        for (total, v) in groups[group_of(code)].iter_mut().zip(nets) {
            *total += v;
        }
    }
    let mut picks: Vec<(&str, f64)> = per_code
        .iter()
        .map(|(c, v)| (*c, v.iter().sum::<f64>()))
        .filter(|x| x.1 > 0.0)
        .collect();
    picks.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    picks.truncate(SULTAN_TOP);
    let sultan: Vec<f64> = (0..n).map(|i| picks.iter().map(|p| per_code[p.0][i]).sum()).collect();
    Tx {
        groups: groups.map(|g| cumulate(&g, present)),
        sultan: cumulate(&sultan, present),
        sultan_codes: picks.into_iter().map(|p| (p.0.to_string(), p.1)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(i: usize, c: &str, b: f64, s: f64) -> DayRow {
        (i, c.into(), b, s, 0.0, 0.0)
    }

    #[test]
    fn groups_are_exclusive_and_gaps_are_not_counted() {
        assert_eq!((group_of("AK"), group_of("YP"), group_of("ZZ")), (0, 1, 2));
        let rows = vec![
            row(0, "AK", 10.0, 0.0),
            row(0, "ZZ", 0.0, 10.0),
            row(1, "AK", 100.0, 0.0), // incomplete day
            row(2, "YP", 5.0, 0.0),
            row(2, "AK", 0.0, 5.0),
        ];
        let t = build(&[true, false, true], &rows);
        assert_eq!((t.groups[0][0], t.groups[0][2]), (10.0, 5.0));
        assert!(t.groups[0][1].is_nan() && t.sultan[1].is_nan());
        assert_eq!(t.groups[1][2], 5.0);
        assert_eq!(t.groups[2][2], -10.0);
        assert_eq!(t.sultan_codes, [("AK".to_string(), 5.0), ("YP".to_string(), 5.0)]);
        assert_eq!(t.sultan[2], 10.0);
    }
}
