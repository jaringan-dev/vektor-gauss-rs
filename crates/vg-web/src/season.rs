//! Stock tab "Seasonality": how often each weekday and calendar month closed up, and the plain mean return (production `vg/season.py`).
//! One difference on purpose: production drops the days around a share-count change and then takes a return across the hole, which counts a
//! stock split as a fall (BBCA 2021-10-18: -79%). Here no return spans a dropped day.

pub const YEARS: [u32; 4] = [5, 10, 12, 15];
pub const THIN: usize = 5;
const WEEKDAYS: [&str; 5] = ["Mon", "Tue", "Wed", "Thu", "Fri"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub struct Close {
    pub date: String,
    /// 1 = Monday.
    pub weekday: u32,
    pub close: f64,
    /// Next to a share-count change: not used, and no return may cross it.
    pub excluded: bool,
}

pub struct Bucket {
    pub label: &'static str,
    pub n: usize,
    /// Fractions; None without observations.
    pub up: Option<f64>,
    pub down: Option<f64>,
    pub mean: Option<f64>,
}

pub struct Season {
    pub n_days: usize,
    /// First and last return date.
    pub span: Option<(String, String)>,
    pub weekdays: Vec<Bucket>,
    pub months: Vec<Bucket>,
}

pub fn clean_years(raw: Option<&str>) -> u32 {
    raw.and_then(|v| v.parse().ok())
        .filter(|y| YEARS.contains(y))
        .unwrap_or(YEARS[0])
}

fn bucket(label: &'static str, r: &[f64]) -> Bucket {
    let share = |n: usize| (!r.is_empty()).then(|| n as f64 / r.len() as f64);
    Bucket {
        label,
        n: r.len(),
        up: share(r.iter().filter(|v| **v > 0.0).count()),
        down: share(r.iter().filter(|v| **v < 0.0).count()),
        mean: (!r.is_empty()).then(|| r.iter().sum::<f64>() / r.len() as f64),
    }
}

/// `closes` oldest first.
pub fn season(closes: &[Close]) -> Season {
    let mut daily: Vec<(&Close, f64)> = Vec::new();
    let mut previous: Option<f64> = None;
    for c in closes {
        if c.excluded {
            previous = None;
            continue;
        }
        if let Some(p) = previous.filter(|p| *p > 0.0) {
            daily.push((c, c.close / p - 1.0));
        }
        previous = Some(c.close);
    }
    // compounded per calendar month; the first and last month are partial and dropped
    let mut months: Vec<(&str, f64)> = Vec::new();
    for (c, r) in &daily {
        let key = &c.date[..7];
        match months.last_mut() {
            Some(m) if m.0 == key => m.1 *= 1.0 + r,
            _ => months.push((key, 1.0 + r)),
        }
    }
    let whole: &[(&str, f64)] = if months.len() > 2 {
        &months[1..months.len() - 1]
    } else {
        &[]
    };
    let weekdays = (0..5)
        .map(|d| {
            bucket(
                WEEKDAYS[d],
                &daily
                    .iter()
                    .filter(|x| x.0.weekday == d as u32 + 1)
                    .map(|x| x.1)
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    let by_month = (0..12)
        .map(|i| {
            let r: Vec<f64> = whole
                .iter()
                .filter(|m| m.0[5..7].parse::<usize>() == Ok(i + 1))
                .map(|m| m.1 - 1.0)
                .collect();
            bucket(MONTHS[i], &r)
        })
        .collect();
    Season {
        n_days: daily.len(),
        span: daily
            .first()
            .zip(daily.last())
            .map(|(a, b)| (a.0.date.clone(), b.0.date.clone())),
        weekdays,
        months: by_month,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(date: &str, weekday: u32, close: f64, excluded: bool) -> Close {
        Close {
            date: date.into(),
            weekday,
            close,
            excluded,
        }
    }

    #[test]
    fn no_return_spans_a_dropped_day() {
        let s = season(&[
            c("2021-10-08", 5, 36450.0, false),
            c("2021-10-13", 3, 7525.0, true),
            c("2021-10-18", 1, 7525.0, false),
            c("2021-10-19", 2, 7600.0, false),
        ]);
        assert_eq!(s.n_days, 1);
        assert_eq!(s.weekdays[1].n, 1);
        assert_eq!(s.weekdays[0].n, 0);
    }

    #[test]
    fn months_compound_and_the_partial_ends_are_dropped() {
        let s = season(&[
            c("2026-01-29", 4, 100.0, false),
            c("2026-01-30", 5, 100.0, false),
            c("2026-02-02", 1, 110.0, false),
            c("2026-02-03", 2, 99.0, false),
            c("2026-03-02", 1, 99.0, false),
        ]);
        assert_eq!(s.months[1].n, 1);
        assert!((s.months[1].mean.unwrap() + 0.01).abs() < 1e-9);
        assert_eq!((s.months[0].n, s.months[2].n), (0, 0));
        assert_eq!(clean_years(Some("7")), 5);
        assert_eq!(clean_years(Some("12")), 12);
    }
}
