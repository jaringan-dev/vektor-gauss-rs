---
id: spec-v1-data
title: "Data sumber v1 yang diekspor (arjum, IDX, KSEI): inventaris untuk backtest"
type: spec
status: current
updated: 2026-12-10
stage: "5"
tags: [data, export, v1, arjum, idx, ksei, backtest, raw artifacts, inventaris]
aliases: []
supersedes: []
---

# Data sumber v1 yang diekspor

Diekspor 2026-12-10 dari VPS, baca-saja, ke `~/vg-data/` di laptop pemilik (di luar git): **34 tabel, 38.566.682 baris, 1,07 GB terkompresi**, plus 13 GB berkas mentah.

## Aturan pakai

Data ini boleh dipakai untuk riset, tetapi aturan protokol tetap berlaku: periode tersegel 2025-01-01 sampai 2026-12-02 sudah dibuka sekali ([SEALED-TEST-1](../registry/SEALED-TEST-1.md)), jadi melihatnya lagi tidak bisa menjadi bukti baru; angka return forward tetap ditahan sampai aturan evaluasinya terpenuhi ([FREEZE-1](../registry/FREEZE-1.md)). Hasil backtest dari data ini adalah eksplorasi, status **Not tested** atau **Inconclusive**.

## Keterbatasan

- **Bukan satu potret.** Tabel diekspor satu per satu antara sekitar 15:00 dan 21:53 WIB. Tiap tabel konsisten sendiri, antar tabel tidak dijamin.
- **Sesi 2026-12-10 belum lengkap.** `broker_flows` dan `broker_levels` hanya berisi 6 saham (360 pada 12-09); `broker_flows_full` 348 saham (360 pada 12-09). Pakai data sampai 2026-12-09.
- **Rentang pendek** pada beberapa tabel: `trade_tape`, `trade_flow_1m`, `trade_lots_daily`, `done_by_price`, `feed_*`, `market_cap_daily` baru ada sejak 2026. Lihat tabel di bawah.
- **Cakupan broker tidak seluruh bursa:** sekitar 360 saham per sesi pada 12-09.
- Tabel turunan v1 (sinyal, return, paper trade, log jalan) tidak diekspor karena dihitung ulang oleh v2.
- Kesetaraan dengan sumber asli (arjum, IDX, KSEI) tidak diperiksa; yang diperiksa adalah salinan terhadap database dan berkas di VPS.

## Tabel

Letak: `~/vg-data/v1/<tabel>.tsv.gz` (format teks COPY PostgreSQL, `\N` = NULL), urutan kolom di `<tabel>.schema.tsv`, checksum di `MANIFEST.tsv`. Jumlah baris tiap berkas sama dengan `count(*)` dalam transaksi ekspornya. Kolom tanggal = kolom yang dipakai untuk rentang.

| Tabel | Sumber | Baris | MB | Kolom tanggal | Dari | Sampai |
|---|---|---:|---:|---|---|---|
| `adj_factor` | idx | 2.722 | 0,1 | `ex_date` | 2020-01-03 | 2026-12-04 |
| `broker_flows` | arjum | 6.142.473 | 299,8 | `session_date` | 2023-01-02 | 2026-12-10 |
| `broker_flows_full` | arjum | 7.403.014 | 128,0 | `session_date` | 2023-01-02 | 2026-12-10 |
| `broker_inventory` | arjum | 6.766 | 0,2 | `session_date` | 2026-06-03 | 2026-12-09 |
| `broker_levels` | arjum | 14.112.741 | 364,6 | `session_date` | 2023-01-02 | 2026-12-10 |
| `corp_actions` | idx | 4.948 | 0,2 | `ex_date` | 2015-01-02 | 2026-12-18 |
| `corp_events` | idx | 8.204 | 1,2 | `announced_at` | 2026-01-01 | 2026-12-09 |
| `disclosure_filings` | ksei | 2.024 | 0,2 | `filed_at` | 2023-09-18 | 2026-12-09 |
| `disclosure_holdings` | ksei | 4.642 | 0,1 | `filed_date` | 2023-09-18 | 2026-12-09 |
| `done_by_price` | arjum | 1.516 | 0,0 | `session_date` | 2026-09-24 | 2026-12-09 |
| `feed_call_log` | arjum | 145 | 0,0 | `day` | 2026-11-18 | 2026-12-10 |
| `feed_movers_daily` | arjum | 1.000 | 0,0 | `session_date` | 2026-11-26 | 2026-12-09 |
| `feed_screener_daily` | arjum | 37 | 0,0 | `session_date` | 2026-11-26 | 2026-12-09 |
| `financial_no_data` | arjum | 29 | 0,0 | `checked_at` | 2026-11-26 | 2026-11-26 |
| `financial_statements` | arjum | 46.015 | 14,8 | `fetched_at` | 2026-11-26 | 2026-11-26 |
| `free_float_monthly` | idx | 34.533 | 2,6 | `announced_at` | 2023-07-03 | 2026-12-09 |
| `holders_1pct` | ksei | 71.607 | 2,4 | `fetched_at` | 2026-11-22 | 2026-12-02 |
| `hsc_events` | idx | 89 | 0,0 | `event_at` | 2026-04-02 | 2026-11-06 |
| `index_bars` | idx | 69.940 | 3,7 | `session_date` | 2020-01-02 | 2026-12-09 |
| `insider_fetch_state` | arjum | 945 | 0,0 | `updated_at` | 2026-11-26 | 2026-11-26 |
| `insider_trades` | arjum | 85.815 | 3,5 | `trade_date` | 2020-01-02 | 2026-11-25 |
| `margin_securities` | idx | 3.268 | 0,1 | `session_date` | 2026-09-07 | 2026-09-24 |
| `market_cap_daily` | arjum | 9.444 | 0,3 | `session_date` | 2026-11-26 | 2026-12-09 |
| `ownership_monthly` | ksei | 82.567 | 8,5 | `fetched_at` | 2026-09-10 | 2026-12-01 |
| `price_adj` | idx | 616.250 | 5,9 | `session_date` | 2020-01-02 | 2026-12-03 |
| `price_bars` | idx | 1.420.355 | 83,1 | `session_date` | 2020-01-02 | 2026-12-09 |
| `raw_artifacts` | lineage | 655.140 | 41,5 | `logical_date` | 2015-12-31 | 2026-12-31 |
| `ticker_profile_history` | idx | 1.059 | 0,0 | `observed_on` | 2026-09-09 | 2026-10-03 |
| `tickers` | idx | 1.070 | 0,0 | `first_seen` | 2015-07-10 | 2026-12-09 |
| `trade_flow_1m` | arjum | 2.309.324 | 68,3 | `session_date` | 2026-11-06 | 2026-12-10 |
| `trade_lots_daily` | arjum | 5.300.510 | 42,9 | `session_date` | 2026-11-09 | 2026-12-10 |
| `trade_tape` | arjum | 166.756 | 2,8 | `session_date` | 2026-11-13 | 2026-12-10 |
| `trading_calendar` | idx | 1.673 | 0,0 | `session_date` | 2020-01-02 | 2026-12-09 |
| `trading_halts` | idx | 61 | 0,0 | `filed_at` | 2026-07-01 | 2026-12-08 |

Bila kolom tanggalnya `fetched_at`, `checked_at` atau `updated_at`, rentang itu adalah waktu pengambilan, bukan periode datanya. `corp_actions` memuat tanggal ex yang akan datang. `broker_flows` hanya 20 pembeli bersih teratas; untuk arus beli dan jual semua broker pakai `broker_flows_full`.

## Memuat ke database lokal

`local/vg load-v1 TABLE` mengosongkan tabel lokal lalu mengisinya dari berkas, hanya kolom yang ada di tabel lokal. Tabel yang belum ada di `sql/local_tables.sql` ditolak; tambahkan definisinya dulu. Sejauh ini yang sudah dimuat penuh: `price_bars` (1.420.355 baris).

Mengulang ekspor: `python3 local/export_v1.py [--only t1,t2]` (butuh akses ssh pemilik), pantau dengan `local/export_progress.sh`. Hindari ekspor paralel lebih dari dua: disk VPS sekitar 1,5 MB/s.

## Berkas mentah

Letak: `~/vg-data/raw/artifacts/` (13 GB, 632.149 berkas), salinan `data/artifacts/` di VPS. Tabel `raw_artifacts` adalah indeksnya (sumber, tanggal, path, sha256, ukuran).

Pemeriksaan sha256 terhadap indeks: 631.336 dari 632.072 path cocok. 691 isinya tidak cocok dengan catatan mana pun (690 di `vektorgauss/`, 1 di `idx_disclosure/`) dan 45 tidak ada (semua `vektorgauss/`). Ke-736 path itu diperiksa di VPS: keadaannya sama persis di sana, jadi bukan salah salin. Penyebabnya di sumber tidak diselidiki. Ada 122 berkas di disk yang tidak tercatat di indeks.

| Folder | Ukuran | Berkas |
|---|---:|---:|
| `arjum_financials/` | 110,9 MB | 2.815 |
| `arjum_insiders/` | 28,6 MB | 6.180 |
| `arjum_marketcap/` | 2,3 MB | 191 |
| `arjum_movers/` | 0,1 MB | 42 |
| `arjum_ownership/` | 0,0 MB | 1 |
| `arjum_screener/` | 0,0 MB | 12 |
| `arjum_seasonal/` | 0,0 MB | 2 |
| `idx_announcements/` | 19,1 MB | 19 |
| `idx_disclosure/` | 2,5 MB | 144 |
| `idx_disclosure_pdf/` | 22,5 MB | 2.010 |
| `idx_holders1pct/` | 8,4 MB | 24 |
| `idx_hsc_page/` | 4,0 MB | 24 |
| `idx_index_summary/` | 20,8 MB | 1.815 |
| `idx_lbre/` | 76,2 MB | 909 |
| `idx_lbre_pdf/` | 3,8 GB | 43.770 |
| `idx_margin_summary/` | 0,5 MB | 12 |
| `idx_stock_summary/` | 943,7 MB | 1.813 |
| `idx_trading_halt/` | 0,0 MB | 24 |
| `ksei_balancepos/` | 9,3 MB | 96 |
| `ksei_ca_schedule/` | 131,2 MB | 25 |
| `probe/` | 0,1 MB | 5 |
| `vektorgauss/` | 2,9 GB | 309.945 |
| `vektorgauss_done/` | 25,6 MB | 105 |
| `vektorgauss_full/` | 2,7 GB | 261.042 |
| `vektorgauss_history/` | 26,5 MB | 962 |
| `vektorgauss_inventory/` | 7,3 MB | 140 |
| `ws_trades/` | 575,6 MB | 22 |
