# vg-record

The daily forward recorder and the evaluation of what it recorded (stage 4, decision D-019 and D-020 in `../../docs/DECISIONS.md`).

| Command | What it does | Writes |
|---|---|---|
| `record [--date D] [--dry-run]` | one attempt for a session: waits for complete data (`gate.rs`), computes arms A/B/C and the entry zone with the frozen 2.0.0 code, writes one transaction | schema `v2` only, role `vg_v2` |
| `parity --tsv FILE\|-` | per-day arm counts from an export; compared with `examples/freq_count.rs` by `../../parity/record_vs_freq_count.sh` | nothing |
| `eval --tsv FILE` | forward evaluation (F.1, F.2) of the recorded rows from `../../sql/forward_export.sql`; refuses until `docs/registry/FORWARD-QUESTIONS-1.md` carries the owner's approval line; withholds returns until B has 300 signals and 60 days | nothing |
| `eval --explore --tsv FILE\|- --from D --to D` | the same measurement on exploration data before 2025; never loads the sealed period; compared with `final_test` by `../../parity/eval_vs_final_test.sh` | nothing |

Environment (never in the repository): `VG_RO_URL` (role `vg_rec_ro`, reads), `VG_V2_URL` (role `vg_v2`, writes). Deployed on the VPS by `../../deploy/` (systemd timer).
Modules: `compute` (rows), `gate` (completeness), `sqlgen` (SQL text), `eval` (F.2 measurement), `d5` (D.4/D.5 life of a setup, descriptive), `export` (TSV reader).
