//! Evidence page: how far the forward record of arms A, B, C is from the minimum sample. Counts only, never a return figure (the figures are
//! held by `vg-record eval` until the F.2 minimum is met).

/// One recorded session of `v2.setup_snapshot`; `evidence` is `forward` or `late` (set by the database).
pub struct Recorded {
    pub session: String,
    pub evidence: String,
    pub tickers: usize,
    pub a: usize,
    pub b: usize,
    pub c: usize,
}

#[derive(Debug, Default, PartialEq)]
pub struct Progress {
    pub forward_sessions: usize,
    /// Sessions written too late to count; they are not filled in afterwards.
    pub late_sessions: usize,
    pub a: usize,
    pub b: usize,
    pub c: usize,
    /// Forward sessions with at least one B signal.
    pub b_days: usize,
}

pub fn progress(rows: &[Recorded]) -> Progress {
    let mut p = Progress::default();
    for r in rows {
        if r.evidence != "forward" {
            p.late_sessions += 1;
            continue;
        }
        p.forward_sessions += 1;
        p.a += r.a;
        p.b += r.b;
        p.c += r.c;
        p.b_days += usize::from(r.b > 0);
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_forward_sessions_count() {
        let r = |evidence: &str, b: usize| Recorded {
            session: "2026-12-09".into(),
            evidence: evidence.into(),
            tickers: 9,
            a: 3,
            b,
            c: 1,
        };
        let p = progress(&[r("forward", 2), r("forward", 0), r("late", 5)]);
        assert_eq!(
            p,
            Progress {
                forward_sessions: 2,
                late_sessions: 1,
                a: 6,
                b: 2,
                c: 2,
                b_days: 1
            }
        );
    }
}
