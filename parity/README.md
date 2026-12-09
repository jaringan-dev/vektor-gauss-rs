# parity

Python (production, read only) versus Rust. Run scripts with `PYTHONPATH=../../vektor-gauss-idx/src` and a venv that has the production dependencies.

| File | Purpose |
|---|---|
| `compare.py`, `src/main.rs` | 40,000 random scoring cases, Python versus the Rust binary |
| `real.py` | the same on exported real rows (`sql/parity_scoring_20s.sql`) |
| `tags_gen.py`, `loaders_gen.py` | write `crates/vg-core/tests/fixtures/*_parity.json` from production Python |
| `ta_gen.py` | independent plain-Python reference for section C (no production code) |
| `tags_real.py` | prepares `sql/parity_tags_20s.sql` rows for `tests/real_tags.rs` |

`record_vs_freq_count.sh` (arms A/B/C of `vg-record` against `freq_count`, 938 days) and `eval_vs_final_test.sh` (evaluation tables of `vg-record eval --explore` against the frozen `final_test`, 2023-2024 only) both print `PARITY OK`.
