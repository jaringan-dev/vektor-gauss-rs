---
id: study-broker-levels
title: "Studi `broker_levels`, hanya 2023-2024 (periode eksplorasi)"
type: study
status: current
updated: 2026-12-09
stage: "3c"
tags: [broker levels, bpi3, coverage, ladder, distribution]
aliases: [V2-STUDI-BROKER-2023-2024.md]
supersedes: []
---

# Studi `broker_levels`, hanya 2023-2024 (periode eksplorasi)

Dihitung 9 Desember 2026 dari `~/vg-data/broker_levels.tsv.gz` (ekspor baca-saja). **2025 sampai Desember 2026 tersegel**:
data itu dibuang saat dimuat dan belum dilihat. Skrip: `studies/broker_levels_2023_2024.py`. Tidak ada return yang
dilihat pada studi ini; hanya ukuran data dan sebaran `bpi3`.

## Temuan

1. **Tangga broker adalah 25 teratas per sisi, dan hampir menutup seluruh nilai transaksi.** Median 25 anak tangga per sisi
   (76% ticker-hari penuh 25, 5% terbawah 11 sampai 12). Jumlah nilai semua anak tangga dibanding nilai transaksi hari itu:
   median 0,997 (beli) dan 0,998 (jual); persentil 5 sebesar 0,94. Jadi kekhawatiran "broker di bawah batas dihitung nol"
   (catatan di `bpi_window.py`) kecil untuk `bpi3` top 3.
2. **`bpi3` tersimpan identik dengan hitungan ulang dari tangga mentah** (144.514 ticker-hari 2023-2024; selisih 0 pada seluruh
   persentil, `overlap3` sama 100%). Jadi backfill konsisten dengan rumus produksi (`bandar_power`).
3. **`bpi3` yang tersimpan adalah indeks HARIAN** (satu sesi), bukan jendela 3 atau 5 hari. Lengan A dan status PRIME saat ini
   membaca flow satu hari. Versi jendela 5 hari ada di `web/bpi_window.py` (deskriptif; `is_confirmed` masih TODO pemilik).
4. **Sebaran simetris di sekitar nol** (rata-rata -0,011 sampai -0,005; P5 -0,25, P95 +0,22 sampai +0,24), sesuai
   konstruksi: setiap transaksi punya pembeli dan penjual. Tidak ada kecenderungan positif bawaan.
5. **`BPI_HIGH` = 0,10 setara persentil 82 sampai 84 saham likuid** (P80 per kuartal 0,078 sampai 0,098; stabil antar tahun),
   jadi sesuai catatan kode ("seperlima teratas"). Saham likuid dengan `bpi3` >= 0,10 dan `overlap3` < 2: 12,1% (2023) dan
   13,6% (2024) dari ticker-hari.
6. `overlap3` (saham likuid): 0 = 21%, 1 = 41%, 2 = 29%, 3 = 9%. Aturan wash (`overlap3` >= 2) membuang sekitar 38% hari.

## Yang belum dijawab (butuh return, jadi butuh keputusan pemilik)

Apakah `bpi3` positif (harian atau berjendela) punya hubungan dengan return 5 sesi berikutnya. Itu pertanyaan uji, bukan
pengukuran, dan di sinilah overfitting mulai berbahaya.
