//! System, tab Pipeline: how each stage of the nightly batch ended, and how many feed calls were made per day. Read from the
//! `run_log` and `feed_call_log` tables of the production database. Only the status and the row count of a stage are read, never
//! its error text, which can name hosts or paths. Dates after today are left out: one stage (`collect_corpactions`) logs a period end.
//! Pure: `build` takes rows, the page does the escaping.

use std::collections::BTreeMap;

/// Batch dates shown, newest first.
pub const DATES: usize = 5;
/// Feed days shown, newest first.
pub const FEED_DAYS: usize = 10;

/// One `run_log` row, in the order the stages ran (oldest first).
#[derive(Clone)]
pub struct RunRow {
    pub date: String,
    pub phase: String,
    pub status: String,
    pub rows: String,
}

/// What a stage did on one batch date: the last log line wins, and how many lines there were.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub status: String,
    pub rows: String,
    pub attempts: usize,
}

pub struct Stage {
    pub phase: String,
    /// One per entry of `Pipeline::dates`; `None` when the stage did not run that day.
    pub cells: Vec<Option<Outcome>>,
}

pub struct FeedDay {
    pub day: String,
    pub calls: String,
    pub failed: String,
    pub commands: String,
}

pub struct Pipeline {
    /// Newest first.
    pub dates: Vec<String>,
    pub stages: Vec<Stage>,
    pub feed: Vec<FeedDay>,
}

/// A stage that ended badly. `partial`, `deferred`, `skipped` and `no_data` are told apart from a failure, not counted as one.
pub fn is_bad(status: &str) -> bool {
    matches!(status, "error" | "blocked")
}

pub fn build(runs: &[RunRow], feed: Vec<FeedDay>) -> Pipeline {
    let mut dates: Vec<String> = runs.iter().map(|r| r.date.clone()).collect();
    dates.sort();
    dates.dedup();
    dates.reverse();
    dates.truncate(DATES);
    let mut by_phase: BTreeMap<&str, Vec<Option<Outcome>>> = BTreeMap::new();
    for r in runs {
        let Some(col) = dates.iter().position(|d| *d == r.date) else {
            continue;
        };
        let cells = by_phase
            .entry(r.phase.as_str())
            .or_insert_with(|| vec![None; dates.len()]);
        let attempts = cells[col].as_ref().map_or(0, |o| o.attempts) + 1;
        cells[col] = Some(Outcome {
            status: r.status.clone(),
            rows: r.rows.clone(),
            attempts,
        });
    }
    Pipeline {
        dates,
        stages: by_phase
            .into_iter()
            .map(|(phase, cells)| Stage {
                phase: phase.to_string(),
                cells,
            })
            .collect(),
        feed,
    }
}

impl Pipeline {
    /// (stages that ran on date column `i`, of them ended badly)
    pub fn counts_at(&self, i: usize) -> (usize, usize) {
        let ran: Vec<&Outcome> = self.stages.iter().filter_map(|s| s.cells.get(i)?.as_ref()).collect();
        (ran.len(), ran.iter().filter(|o| is_bad(&o.status)).count())
    }

    /// The newest date whose batch is complete enough to summarise: at least half as many stages as the fullest date. The newest date is
    /// often only the 00:10 job early in the day, and "1 stage, 0 failed" there would read as a clean run.
    pub fn reference(&self) -> Option<usize> {
        let most = (0..self.dates.len()).map(|i| self.counts_at(i).0).max()?;
        (0..self.dates.len()).find(|&i| self.counts_at(i).0 * 2 >= most && most > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(date: &str, phase: &str, status: &str, rows: &str) -> RunRow {
        RunRow {
            date: date.into(),
            phase: phase.into(),
            status: status.into(),
            rows: rows.into(),
        }
    }

    #[test]
    fn last_attempt_wins_and_attempts_are_counted() {
        let p = build(
            &[
                run("2026-12-10", "collect", "error", "0"),
                run("2026-12-10", "collect", "ok", "446"),
                run("2026-12-11", "collect", "ok", "480"),
            ],
            vec![],
        );
        assert_eq!(p.dates, ["2026-12-11", "2026-12-10"]);
        let c = &p.stages[0].cells;
        assert_eq!(c[0].as_ref().unwrap().attempts, 1);
        assert_eq!(
            c[1],
            Some(Outcome {
                status: "ok".into(),
                rows: "446".into(),
                attempts: 2
            })
        );
    }

    #[test]
    fn a_stage_missing_on_a_day_is_none_and_old_dates_are_cut() {
        let mut runs: Vec<RunRow> = (1..=7).map(|d| run(&format!("2026-12-0{d}"), "a", "ok", "1")).collect();
        runs.push(run("2026-12-07", "b", "ok", "1"));
        let p = build(&runs, vec![]);
        assert_eq!(p.dates.len(), DATES);
        assert_eq!(p.dates[0], "2026-12-07");
        let b = p.stages.iter().find(|s| s.phase == "b").unwrap();
        assert!(b.cells[0].is_some() && b.cells[1..].iter().all(Option::is_none));
    }

    #[test]
    fn only_error_and_blocked_count_as_bad() {
        let p = build(
            &[
                run("2026-12-11", "a", "ok", "1"),
                run("2026-12-11", "b", "error", "0"),
                run("2026-12-11", "c", "blocked", "0"),
                run("2026-12-11", "d", "no_data", "0"),
                run("2026-12-11", "e", "partial", "3"),
                run("2026-12-10", "f", "error", "0"),
            ],
            vec![],
        );
        assert_eq!(p.counts_at(0), (5, 2));
        assert!(!is_bad("skipped") && !is_bad("deferred"));
    }

    #[test]
    fn a_thin_newest_date_is_skipped_for_the_summary() {
        let mut runs: Vec<RunRow> = (0..10)
            .map(|i| run("2026-12-11", &format!("s{i}"), "ok", "1"))
            .collect();
        runs.push(run("2026-12-12", "s0", "ok", "0"));
        let p = build(&runs, vec![]);
        assert_eq!(p.dates[0], "2026-12-12");
        assert_eq!(p.reference(), Some(1), "1 of 10 stages is not a finished batch");
        let mut full = runs.clone();
        full.extend((1..6).map(|i| run("2026-12-12", &format!("s{i}"), "ok", "1")));
        assert_eq!(build(&full, vec![]).reference(), Some(0), "6 of 10 is enough");
    }

    #[test]
    fn empty_log_gives_an_empty_page_model() {
        let p = build(&[], vec![]);
        assert!(p.dates.is_empty() && p.stages.is_empty());
        assert_eq!(p.counts_at(0), (0, 0));
        assert_eq!(p.reference(), None);
    }
}
