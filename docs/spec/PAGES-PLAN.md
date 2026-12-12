---
id: spec-pages-plan
title: "Peta halaman Vektor Gauss v2 (Rust): 8 halaman dari 25 halaman produksi"
type: spec
status: current
updated: 2026-12-12
stage: "5"
tags: [pages, navigation, ui, overlap, vg-web, design]
aliases: []
supersedes: []
---

# Peta halaman Vektor Gauss v2 (Rust)

Status: **disetujui pemilik 2026-12-10** ([D-023](../DECISIONS.md#d-023-peta-halaman-v2-delapan-halaman)). Dasar: pemeriksaan situs produksi `vektorgauss.biz.id` pada 2026-12-10 (25 halaman dibaca lewat Chrome dalam sesi pemilik yang sudah masuk; hanya membaca) dan `PRD.md` bagian 5.

## 1. Tumpang tindih yang ditemukan

| Tumpang tindih | Bukti | Keputusan |
|---|---|---|
| `/today` dan `/market` | judul dan isi identik | Satu `Market`; `/today` dihapus |
| Beranda `/` memuat ringkasan pasar, top movers, rotasi sektor, kalender, forward test, 7 kotak pola | tiap bagian sudah punya halaman sendiri | Beranda ramping (pencarian, satu baris pasar, setup hari ini, tautan) |
| `/screener`, `/ranking`, kotak "Foreign net buy" di beranda | tabel sama (urut arus asing 1 minggu) | Satu `Screener` dengan tab |
| `/movers` dan kotak Top movers | peringkat harga, nilai, volume sama | Tab "Pergerakan harga" di Screener |
| `/track-record`, `/research`, `/risk-test` | tiga halaman bukti untuk pola yang sama | Satu `Evidence` (`/eval`) dengan tiga tab dan panel forward A/B/C |
| `/inventory`, `/transaction-chart`, `/balance`, `/seasonality` | semuanya per saham dengan pemilih saham | Tab di `/stock/{ticker}` |
| `/stalker`, `/dominant-broker` | per broker dan dominasi broker | Satu `Brokers` dengan dua tab |
| `/rotation`, `/indices`, `/groups`, `/calendar` | struktur pasar | Tab di `Market` |
| `/coverage`, `/health` | kesehatan dan kelengkapan data | Satu `System` |

Ditunda: `/running-trade` tampilan langsung (perekam WebSocket tetap milik Python, tahap 6; versi baca-saja ada sebagai tab Tape di halaman saham, 2026-12-12), `/guide` dan `/search` (selesai 2026-12-12 sebagai `/help`, glosarium dan peta halaman, dan `/search`, hasil pencarian nama; kotak pencarian ada di setiap halaman). Rute `/login` dan `/watchlist/*` menunggu keputusan akses ([D-022](../DECISIONS.md#d-022-akses-ke-vg-web-di-vps-terowongan-ssh)).

## 2. Delapan halaman

| # | Halaman | Isi | Data yang dibutuhkan | Di versi lokal sekarang |
|---|---|---|---|---|
| 1 | Today `/` | pencarian, satu baris pasar, jumlah A/B/C, setup B hari ini | `price_bars`, `signal_components`, `broker_levels` | jalan lokal (ditambah 10 saham lengan A terbesar dan peringatan bila flow sesi belum tersimpan) |
| 2 | Setups `/setups` | daftar A/B/C per sesi: lengan, status, zona, stop, 1R/2R, keadaan trigger | sama, plus `v2.setup_snapshot` | baru (tahap U4) |
| 3 | Stock `/stock/{t}` | tab Overview, Broker flow (inventory, grafik transaksi), Setup dan bukti, Kepemilikan (KSEI), Musiman, Tape (transaksi besar dan arus per menit), Financials (laporan keuangan kuartalan) | `price_bars`, `broker_levels`; tab lain butuh `broker_flows_full` dan KSEI | jalan lokal (lima tab, grafik harga dengan EMA20/50 dan grafik bpi3 60/120/250 sesi; grafik transaksi dan inventory di tab Broker flow) |
| 4 | Screener `/screener` | tab Setup, Asing, Broker, Pergerakan harga, Insider (laporan kepemilikan direksi, komisaris, pemegang 5%+; menggantikan `/insider` yang ditunda, 2026-12-12) | kolom asing di `price_bars`; arus broker harian | jalan lokal (empat tab) |
| 5 | Market `/market` | tab Ringkasan, Sektor, Indeks, Kalender, Grup | `index_bars`, korporasi, sektor | jalan lokal (lima tab) |
| 6 | Brokers `/brokers` | tab Per broker, Dominasi | `broker_flows_full`, `broker_levels` | jalan: Dominasi, Stalker, Inventory, Retail flow |
| 7 | Evidence `/eval` | tab Forward A/B/C, Uji tersegel, Pola produksi (hanya penjelasan); tanpa angka return (keputusan pemilik 2026-12-10: Track record, Uji tepi, dan Stop/target pola produksi tetap di Python) | `v2.setup_snapshot` | jalan lokal (tiga tab, hitungan saja) |
| 8 | System `/system` | status perekam, kesehatan EOD, kelengkapan data | `v2.recorder_runs`, `trading_calendar` | jalan lokal (Status, Coverage, Pipeline: tahap batch malam dan panggilan feed per hari dari `run_log` dan `feed_call_log`); log `eod.log`, kuota arjum, dan disk tetap di Python |

Rute lama (`/health`, `/today`, `/ranking`, `/movers`, dst.) menjawab alihan 301 ke tempat barunya.

## 3. Sistem tampilan

Satu modul (`crates/vg-web/src/ui.rs`): token warna dan jarak sebagai variabel CSS (gelap dan terang), angka `tabular-nums`, bilah samping 8 butir, spanduk sumber data, kepala halaman (judul, satu kalimat pertanyaan, tanggal sesi), komponen kartu angka, tabel (kolom pertama menempel), tab lewat `?tab=` tanpa JS, lencana status bukti, rentang pasti `[lo, hi]`, grafik SVG dari server, dan blok "Cara membaca" yang dilipat. Aturan tetap: semua nilai lewat `esc()`, tanpa angka return di `/eval`, tanpa saran beli atau jual, setiap angka berstatus bukti.

## 4. Urutan

U1 dokumen ini; U2 `ui.rs`; U3 pindahkan halaman yang ada; U4 `/setups`; U5 serah terima. Screener, Brokers, dan Market menyusul setelah ekspor data tambahan (kolom asing, arus broker harian, indeks) dan keputusan pemilik soal kuota feed arjum.
