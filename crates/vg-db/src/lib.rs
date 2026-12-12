//! Read-only loading of the rows `vg-core` needs, with the SQL of Python's `compute_day` and its loaders.
//!
//! Every query selects its columns as text (`::text`, `::float8`), so a [`Source`] only has to return text cells.
//! [`PgSource`] does that with the Postgres simple-query protocol; tests can feed the same SQL through `psql`.
//! Nothing here writes: the session is opened read-only.

mod load;
mod pg;
pub mod queries;
pub mod rows;
pub mod shadow;

pub use load::{load_session, SessionData};
pub use pg::PgSource;

/// Text cells of the rows a query returned; `None` is SQL NULL.
pub type Rows = Vec<Vec<Option<String>>>;

#[derive(Debug)]
pub enum DbError {
    /// The database refused or failed a statement.
    Source(String),
    /// A cell was not what the query promised.
    Parse(String),
    /// The session is not in `trading_calendar`.
    NotATradingDay(vg_core::Date),
}

impl std::fmt::Display for DbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DbError::Source(s) => write!(f, "database: {s}"),
            DbError::Parse(s) => write!(f, "unexpected data: {s}"),
            DbError::NotATradingDay(d) => {
                write!(f, "{}-{:02}-{:02} is not in trading_calendar", d.year, d.month, d.day)
            }
        }
    }
}

impl std::error::Error for DbError {}

/// Anything that can run one read-only SQL statement and return its rows as text.
pub trait Source {
    fn query(&mut self, sql: &str) -> Result<Rows, DbError>;
}
