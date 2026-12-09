# vektor-gauss-rs

Porting Vektor Gauss to Rust (v2). Start with `AGENTS.md`. Design: `docs/spec/RUST-DESIGN.md`; current state and open decisions: `docs/STATUS.md`; plan: `docs/ROADMAP.md`; map of all documents: `docs/INDEX.md`.
Production stays Python (`vektor-gauss-idx`); nothing here writes to a database, VPS or feed.

## Status (9 December 2026)

Stages 1 to 3b are done: broker scoring, components and tags, loaders (`vg-db`), the technical and setup layers, and the frequency count
of arms A, B, C. Rust matches Python on random cases and on 16 real sessions (13,306 ticker-sessions, 42 columns, all tags). Parameters
of the technical and setup layers are proposals, not frozen. Not built: exit after trigger (D.5), the v2 schema, the daily recorder.

## Map

| Folder | What it is |
|---|---|
| `crates/vg-core` | pure logic: scoring, components, tags, technical indicators, setup (see its README) |
| `crates/vg-db` | read-only loaders: the SQL of production `compute_day`, a `Source` trait, `PgSource` |
| `sql/` | read-only exports from production, one file per purpose (header says what it feeds) |
| `parity/` | Python-versus-Rust comparison and fixture generators |
| `studies/` | analysis scripts on exported data (results are written up in `docs/studies/`) |
| `spikes/` | closed experiments: `idx` (403 from Cloudflare), `pdf` (disclosure PDFs, passed on 2 samples) |
| `docs/` | all project documents (spec, studies, registry, status, roadmap, decisions); search them with `python3 tools/kb.py search "..."` |
| `data/` | data policy and `MANIFEST.tsv`; the data itself is outside the repo |

## Commands

```bash
cargo test
cargo clippy --all-targets -- -D warnings
# frequency count of arms A, B, C from an export (see data/README.md for where the file is)
zcat ~/vg-data/freq_prices_1100s.tsv.gz | cargo run --release -p vg-core --example freq_count -- - 938
# Python versus Rust on random inputs (needs psycopg; no database is used)
cd parity && cargo build --release && PYTHONPATH=../../vektor-gauss-idx/src python3 compare.py 20000 1
```
