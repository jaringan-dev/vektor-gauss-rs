use postgres::{Client, NoTls, SimpleQueryMessage};

use crate::{DbError, Rows, Source};

/// A read-only Postgres session. Connect as the `vg_ro` role; the transaction is also declared read-only here.
pub struct PgSource {
    client: Client,
}

impl PgSource {
    /// `url` is a libpq URL. No TLS: meant for the local socket or loopback on the server itself.
    pub fn connect(url: &str) -> Result<Self, DbError> {
        let mut client = Client::connect(url, NoTls).map_err(|e| DbError::Source(e.to_string()))?;
        client
            .batch_execute(
                "BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout = '120s'",
            )
            .map_err(|e| DbError::Source(e.to_string()))?;
        Ok(Self { client })
    }
}

impl Source for PgSource {
    fn query(&mut self, sql: &str) -> Result<Rows, DbError> {
        let messages = self
            .client
            .simple_query(sql)
            .map_err(|e| DbError::Source(e.to_string()))?;
        Ok(messages
            .into_iter()
            .filter_map(|m| match m {
                SimpleQueryMessage::Row(r) => Some((0..r.len()).map(|i| r.get(i).map(str::to_string)).collect()),
                _ => None,
            })
            .collect())
    }
}
