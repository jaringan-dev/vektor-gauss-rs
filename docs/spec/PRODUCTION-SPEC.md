---
id: spec-production
title: "Vektor Gauss Versi 2: spesifikasi"
type: spec
status: current
updated: 2026-12-09
stage: "0"
tags: [production python, specification, transition]
aliases: [V2-SPECIFICATION.md]
supersedes: []
---

# Vektor Gauss Versi 2: spesifikasi

> Catatan 2026-12-09: dipindah dari repo `idx` (nama lama `V2-SPECIFICATION.md`). Penyebutan repo `idx` dan folder `draft/` di bawah menggambarkan keadaan saat ditulis; dokumen v2 kini hidup di repo ini.

> Sejak 9 Desember 2026 dokumen ini hanya mengatur **produksi Python** selama transisi. Rancangan v2 (bandarmologi
> dan teknikal, zona dan trigger, Rust) ada di `docs/spec/PRD.md`, `docs/spec/ALGORITHMS.md`, dan `docs/spec/RUST-DESIGN.md`.

Ditulis 9 Desember 2026. Kode acuan: `vektor-gauss-idx` commit `1f8c4c8`. Selisih rinci antara draf lama dan kode ada di
`docs/spec/GAP-MATRIX.md`.

## 1. Kedudukan dokumen

Bila bertentangan, urutan yang menang:

1. `FORWARD-REGISTER.md`
2. `OBSERVATION-CHECKLIST.md`
3. `PRINSIP-DATA.md` dan `AGENTS.md`
4. Dokumen ini

Keempatnya (kecuali dokumen ini) ada di `vektor-gauss-idx`. Enam docx di `draft/` adalah **arsip**, bukan spesifikasi.

## 2. Keputusan pemilik (9 Des 2026)

| # | Keputusan |
|---|---|
| K1 | v2 dikerjakan di repo `idx`, dokumen dulu; kode tetap di `vektor-gauss-idx` |
| K2 | Sampai evaluasi forward pertama hanya dokumen dan UI |
| K3 | Asumsi: paket feed arjum diperpanjang (belum dikonfirmasi sudah dilakukan) |
| K4 | Roadmap "Round 4 / RIR-01..25" diarsipkan dan bukan gerbang. Gantinya cek fakta di §5 |
| K5 | Aturan statistik Pasal X diselaraskan ke register forward; uji sebelum 9 Nov ditandai terpisah |
| K6 | `draft/` tidak masuk commit pertama |

## 3. Pasal X: tata kelola kalkulasi (versi selaras)

### X.1 Prinsip dasar

Setiap angka adalah hasil hitungan deterministik atas data tersimpan, atau inferensi statistik yang terukur. Tanpa skor
komposit, tanpa model kotak hitam, tanpa perkiraan pengganti data kosong. Bahasa deskriptif, tanpa saran beli/jual.

### X.2 Ambang

- Ambang yang sudah berjalan (mis. `BPI_HIGH = 0.10`, `PRICE_FLAT_BAND = 0.02`) adalah **aturan beku** yang tercatat di
  `src/vg/ruleset.py`. Pasal ini tidak mengubahnya.
- Untuk tag baru: jendela, kuantil, dan normalisasi (mis. terhadap ADTV20) ditulis dalam pra-registrasi sebelum hasil
  dilihat. Tag baru baru boleh ditambahkan sesudah evaluasi pertama.
- Tidak dibuat register kedua. `rules_v2.toml` dan `CALIBRATION-REGISTRY.md` tidak dipakai.

### X.3 Fakta dan hipotesis

| Ukuran | Definisi | Kolom |
|---|---|---|
| BPI Top-N | (nilai beli gross N pembeli terbesar - nilai jual gross N penjual terbesar) / nilai transaksi hari itu | `bpi3`, `bpi5` |
| Overlap3 | Jumlah broker yang ada di top-3 pembeli dan top-3 penjual | `bpi_overlap3` |
| Porsi HAKA | HAKA / (HAKA + HAKI), papan reguler | `aggr_haka_share` |
| Rasio HAKA/HAKI | HAKA / HAKI | `aggr_ratio` |
| Net kelompok broker | Rentang pasti `[lo, hi]`, karena ladder hanya memuat 25 broker teratas | `retail_net_*`, `finst_net_*` |

Semua tag berstatus probation dengan bobot keputusan 0. `AKUM-NETRAL-WASH` sudah berjalan dan termasuk keluarga 17 tag.

### X.4 Standar validasi

Mengikuti `FORWARD-REGISTER.md` §3-§6, tanpa tambahan syarat untuk evaluasi pertama.

| Hal | Ketetapan |
|---|---|
| Entry | VWAP T+1 |
| Hasil utama | Return 5 sesi (sekunder 1 dan 10), disesuaikan harga acuan IDX dan dividen |
| Pembanding penentu (B2) | Rata-rata saham se-universe hari itu tanpa tag tersebut, dengan kelas arah harga 5 sesi yang sama |
| Biaya | Skenario B register: 0,4% + 1 tick/harga |
| Selang | Block bootstrap 95% atas hari, 2.000 ulangan |
| Uji ganda | Benjamini-Hochberg atas 17 tag, q < 0,10 |
| Sampel minimum | >= 300 sinyal **dan** >= 60 hari bersinyal; di bawah itu "Inconclusive" |

Nilai di draf lama (Open T+1, median Ukuran x Likuiditas, q <= 0,05, N 30/150) tidak dipakai. Uji baru sesudah evaluasi
pertama boleh memilih syarat lebih ketat dalam pra-registrasinya sendiri.

### X.5 Data kosong

Nilai yang tidak ada disimpan `NULL` dan ditampilkan N/A; tidak diisi 0, rata-rata, atau sesi sebelumnya.

Pengecualian yang diketahui, belum diperbaiki karena menyentuh perhitungan tag (terkunci): `engine/__init__.py:141`
(`nff_idr`), `:565`, `:590`, dan `engine/scoring.py:188`. Jumlah baris yang terkena **belum diukur** (§5).

## 4. Periode uji: mana yang forward, mana yang bukan

**9 November 2026 adalah batas bawah.** Tidak ada hasil sebelum tanggal itu yang boleh disebut forward. Uji yang
didaftarkan belakangan memakai jamnya sendiri yang lebih lambat.

### 4.1 Forward (prospektif)

| Uji | Hari sinyal sejak | Catatan |
|---|---|---|
| Keluarga 17 tag | 9 Nov 2026 | `VG_FORWARD_SINCE` = `FREEZE_SINCE`. Evaluasi paling awal 15 Feb 2027 |
| 9 dari 17 tag itu (amandemen A1) | baris dengan ruleset >= `2026-11-21.1` | Evaluasi paling awal 1 Mar 2027. Daftar: `ruleset.FORWARD_RESTARTS` |
| Retail flow mingguan | 18 Nov 2026 | `retail_research.py:36` |
| Area masuk asing 20 sesi | 20 Nov 2026 | `PRAREGISTRASI-UJI-ASING-20HARI-DRAF.md` |
| Jumlah pemegang saham | 23 Nov 2026 | `holders_research.py:64`; hanya bila in-sample lulus |
| IHSG H1 | 1 Des 2026 | `research/ihsg_flow/lib.py:28`; di luar keluarga 17 tag |

Sinyal keluarga 17 tag hanya dihitung bila tercatat di `signal_snapshot` sebelum 08:00 WIB hari berikutnya.

### 4.2 Bukan forward (wajib berlabel retrospektif atau in-sample)

| Hasil | Periode |
|---|---|
| Backfill tag (`backfill-wash`, `backfill-tags-v2`), `research`, `edge-inference`, `risk-eval` | Sebelum 9 Nov |
| Evaluasi K6 `eval --since 2026-09-04` (`ARSITEKTUR-DATA-v1.md` §10) | 4 Sep - 30 Okt; dihitung setelah harga diketahui |
| Uji SMC, zona harga, kelompok broker, uptrend | "Out of sample" sejak 2 Jan 2026, tetap retrospektif; uptrend memuat hari sampai 20 Nov |
| Uji IHSG asal | Pengembangan 2020-2025, holdout 2026 |

**Perangkap nama:** `FORWARD_SINCE = 2026-01-02` di `smc_research.py:36` (dipakai juga oleh uji kelompok broker dan
uptrend) dan `zones_research.py:32` adalah pemisah in/out-of-sample retrospektif, **bukan** jam forward.

## 5. Gerbang pengganti Round 4

| Cek | Cara | Status 9 Des |
|---|---|---|
| C1 test | `pytest -q tests` dan `ruff check --select E9,F63,F7,F82` dari klon sekali pakai | **Lulus**: 3.782 lulus, 1 dilewati (modul `mcp` tidak terpasang); ruff bersih. PC lokal, Python 3.14.4 |
| C2 nama kolom tanggal | `session_date` di `price_bars`, `broker_flows`, `broker_levels`, `done_by_price`, `signal_components`, `signal_log`, `signal_snapshot` | **Lulus** di `db/schema.sql`. `information_schema` produksi belum dicek |
| C3 audit data kosong | Query di bawah | **Belum dijalankan di produksi** (perlu izin). Sintaks teruji di database lokal yang kosong |
| C4 jam forward produksi | `VG_FORWARD_SINCE` di VPS = 2026-11-09 | Tercatat benar di catatan 6 Des; tidak dicek ulang |

```sql
BEGIN TRANSACTION READ ONLY;
SELECT 'price_bars' AS src, count(*) AS traded,
       count(*) FILTER (WHERE foreign_buy_vol IS NULL OR foreign_sell_vol IS NULL OR value IS NULL) AS empty
  FROM price_bars WHERE volume > 0;
SELECT 'broker_flows' AS src, count(*) AS total, count(*) FILTER (WHERE net_val IS NULL) AS empty FROM broker_flows;
SELECT 'broker_flows F' AS src, count(*) AS stock_days, count(*) FILTER (WHERE n_f = 0) AS no_foreign_row
  FROM (SELECT ticker, session_date, count(*) FILTER (WHERE side_flag = 'F') AS n_f
          FROM broker_flows GROUP BY 1, 2) t;
SELECT 'done_by_price' AS src, count(*) AS total, count(*) FILTER (WHERE qty IS NULL) AS empty FROM done_by_price;
ROLLBACK;
```

## 6. Daftar masalah

| ID | Masalah | Dasar | Boleh dikerjakan sekarang? |
|---|---|---|---|
| M1 | Data kosong diisi 0 (X.5) | Kode | Ukur saja; perbaikan terkunci |
| M2 | `broker_affiliation_groups` tidak dibaca, padahal diwajibkan `PRINSIP-DATA.md` C5 | Kode | Tidak (menyentuh perhitungan tag) |
| M3 | `PRINSIP-DATA.md` melarang Tier 3 untuk produksi, sementara feed arjum berlabel Tier 3 dipakai | Dokumen | Ya, usulan amandemen |
| M4 | Cadangan harga feed tidak mengisi saat IDX gagal | Catatan harian 9 Des; **belum diperiksa di kode** | Perlu keputusan pemilik: memengaruhi sinyal yang dibekukan |
| M5 | `CHECKPOINT.md` bagian atas berhenti di 20 Nov | Dokumen | Ya |
| M6 | Nama `FORWARD_SINCE` dipakai untuk dua arti (§4) | Kode | Dokumentasikan; ganti nama sesudah evaluasi |

## 7. Ruang lingkup v2 sebelum evaluasi forward

UI (dikerjakan di `vektor-gauss-idx`, satu perubahan per langkah, dengan test; deploy hanya dengan izin):

| ID | Pekerjaan | Selesai bila |
|---|---|---|
| U1 | Tabel 10 sesi di `/stock` memuat BPI, net ritel (rentang), dan porsi HAKA, sejajar dengan harga dan arus asing (tabel riwayat Broker scoring sudah memuat BPI dan HAKA tersendiri) | Sesi tanpa data tampil N/A; test gagal pada kode lama |
| U2 | Kolom divergensi ritel di `/` | `indeterminate` dan `NULL` tampil berbeda |
| U3 | Filter `schema:` di run log `/system` | Hanya baris berprefiks itu yang tampil |

Dokumen: usulan amandemen M3; draf pra-registrasi vg-ta (G1-G3, G5, G6) berlabel Not tested.

Di luar ruang lingkup: engine, ruleset, `outcomes2`, tag baru, Control B/C, entry zone, trigger, dan label
PRIME/HOLD.
