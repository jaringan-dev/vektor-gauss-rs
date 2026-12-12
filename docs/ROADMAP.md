---
id: roadmap
title: "Roadmap v2: tahap, tonggak, dan ketergantungan"
type: roadmap
status: current
updated: 2026-12-12
stage: all
tags: [roadmap, stages, milestones, M1, M2, M3, M4, M5, M6, M7, dependencies]
aliases: []
supersedes: []
---

# Roadmap v2

Roadmap ini menurunkan tahap dari [RUST-DESIGN](spec/RUST-DESIGN.md) bagian 6 dan tonggak dari [PRD](spec/PRD.md) bagian 7. Status sekarang ada di [STATUS](STATUS.md). Estimasi diberi label "estimasi", bukan janji.

## Tahap dan tonggak

Tabel ini memuat tahap 0 sampai 7 proyek Vektor Gauss v2 (Rust), kriteria lulusnya, dan statusnya per 2026-12-09.

| Tahap | Isi | Lulus bila | Tonggak | Status |
|---|---|---|---|---|
| 0 | Ukur kecepatan Python; uji IDX dan PDF dari Rust | Angka dan hasil tercatat | M1 | 0a PDF lulus pada 2 contoh; **0b IDX dari Rust gagal (403 Cloudflare)**; 0c ukur kecepatan **selesai 2026-12-12** ([RUST-DESIGN bagian 1a](spec/RUST-DESIGN.md)): compute 10 sampai 15 detik per putaran dari EOD 18 sampai 25 menit, jadi waktu habis di pengambilan data, bukan hitungan |
| 1 | `vg-core`: scoring dan batas pasti broker | Setara Python | M2 (sebagian) | Selesai |
| 2 | `vg-core` komponen dan tag; `vg-db` baca | Sama dengan Python pada >= 20 sesi asli | M2 | Selesai: 16 sesi persis, 4 sesi beda dengan sebab terjelaskan. `PgSource` belum pernah jalan di DB hidup |
| 3 | `technical` dan `setup`; frekuensi A/B/C; pembekuan | Test per rumus; parameter beku | M3 | Selesai: parameter 2.0.0 beku |
| 3d | Uji retrospektif tersegel | Status bukti tercatat | M4 (sebagian) | Selesai satu kali: `Inconclusive` |
| 4 | Skema `v2`, perekam harian forward, D.5 keluar, `/eval` | Sinyal dicatat pada harinya | M4 | **Selesai** 2026-12-10: sesi 2026-12-10 dicatat pukul 20:00 pada harinya (830 saham, semua `forward`), tidak ada sesi terlewat sejak 2026-12-09 |
| 5 | `vg-web`, mulai dari `/stock` | Angka flow sama dengan Python (hanya yang punya padanan); halaman setup jalan | M5 | **Dimulai 2026-12-10, peta 8 halaman selesai dan terpasang di VPS 2026-12-12** ([D-021](DECISIONS.md#d-021-lingkungan-lokal-sandbox-dan-vg-web-v0-baca-saja-hanya-loopback-bukan-bukti), [D-022](DECISIONS.md#d-022-akses-ke-vg-web-di-vps-terowongan-ssh), [PAGES-PLAN](spec/PAGES-PLAN.md)): Today, Setups, Stock, Screener, Market, Brokers, Evidence, System, plus `/help` dan `/search`; baca-saja, loopback, dibuka lewat terowongan ssh, tanpa layar login. Tersisa: tampilan Running trade langsung (tahap 6, perekam milik Python) |
| 6 | `vg-sources`, `vg-cli`, EOD bayangan | Hasil sama selama >= 20 hari bursa | M6 | Belum; di sini `PgSource` pertama dijalankan di VPS |
| 7 | Penggantian Python | Sesudah 2027-03-01, keputusan pemilik, amandemen register | M7 | Belum |

Bukti per tahap: tahap 2 di [LOG](LOG.md) (entri 2.2b dan 2.2c); tahap 3 di [FREQUENCY-ABC](studies/FREQUENCY-ABC.md), [FREEZE-1](registry/FREEZE-1.md), [SEALED-TEST-1](registry/SEALED-TEST-1.md).

## Tahap 4 rinci

Tahap 4 membangun perekam sinyal forward dan bagian evaluasi, karena uji forward tidak punya arti tanpa catatan harian.

- Skema `v2` di database yang sama (keputusan P3, [D-003](DECISIONS.md#d-003-skema-database-sama-hasil-v2-ke-skema-v2)): izin tulis diberikan dengan lingkup sempit di [D-019](DECISIONS.md#d-019-perekam-harian-v2-menulis-ke-skema-v2-di-db-produksi-lewat-role-vg_v2-dijalankan-timer-di-vps); teks DDL di `sql/v2_schema.sql`, belum dijalankan.
- Perekam harian: hitung lengan A/B/C dengan parameter 2.0.0 dari data tersimpan, simpan dengan cap waktu. Sampai ini jadi, sinyal forward hanya bisa direkonstruksi dari data tersimpan.
- D.5 (keluar setelah trigger) belum dibangun; zona dan trigger (D.3, D.4) dibeku tetapi belum diuji.
- Panel `/eval` untuk lengan A/B/C.

## Jalur data forward

Jalur ini menjelaskan berapa lama uji forward butuh sampel. Laju sinyal B (PRIME) terukur 0,38 per hari (2023 sampai 2026), 0,42 (2023-2024), dan 0,33 (2025-2026). Syarat 300 sinyal dan 60 hari ([ALGORITHMS](spec/ALGORITHMS.md) F.2) butuh sekitar 710 sampai 910 hari bursa, kira-kira 2,9 sampai 3,7 tahun (estimasi, 245 hari bursa per tahun). Forward dimulai sesudah 2026-12-09.

## Ketergantungan pada produksi

Produksi Python di repo `vektor-gauss-idx` tetap berjalan dan tidak dikerjakan lagi. Peran yang tersisa: (1) sumber data harian (harga, tangga broker, feed arjum) karena pengambilan IDX tetap Python; (2) acuan paritas baca-saja untuk `parity/`. Asumsi ini perlu konfirmasi pemilik ([STATUS](STATUS.md), butir 5); bila produksi dihentikan, tahap 6 dan 7 berubah total.

## Gerbang mutu

Gerbang mutu adalah pemeriksaan yang harus lulus sebelum commit atau tahap dinyatakan selesai: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (termasuk `tests/frozen.rs`), `sha256sum -c freeze/v2.0.0.sha256`, dan `python3 tools/kb.py lint`. Tahap hanya "selesai" bila ada bukti yang bisa dijalankan ulang, bukan klaim.
