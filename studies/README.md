# studies

Analysis scripts on exported data (data in `VG_DATA_DIR`, default `~/vg-data`; see `../data/README.md`). Results are written up in the repo `idx`
(`V2-STUDI-*.md`, `V2-FREKUENSI-ABC.md`), not here. Rules: 2023-2024 only until parameters are frozen (2025+ is sealed, drop it at load time);
no tuning of parameters on data that is later used as evidence. Setup: `python3 -m venv .venv && .venv/bin/pip install -r requirements.txt`.

| Script | Question |
|---|---|
| `broker_levels_2023_2024.py` | ladder depth and coverage, recomputed versus stored `bpi3`, distribution of `bpi3` |
| `flow_windows_2023_2024.py` | flow over 1, 3 and 5 sessions per ticker-day, with the production `window_score` (input of `return_study`) |
| `check_returns_2023_2024.py` | independent pandas check of the universe 5-session return used by `examples/return_study.rs` |
