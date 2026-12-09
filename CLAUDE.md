# vektor-gauss-rs

Rust rewrite (v2) of the IDX stock-analysis system. Production is the Python repo `vektor-gauss-idx` (read only). The v2 documents live in
the repo `idx` (a sibling folder): that is the single source of truth for what to build and why.

## Read in this order
1. `../idx/V2-PROGRESS.md`: where we are, open decisions, how to resume.
2. `../idx/V2-RUST-DESIGN.md` section 3.1 (folder design) and `../idx/V2-ALGORITHMS.md` (technical, setup, evaluation).
3. `crates/vg-core/README.md` (module map), then the code.

## Map
`crates/vg-core` pure logic (no I/O) · `crates/vg-db` read-only loaders · `sql/` read-only exports (one file per purpose) ·
`parity/` Python-versus-Rust comparison · `studies/` analysis scripts on exported data · `spikes/` closed experiments ·
`data/` data policy and `MANIFEST.tsv` (the data itself lives outside the repo, in `~/vg-data/`).

## Hard rules (owner decisions)
- Production `vektor-gauss-idx` is read only. Do not change its engine, ruleset or tags before the forward evaluation (15 Feb / 1 Mar 2027).
- Database access is read only through ssh + psql: `READ ONLY` transaction, `SET LOCAL ROLE vg_ro`, `ROLLBACK`. No port forwarding.
- Production data is never committed (`.githooks/pre-commit` refuses it; see `data/README.md`).
- Study periods: 2023-2024 is for exploration; **2025 to December 2026 is sealed** (do not look at returns there) until the parameters are frozen.
- File and folder names in English; documents may be Indonesian. Reply to the owner in Indonesian, short, result first.
- Push to GitHub only when asked. Parameters are proposals until frozen (version number + hash).

## Commands
`cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test`. Enable the hook once: `git config core.hooksPath .githooks`.
