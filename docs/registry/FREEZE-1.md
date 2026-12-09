---
id: registry-freeze-1
title: "Amandemen pembekuan v2 #1 (versi parameter 2.0.0)"
type: registry
status: frozen
updated: 2026-12-09
stage: "3c"
tags: [freeze, parameters 2.0.0, hash, protocol, decision rule]
aliases: [V2-FREEZE-1.md]
supersedes: []
---

# Amandemen pembekuan v2 #1 (versi parameter 2.0.0)

Dicatat 9 Desember 2026, 23.30 WIB, **sebelum** periode tersegel (2025 sampai Desember 2026) dibuka. Memenuhi F.4 langkah 2. Keputusan pemilik:
"opsi A": bekukan parameter usulan apa adanya, buka periode tersegel satu kali sebagai uji retrospektif, rekam forward sejak tanggal beku.
Register forward di repo produksi tidak saya ubah (repo itu baca-saja sampai evaluasi 2027); amandemen ini hidup di sini dan pemilik dapat
menyalinnya ke register nanti.

## Yang dibekukan

- Repo `vektor-gauss-rs`, commit **`bd8be1bb1b6d127b671b3c91fc2d3a26105f8c17`**, tag `freeze-v2.0.0`.
- Manifest hash `freeze/v2.0.0.sha256` (12 berkas: `params.rs`, `technical/*`, `setup/*`, `examples/final_test.rs`). Sidik jari manifest
  (sha256 dari berkas manifest): **`4b5c1a7aa4ff512465fbeb053832f939ac36cadbf475576935aab93550eac77e`**.
- Penjaga: tes `crates/vg-core/tests/frozen.rs` gagal bila satu berkas beku berubah; `final_test` menolak membuka periode tersegel bila hash tidak cocok.
- **Mengubah satu berkas beku = versi baru dan jam uji mulai dari nol.** Tidak boleh "diperbaiki" diam-diam.

| Bagian | Nilai beku |
|---|---|
| Teknikal (C) | EMA 20 dan 50, ATR 14 (minimal 10 TR), BBW 20, squeeze = BBW <= persentil 10 dari 60 sesi sebelumnya, `squeeze_recent` 5 hari, breakout atas high 20 sesi, overextended >= 3,0 ATR, jendela volume 20, riwayat EMA 3N, harga disesuaikan reset acuan > 2% |
| Likuid | nilai transaksi hari itu >= Rp5.000.000.000 |
| Flow (D.1) | `bpi3` harian: akumulasi bila `bpi3` >= 0,10 dan `overlap3` < 2; wash bila `bpi3` >= 0,10 dan `overlap3` >= 2; distribusi bila `bpi3` <= -0,10 dan `overlap3` < 2 |
| Status (D.2) | urutan UNKNOWN > WASH > DISTRIBUTION > LATE_MARKUP > PRIME > WATCH > NONE |
| Lengan (F.1) | A = flow akumulasi dan likuid; B = PRIME; C = `squeeze_recent`, `breakout`, tren bukan turun, likuid |
| Zona dan trigger (D.3-D.4) | zona dari `cost3` dan EMA20 (lebar setengah ATR bila berjauhan), stop 1 ATR di bawah batas bawah, `OnCloseAboveEntryMid` dalam 5 sesi; **hanya dibekukan, belum diuji** (D.5 keluar belum dibangun) |

## Protokol uji (dibekukan di `examples/final_test.rs`)

Satu konfigurasi saja, tanpa varian. Masuk VWAP sesi t+1, keluar close t+5, harga disesuaikan reset acuan (dividen **tidak**, tidak ada di ekspor), biaya
skenario B (0,4% + 1 tick), hanya saham likuid, riwayat sampai 250 sesi per hari sinyal. Dua pertanyaan: **B - C > 0** dan **B - A > 0**, selisih
berpasangan per hari dibobot jumlah sinyal B, block bootstrap melingkar atas hari (blok 10, 2.000 ulangan, benih 20261210), selang 95% persentil,
koreksi Holm atas dua pertanyaan. Pembanding B2 register tidak dipakai di uji ini (F.1 memakai lengan A dan C).

## Aturan keputusan (ditetapkan sebelum angka 2025-2026 dilihat; F.3)

| Hasil | Syarat | Akibat |
|---|---|---|
| `Supported (retrospektif)` | sampel B >= 300 sinyal dan >= 60 hari; B - C dan B - A keduanya positif dengan batas bawah selang 95% > 0 (p Holm < 0,05); **dan** r5 bersih B > 0 | label boleh menyebut hasil uji, dengan kata "retrospektif" |
| `Not supported (retrospektif)` | sampel cukup, selain itu | status tampil di samping setup |
| `Inconclusive` | sampel kurang | tetap `Not tested` |

Hasil 2023-2024 (eksplorasi, `docs/studies/RETURN-2023-2024.md`) tidak dipakai sebagai bukti dan tidak mengubah satu pun parameter.

## Uji tersegel: satu kali

`final_test` dijalankan sekali atas sinyal 2 Januari 2025 sampai sinyal terakhir yang t+5-nya sudah ada, dan mencatat dirinya di
`freeze/sealed-run.log` (menolak jalan kedua). Bila perlu mengulang karena galat program, itu dilakukan secara manual dan **dilaporkan**, dengan alasannya.
Label: **retrospektif**. Data flow sebelum 2 November 2026 adalah backfill (`docs/studies/FREQUENCY-ABC.md`), jadi uji ini juga bukan bukti forward.

## Forward

Sinyal forward dimulai dari sesi bursa pertama sesudah 9 Desember 2026 (data 9 Desember sudah ada saat pembekuan, jadi bukan forward). Data harga dan tangga broker
terus tersimpan oleh produksi, sehingga sinyal bisa dihitung ulang dari data yang tercatat. **Belum ada perekam harian v2** (tahap 4): sampai
itu ada, sinyal forward direkonstruksi dari data tersimpan, bukan dicatat pada harinya. Evaluasi forward memerlukan sampel B (300 sinyal, 60 hari);
dengan laju retrospektif 0,38 per hari itu butuh sekitar 790 hari bursa (lihat `docs/studies/FREQUENCY-ABC.md`).
