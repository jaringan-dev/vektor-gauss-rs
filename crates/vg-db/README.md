# vg-db

Read-only loading of what `vg-core` needs, using the SQL of production `compute_day`. Every query returns text cells; `Source` is the trait,
`PgSource` talks the Postgres simple-query protocol. `PgSource` has not yet run against a live database (the VPS refuses port forwarding):
`tests/live_parity.rs` runs the same SQL through `psql` over ssh instead. Run it only with the owner's read-only access (see `../../CLAUDE.md`).
