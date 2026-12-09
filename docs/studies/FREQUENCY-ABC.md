---
id: study-frequency-abc
title: "Hitungan frekuensi lengan A, B, C (F.4 langkah 1)"
type: study
status: current
updated: 2026-12-09
stage: "3b"
tags: [frequency, arms a b c, sample size, forward rate, provenance, backfill]
aliases: [V2-FREKUENSI-ABC.md]
supersedes: []
---

# Hitungan frekuensi lengan A, B, C (F.4 langkah 1)

> Catatan 2026-12-09 (malam): studi ini ditulis sebelum pembekuan. Parameter usulan di sini kemudian dibeku apa adanya sebagai versi 2.0.0 ([FREEZE-1](../registry/FREEZE-1.md)); bagian "Keputusan yang dibutuhkan" di akhir sudah dijawab pemilik (opsi A, uji tersegel menghasilkan `Inconclusive`, lihat [SEALED-TEST-1](../registry/SEALED-TEST-1.md)).

**Dua hitungan:** bagian 1 memakai 938 hari (2023 sampai 2026, **retrospektif**, hasil utama); bagian 2 adalah hitungan awal
210 hari terakhir. Keduanya hanya frekuensi, tanpa return.

## 1. 2023 sampai 2026: 938 hari (retrospektif)

Dihitung 9 Desember 2026 dari ekspor baca-saja 1.100 sesi (13 Mei 2022 sampai 9 Desember 2026): 938 hari sinyal
(2 Januari 2023 sampai 9 Desember 2026), tiap hari memakai riwayat sampai 250 sesi (hari pertama baru punya 162).
Flow dibaca dari `bpi3` dan `bpi_overlap3` tersimpan; **sebelum 2 November 2026 itu hasil backfill** (lihat bagian asal data), jadi
semua angka di bagian ini berlabel retrospektif.

| Lengan | Total ticker-hari | Rata-rata/hari | Median/hari | Maks/hari | Hari tanpa sinyal |
|---|---|---|---|---|---|
| A (flow saja) | 18.385 | 19,60 | 19 | 39 | 0 dari 938 |
| **B (PRIME)** | **353** | **0,38** | **0** | 4 | **670 dari 938** |
| C (teknikal saja) | 2.991 | 3,19 | 2 | 31 | 169 dari 938 |
| A dan C bersamaan | 431 | 0,46 | 0 | | 628 dari 938 |

- **B memenuhi syarat F.2 untuk uji retrospektif:** 353 sinyal (syarat 300) pada 268 hari berbeda (syarat 60), dari 149 saham
  berbeda. Ekstrapolasi saya sebelumnya (sekitar 295) mendekati hasil nyata.
- B tersebar antar tahun, tidak menumpuk di satu periode: 2023 = 88, 2024 = 112, 2025 = 75, 2026 = 78 (sampai 9 Desember).
- C tetap bergerombol (maks 31 saham dalam satu hari; sebulan bisa 5 sampai 188), jadi pengamatan bebasnya jauh di bawah 2.991.
- Median per hari: 833 saham diperdagangkan, 791 punya semua indikator, 163 likuid, 310 punya flow tersimpan.
- Status (ticker-hari): N/A 482.165, Wash 15.197, Distribution 44.232, LateMarkup 6.209, PRIME 353, Watch 34.599, None 188.449.
  Rezim (hari): Bull 403, Neutral 165, Bear 370.

**Laju forward adalah masalah yang lebih besar.** Pada laju 0,38 sinyal per hari, 300 sinyal B baru terkumpul sesudah
sekitar 790 hari bursa (lebih dari 3 tahun) sejak tanggal pembekuan. Dengan varian terlonggar di bawah (persentil 20 +
10 hari + breakout 10; 1,03 per hari) sekitar 290 hari bursa (kira-kira 14 bulan). Uji forward hanya mungkin memenuhi F.2
bila parameter dilonggarkan atau syaratnya diubah; ini terpisah dari uji retrospektif.

### B bila satu angka diubah (938 hari)

| Varian | Ticker-hari B | Rata-rata/hari | Hari dengan >= 1 sinyal | Saham berbeda |
|---|---|---|---|---|
| usulan (persentil 10, 5 hari, breakout 20, likuid 5 M) | 353 | 0,38 | 268 | 149 |
| persentil squeeze 20 | 510 | 0,54 | 354 | 173 |
| persentil squeeze 30 | 647 | 0,69 | 422 | 193 |
| `squeeze_recent` 10 hari | 460 | 0,49 | 333 | 165 |
| breakout 10 sesi | 536 | 0,57 | 371 | 171 |
| breakout 15 sesi | 446 | 0,48 | 323 | 162 |
| likuid dari Rp2 M | 368 | 0,39 | 278 | 155 |
| likuid dari Rp1 M | 376 | 0,40 | 283 | 157 |
| tanpa syarat squeeze | 1.307 | 1,39 | 626 | 242 |
| tanpa syarat breakout | 3.099 | 3,30 | 831 | 279 |
| persentil 20 + 10 hari | 646 | 0,69 | 421 | 188 |
| persentil 20 + breakout 10 | 775 | 0,83 | 466 | 193 |
| persentil 20 + 10 hari + breakout 10 | 970 | 1,03 | 538 | 208 |

Hitungan per bulan (A / B / C) untuk 48 bulan ada di keluaran program; ringkasnya B 0 sampai 21 per bulan.

## 2. Hitungan awal: 210 hari terakhir (2026)

Dihitung 9 Desember 2026 dari ekspor baca-saja 360 sesi (19 Juni 2025 sampai 9 Desember 2026): 210 hari sinyal
(27 Januari sampai 9 Desember 2026), tiap hari memakai riwayat sampai 250 sesi. Program:
`crates/vg-core/examples/freq_count.rs`. **Hanya frekuensi, tanpa return**, supaya parameter masih boleh
diubah (docs/spec/ALGORITHMS.md F.4). Parameter di sini adalah usulan bagian C dan belum dibekukan.

Arti kolom: A = flow `ACCUMULATING` dan likuid; B = status `PRIME` (flow akumulasi, `squeeze_recent`, `breakout`, tren bukan
turun, likuid); C = teknikal saja (`squeeze_recent`, `breakout`, tren bukan turun, likuid). Flow dibaca dari `bpi3` dan
`bpi_overlap3` yang **tersimpan** di `signal_components`.

### Hasil dengan parameter usulan (210 hari)

Saham diperdagangkan per hari: median 836; punya semua indikator wajib: 820; likuid (>= Rp5 miliar): 190; punya flow
tersimpan: 344.

| Lengan | Total ticker-hari | Rata-rata/hari | Median/hari | Maks/hari | Hari tanpa sinyal |
|---|---|---|---|---|---|
| A (flow saja) | 3.671 | 17,48 | 17 | 36 | 0 dari 210 |
| **B (PRIME)** | **66** | **0,31** | **0** | 4 | **164 dari 210** |
| C (teknikal saja) | 757 | 3,60 | 1 | 31 | 84 dari 210 |
| A dan C bersamaan | 77 | 0,37 | 0 | | 161 dari 210 |

Syarat minimal register (F.2): 300 sinyal dan 60 hari. **B hanya 66 ticker-hari, kurang dari seperlima**, dalam 210 hari ini.

Syarat per syarat, di antara saham likuid yang punya semua indikator (ticker-hari): `squeeze_recent` 8.723, `breakout` 2.241,
keduanya 757, tren bukan turun 22.315, flow akumulasi 3.553.

Status (ticker-hari): N/A 110.723, Wash 4.196, Distribution 8.561, LateMarkup 824, PRIME 66, Watch 6.187, None 46.669.
Rezim (hari): Bull 36, Neutral 33, Bear 141.

Per bulan (A / B / C): Jan 82/0/3 (4 hari), Feb 328/2/8, Mar 308/0/11, Apr 407/9/167, Mei 255/3/30, Jun 273/1/5,
Jul 342/9/156, Agu 364/21/188, Sep 397/15/142, Okt 419/3/20, Nov 372/2/11, Des 124/1/16 (7 hari).

**C bergerombol:** 167 sinyal di April, 156 di Juli, 188 di Agustus, hanya 5 di Juni; maksimum 31 saham dalam satu hari.
Sinyal teknikal muncul bersamaan di banyak saham pada hari-hari tertentu, jadi jumlah pengamatan yang bebas jauh lebih
kecil daripada 757. Selisih berpasangan per hari dengan block bootstrap (F.2) memang dirancang untuk ini, tetapi interval
akan lebar.

### B bila satu angka diubah (210 hari)

| Varian | Ticker-hari B | Rata-rata/hari | Hari dengan >= 1 sinyal | Saham berbeda |
|---|---|---|---|---|
| usulan (persentil 10, 5 hari, breakout 20, likuid 5 M) | 66 | 0,31 | 46 dari 210 | 46 |
| persentil squeeze 20 | 91 | 0,43 | 61 | 58 |
| persentil squeeze 30 | 129 | 0,61 | 79 | 75 |
| `squeeze_recent` 10 hari | 86 | 0,41 | 57 | 57 |
| breakout 10 sesi | 95 | 0,45 | 61 | 58 |
| breakout 15 sesi | 85 | 0,40 | 55 | 51 |
| likuid dari Rp2 M atau Rp1 M | 66 | 0,31 | 46 | 46 |
| tanpa syarat squeeze | 242 | 1,15 | 116 | 108 |
| tanpa syarat breakout | 554 | 2,64 | 159 | 151 |
| persentil 20 + 10 hari | 115 | 0,55 | 72 | 71 |
| persentil 20 + breakout 10 | 133 | 0,63 | 81 | 76 |
| persentil 20 + 10 hari + breakout 10 | 161 | 0,77 | 92 | 86 |

Pelonggaran satu angka yang masuk akal (persentil, jendela) menambah B paling banyak sekitar dua kali lipat dan tidak ada yang
mencapai 300 dalam 210 hari. Hanya membuang satu syarat (squeeze atau breakout) yang mendekati atau melewatinya, tetapi
itu mengubah apa yang diuji (B menjadi mirip A). Syarat likuid tidak mengikat: semua saham dengan flow tersimpan sudah
likuid.

## Apa artinya, dan apa yang belum diketahui

- Dengan parameter usulan, **B terlalu jarang untuk diuji dalam 210 hari**. Aturan PRD (Q2) berkata: longgarkan hanya bila
  frekuensi menunjukkan terlalu jarang. Itu terpenuhi; pelonggaran mana yang dipilih adalah keputusan pemilik.
- Jalan lain selain melonggarkan: memperpanjang periode. `signal_components` menyimpan `bpi3` untuk **938 sesi sejak
  2 Januari 2023**. Dengan 4,5 kali lebih banyak hari, B usulan kira-kira 300 ticker-hari (66 x 938/210 = sekitar 295;
  ekstrapolasi kasar, bukan hasil hitung).

## Asal data `broker_levels` dan `bpi3` sebelum 2 November 2026 (dicek 9 Desember 2026, baca-saja)

| Periode | Sesi | Sumber | Diambil | Selisih sesi ke pengambilan |
|---|---|---|---|---|
| 2 Januari 2023 sampai 30 Oktober 2026 | 910 | `vektorgauss`, tier 3, `vg-broker/2` | 27 September sampai 13 November 2026 (`broker_levels`: 2 sampai 13 November) | 3 sampai 1.411 hari, median **649** |
| 2 November sampai 9 Desember 2026 | 28 | sama | di hari sesi atau sampai 5 hari kemudian | median 0 |

- **Semua 910 sesi lama adalah isi ulang (backfill)** dari sumber yang sama dengan pengumpulan harian, diambil belakangan.
  `bpi3` untuk sesi itu dihitung sekaligus pada **21 November 2026** (median 660 hari sesudah sesinya) dengan ruleset
  2026-11-21.1, jadi definisinya konsisten dengan yang sekarang.
- **Tidak point-in-time** (aturan A.1): tidak ada bukti bahwa isi tabel itu sama dengan yang tersedia sebelum 08.00 WIB
  hari berikutnya pada tahun 2023 sampai 2026; sumber bisa saja merevisi riwayatnya. Itu tidak bisa dibuktikan dari data.
- **Cakupan saham tidak sempit:** tangga broker ada untuk 301 (akhir 2023), 304 (akhir 2024), 495 (akhir 2025) dan 360
  (9 Desember 2026) saham, yang mencakup **98,2% sampai 99,2% nilai transaksi** pada tiap sampel akhir tahun. Saham yang sudah
  tidak diperdagangkan sekarang tetapi aktif saat itu hanya 6 (2023, 3 di antaranya punya tangga), 2 (2024), 1 (2025):
  bias penyintas kecil. (Dugaan kriteria pemilihan: "semua saham likuid" seperti `brokerfull.py`; kriteria pastinya
  untuk backfill belum saya baca.)
- Ambang `BPI_HIGH = 0,10` ditetapkan dari sebaran 5 November 2026 (catatan kode); untuk 2023 sampai Oktober 2026 itu
  praktis di luar sampel, tetapi sebaran pada tahun-tahun itu belum dilihat.

**Kesimpulan:** data 2023 sampai Oktober 2026 boleh dipakai untuk uji **retrospektif**, berlabel retrospektif
(F.4 langkah 3), dan **tidak** sebagai bukti forward. Hanya data sejak tanggal pembekuan yang boleh disebut forward.

- Hitungan ini memakai flow tersimpan; hanya saham yang dikoleksi brokernya (sekitar 344 per hari) punya flow, jadi B hanya
  mungkin untuk saham itu.
- Koreksi catatan lama: `docs/STATUS.md` menulis bahwa flow hanya ada untuk "sekitar 25 sesi"; itu salah, lihat di atas.
- `HISTORY_CAP` = 250 sesi adalah pilihan saya: EMA diawali dari rata-rata N pertama jendela, jadi hasilnya bergantung pada
  awal jendela. Perlu ditetapkan di spesifikasi saat dibekukan.

## Keputusan yang dibutuhkan (F.4 langkah 1 sampai 2)

1. **Uji retrospektif:** parameter usulan sudah cukup (353 sinyal, 268 hari). Tidak perlu melonggarkan untuk itu.
2. **Uji forward:** dengan parameter usulan 300 sinyal B butuh lebih dari 3 tahun. Pilih: terima laju itu, atau longgarkan (mis.
   persentil 20 + 10 hari + breakout 10, kira-kira 14 bulan), atau tetapkan syarat forward yang lain. Memilih parameter
   retrospektif yang berbeda dari forward akan menimbulkan dua definisi; sebaiknya satu.
3. Baru sesudah itu parameter dibekukan (nomor versi + hash) dan dicatat sebagai amandemen register.
