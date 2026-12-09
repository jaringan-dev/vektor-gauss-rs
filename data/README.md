# data

The data is NOT in this repo. Default location: `~/vg-data/` (override with `VG_DATA_DIR`). The repo keeps only how to rebuild each file
(`../sql/`) and what it should look like (`MANIFEST.tsv`: sha256, rows, size, date, source SQL).

- Exports are read-only from production (ssh + psql, `READ ONLY`, `SET LOCAL ROLE vg_ro`, `ROLLBACK`); the SQL file header names its consumer.
- Format: TSV, gzip when large. If a file passes about 1 GB, move to Parquet (zstd) as a separate step.
- A new export gets a SQL file in `../sql/` and one line in `MANIFEST.tsv`. Verify a file with `sha256sum` against the manifest.
- Tests that need data: `real_tags.rs` reads `VG_REAL_TAGS=~/vg-data/parity_tags_20s.prepared.json`.
- `.githooks/pre-commit` refuses data files and anything over 1 MB. Enable once: `git config core.hooksPath .githooks`.
