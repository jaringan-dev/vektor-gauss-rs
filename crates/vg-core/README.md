# vg-core

Pure logic, no I/O. Input rows in, results out. Section letters refer to `V2-ALGORITHMS.md` in the repo `idx`.

| `src/` | Contents |
|---|---|
| `contracts/` | input and output row types (`Bar`, `truthy`, signals) |
| `concentration/` | BPI (bandar power index) |
| `orderflow/` | HAKA/HAKI aggressor measures |
| `cohort/` | broker lists, exact bounds, retail divergence, KSEI and broker metrics |
| `ownership/`, `disclosure/` | holder and disclosure metrics |
| `components/` | `compute_components` and the `apply_*` steps |
| `tags/` | `classify` (40 tags) |
| `anomaly/` | wash detection |
| `technical/` | section C: adjusted prices, EMA, ATR, squeeze, breakout, regime; `TechParams` (default = the proposal) |
| `setup/` | section D: flow state, status, entry zone with IDX tick sizes, trigger, arms A/B/C |
| `session.rs` | `evaluate_ticker`: one ticker-session end to end |
| `params.rs` | constants copied from production (do not edit without the owner) |

Tests (`tests/`): `*_parity.rs` use fixtures written by `../../parity/*_gen.py` (ignored by git; a missing fixture prints `SKIPPED`),
`real_tags.rs` needs `VG_REAL_TAGS` (see `../../data/README.md`), `technical.rs`/`setup.rs` are hand-worked cases.
Examples: `examples/freq_count.rs` (frequency of arms A, B, C; no returns) and `examples/return_study.rs` (2023-2024 return study, 7 variants; 2025+ is dropped at load time).
