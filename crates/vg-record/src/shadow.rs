//! Stage 6 shadow compute: the row that `vg-record shadow` writes to `v2.shadow_runs` (sql/v2_shadow_schema.sql).
//! The comparison itself is `vg_db::shadow`; this module only turns its outcome into a status and one INSERT, so both are tested without a database.

use vg_core::Date;
use vg_db::shadow::Outcome;

use crate::BINARY_VERSION;

/// Longest `detail` the table accepts (its CHECK), in characters.
pub const DETAIL_MAX: usize = 8000;
/// Longest `reason`, in characters.
pub const REASON_MAX: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Rust and Python agree on every compared cell and tag.
    Same,
    /// At least one cell, ticker or tag differs.
    Different,
    /// Not compared: Python had not stored the session by the deadline.
    Skipped,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Same => "same",
            Self::Different => "different",
            Self::Skipped => "skipped",
        }
    }
}

pub fn status_of(o: &Outcome) -> Status {
    if o.is_same() {
        Status::Same
    } else {
        Status::Different
    }
}

fn cut(text: &str, max: usize) -> String {
    text.chars().take(max).collect::<String>().replace('\'', "''")
}

/// One row in `v2.shadow_runs`. `started_rfc` comes from the database clock (as in `run_sql`); `detail` lists the differences, cut to 8000 characters.
pub fn shadow_sql(session: Date, started_rfc: &str, status: Status, reason: Option<&str>, o: &Outcome) -> String {
    let started: String = started_rfc
        .chars()
        .filter(|c| c.is_ascii_digit() || "-:. +TZ".contains(*c))
        .collect();
    let reason = reason.map_or("NULL".into(), |r| format!("'{}'", cut(r, REASON_MAX)));
    let detail = if o.differences.is_empty() {
        "NULL".to_string()
    } else {
        format!("'{}'", cut(&o.differences.join("\n"), DETAIL_MAX))
    };
    format!(
        "INSERT INTO v2.shadow_runs (session_date, started_at, status, reason, tickers_rust, tickers_python, cells_compared, cells_different, tag_diffs, detail, binary_version) \
         VALUES (DATE '{:04}-{:02}-{:02}', '{started}', '{}', {reason}, {}, {}, {}, {}, {}, {detail}, '{BINARY_VERSION}');\n",
        session.year,
        session.month,
        session.day,
        status.as_str(),
        o.tickers_rust,
        o.tickers_python,
        o.cells_compared,
        o.cells_different,
        o.tag_diffs
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcome(different: usize, tags: usize, lines: &[&str]) -> Outcome {
        Outcome {
            tickers_rust: 834,
            tickers_python: 834,
            cells_compared: 40866,
            cells_different: different,
            tag_diffs: tags,
            differences: lines.iter().map(ToString::to_string).collect(),
        }
    }

    #[test]
    fn status_follows_cells_and_tags() {
        assert_eq!(status_of(&outcome(0, 0, &[])), Status::Same);
        assert_eq!(status_of(&outcome(1, 0, &["x"])), Status::Different);
        assert_eq!(
            status_of(&outcome(0, 1, &["x"])),
            Status::Different,
            "a tag difference alone is a difference"
        );
    }

    #[test]
    fn same_row_has_no_detail_and_the_counts() {
        let sql = shadow_sql(
            Date::new(2026, 12, 11),
            "2026-12-11 21:30:05.1+07",
            Status::Same,
            None,
            &outcome(0, 0, &[]),
        );
        assert!(sql.starts_with("INSERT INTO v2.shadow_runs ("));
        assert!(
            sql.contains(
                "VALUES (DATE '2026-12-11', '2026-12-11 21:30:05.1+07', 'same', NULL, 834, 834, 40866, 0, 0, NULL, '"
            ),
            "{sql}"
        );
        assert!(sql.ends_with(");\n"));
        assert_eq!(sql.matches(';').count(), 1);
    }

    #[test]
    fn quotes_are_escaped_and_long_text_is_cut_to_what_the_table_accepts() {
        let long = "x".repeat(9000);
        let o = outcome(2, 0, &["A: it's", &long]);
        let sql = shadow_sql(
            Date::new(2026, 12, 11),
            "2026-12-11 21:30:05",
            Status::Different,
            Some("o'clock"),
            &o,
        );
        assert!(sql.contains("'o''clock'"));
        assert!(sql.contains("A: it''s"));
        let detail = sql
            .split("'different', 'o''clock', 834, 834, 40866, 2, 0, '")
            .nth(1)
            .expect("detail present");
        let detail = detail.rsplit_once("', '").expect("version follows").0;
        assert_eq!(
            detail.chars().count(),
            DETAIL_MAX + 1,
            "8000 characters; the one quote of 'it''s' adds one"
        );
        let reason = shadow_sql(
            Date::new(2026, 12, 11),
            "t",
            Status::Skipped,
            Some(&"r".repeat(300)),
            &outcome(0, 0, &[]),
        );
        assert!(reason.contains(&format!("'{}'", "r".repeat(REASON_MAX))));
    }

    #[test]
    fn the_start_time_cannot_carry_sql() {
        let sql = shadow_sql(
            Date::new(2026, 12, 11),
            "2026-12-11'); DROP TABLE x; --",
            Status::Same,
            None,
            &outcome(0, 0, &[]),
        );
        assert!(!sql.contains("DROP"), "{sql}");
    }
}
