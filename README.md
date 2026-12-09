# vektor-gauss-rs

Porting Vektor Gauss ke Rust. Rancangan: `V2-RUST-DESIGN.md` di repo `idx`. Produksi tetap Python
(`vektor-gauss-idx`); kode di sini tidak membaca database, VPS, atau feed.

## Status

Tahap 1 (`crates/vg-core`: batas pasti broker dan scoring, diturunkan dari `vektor-gauss-idx@1f8c4c8`).

Tahap 1 lulus pada 9 Desember 2026 (rustc 1.100.1): 25 test, `clippy` tanpa peringatan, dan 40.000 kasus acak
tanpa beda dengan Python (`parity/compare.py`). Pada data pasar asli (11 November s/d 8 Desember 2026, 20 sesi,
18.894 saham-hari) Rust dan Python juga tanpa beda (`parity/export.sql`, lalu `parity/real.py`).

```bash
cargo test
cargo clippy --all-targets -- -D warnings

# banding dengan Python (perlu psycopg terpasang; tidak memakai database)
cd parity && cargo build --release && PYTHONPATH=../../vektor-gauss-idx/src python3 compare.py 20000 1
```

Susunan `crates/vg-core/src/`: `contracts/` (baris masukan dan hasil), `concentration/` (BPI), `orderflow/` (HAKA/HAKI),
`cohort/` (daftar broker, rentang pasti, divergensi ritel). `lib.rs` memuat `evaluate_session`. Susunan lengkap yang
dituju ada di `V2-RUST-DESIGN.md` bagian 3.1.

Memakai nama dari rancangan: `SessionMarketContext`, `BrokerFlowInput`, `DoneLevelInput`, `evaluate_session`.
Ditambah `BrokerLevelInput` (tangga broker). `BrokerCategory` belum dibuat: scoring hanya memakai daftar kode.
