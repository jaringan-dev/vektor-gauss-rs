---
id: glossary
title: "Glosarium istilah"
type: glossary
status: current
updated: 2026-12-09
stage: all
tags: [glossary, terms, bpi, wash, prime, arms, sealed, frozen, tier, vwap]
aliases: []
supersedes: []
---

# Glosarium istilah

Definisi singkat istilah proyek Vektor Gauss v2. Rumus lengkap ada di [ALGORITHMS](spec/ALGORITHMS.md); angka beku di [FREEZE-1](registry/FREEZE-1.md).

## Flow broker

Bagian ini mendefinisikan istilah arus broker (bandarmologi) yang dipakai lengan A dan B.

- **Tangga broker (ladder, `broker_levels`):** 25 broker teratas per sisi (beli B, jual S) untuk satu saham pada satu sesi, dengan nilai bruto. Jumlahnya menutup median 99,7% nilai transaksi.
- **BPI (`bpi3`):** Bandar Power Index harian = bagian nilai transaksi dari 3 pembeli teratas dikurangi bagian dari 3 penjual teratas. Indeks satu sesi, bukan jendela. Simetris di sekitar nol.
- **`overlap3`:** jumlah broker yang ada di daftar 3 pembeli teratas dan 3 penjual teratas sekaligus (0 sampai 3).
- **`BPI_HIGH`:** ambang 0,10 (setara persentil 82 sampai 84 saham likuid). Konstanta produksi, tidak diubah.
- **Wash:** `bpi3` >= 0,10 tetapi `overlap3` >= 2 (`WASH_OVERLAP_MIN`): broker yang sama di dua sisi, dibaca sebagai crossing atau market making, bukan akumulasi.
- **Keadaan flow (D.1):** Accumulating (`bpi3` >= 0,10 dan `overlap3` < 2), Wash, Distributing (`bpi3` <= -0,10 dan `overlap3` < 2), Neutral, Unknown (data kurang).

## Teknikal dan setup

Bagian ini mendefinisikan istilah lapisan teknikal (C) dan setup (D) beserta tiga lengan uji.

- **Likuid:** nilai transaksi hari itu >= Rp5 miliar.
- **Harga disesuaikan:** harga lama dikali faktor tiap reset harga acuan IDX (tier 0, `prev` berbeda > 2% dari close sebelumnya). Volume tidak disesuaikan.
- **Squeeze:** lebar Bollinger 20 sesi (`bbw20`) <= persentil ke-10 dari 60 nilai `bbw20` sebelumnya. **`squeeze_recent`:** squeeze pada salah satu dari 5 sesi sebelum hari t.
- **Breakout:** close hari t > high tertinggi 20 sesi sebelumnya. **Overextended:** (close - EMA20) / ATR14 >= 3,0.
- **Status setup (D.2), urutan pertama yang cocok:** UNKNOWN, WASH, DISTRIBUTION, LATE_MARKUP, PRIME, WATCH, NONE. **PRIME** = flow Accumulating dan `squeeze_recent` dan breakout dan tren bukan turun dan likuid, serta tidak LATE_MARKUP.
- **Lengan A/B/C (F.1):** A = flow Accumulating dan likuid (flow saja). B = status PRIME (gabungan). C = `squeeze_recent`, breakout, tren bukan turun, likuid (teknikal saja). B termasuk dalam A dan C.
- **Zona masuk dan trigger (D.3, D.4):** zona dari `cost3` (harga beli rata-rata 3 pembeli teratas) dan EMA20; trigger `OnCloseAboveEntryMid` dalam 5 sesi. Dibeku, belum diuji.

## Evaluasi

Bagian ini mendefinisikan istilah pengukuran dan uji statistik yang dipakai pada studi dan uji tersegel.

- **r5:** return 5 sesi: masuk di VWAP sesi t+1 (nilai / volume), keluar di close sesi t+5, harga disesuaikan reset acuan. Dividen belum disesuaikan.
- **Biaya skenario B:** 0,4% pulang-pergi + 1 tick per harga. Skenario A 0,4%; C = B + dampak pasar.
- **Selisih berpasangan:** per hari, rata-rata r5 lengan B dikurangi lengan pembanding, dibobot jumlah sinyal B. **Block bootstrap melingkar:** resampel blok 10 hari, 2.000 ulangan, selang 95% persentil. **Holm:** koreksi atas beberapa uji.
- **Sampel minimum F.2:** 300 sinyal dan 60 hari. Kurang dari itu hasilnya `Inconclusive`.
- **Hasil:** Supported, Not supported, Inconclusive (F.3). Setup yang belum diuji berlabel `Not tested`.

## Data dan status bukti

Bagian ini mendefinisikan istilah asal dan status data serta bukti.

- **Tier 0:** data resmi IDX dan KSEI. **Tier 3:** feed pihak ketiga (arjum), dipakai produksi.
- **Backfill:** data lama yang diambil belakangan. `broker_levels` dan `bpi3` sebelum 2026-11-02 adalah backfill: tidak point-in-time.
- **Point-in-time:** isi data sama dengan yang tersedia saat itu (sebelum 08.00 WIB hari berikutnya).
- **Retrospektif** (data lama, termasuk backfill) dibedakan dari **forward** (direkam sejak tanggal beku). Hanya forward yang boleh disebut bukti forward.
- **Tersegel (sealed):** periode 2025 sampai Desember 2026 tidak dilihat sampai pembekuan; dibuka satu kali. **Beku (frozen):** berkas dan angka yang diubah hanya lewat versi baru.
- **MANIFEST:** `data/MANIFEST.tsv`, sidik jari berkas data di `~/vg-data/` (sha256, baris, sumber SQL). **`vg_ro`:** role database baca-saja.
