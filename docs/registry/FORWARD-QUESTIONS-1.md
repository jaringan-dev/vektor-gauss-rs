---
id: registry-forward-questions-1
title: "Pendaftaran pertanyaan uji forward #1 (disetujui pemilik)"
type: registry
status: current
updated: 2026-12-10
stage: "4.6"
tags: [forward, pre-registration, questions, A versus universe, look rule, minimum sample]
aliases: []
supersedes: []
---

# Pendaftaran pertanyaan uji forward #1

Disetujui pemilik: 2026-12-10

Dokumen ini mendaftarkan pertanyaan uji forward **sebelum** hasil forward pertama dilihat. Perintah `vg-record eval` pada baris forward menolak berjalan sampai baris `Disetujui pemilik:` di atas berisi tanggal. Disetujui pemilik pada 2026-12-10, sebelum ada hasil return forward yang bisa dilihat siapa pun; sejak itu tidak diubah kecuali lewat amandemen bertanggal.

## Data yang dihitung

Hanya baris `v2.setup_snapshot` dengan `evidence = 'forward'` (ditulis sebelum 08:00 WIB hari berikutnya), parameter 2.0.0 ([FREEZE-1](FREEZE-1.md)). Sesi forward pertama adalah **2026-12-10**, sesuai [FREEZE-1](FREEZE-1.md) (forward mulai sesudah 9 Desember, karena data hari itu sudah ada saat pembekuan). Rekaman sesi 2026-12-09 tetap tersimpan tetapi tidak dihitung. Draf semula menulis 2026-12-09; dibetulkan sebelum disetujui. Sesi yang berlabel `late` atau yang terlewat tidak dihitung dan tidak diisi belakangan. Ukuran sama dengan uji tersegel: masuk VWAP t+1, keluar close t+5, biaya 0,4% + 1 tick, berpasangan per hari, bootstrap blok 10 hari, 2.000 resampel, seed 20261210.

## Pertanyaan utama (tidak berubah)

Dua pertanyaan F.1: B - C > 0 dan B - A > 0, dengan koreksi Holm atas keduanya, dan aturan keputusan F.3 pada [FREEZE-1](FREEZE-1.md) dengan label `forward` menggantikan `retrospektif`. Hanya hasil ini yang boleh disebut bukti forward.

## Pertanyaan sekunder

**A - semesta likuid > 0:** apakah lengan flow saja (A) lebih baik daripada rata-rata semua saham likuid pada hari yang sama? Selisih r5 kotor, berpasangan per hari dan berbobot jumlah sinyal A, metode bootstrap yang sama. Dilaporkan dengan p sendiri, **di luar keluarga Holm** pertanyaan utama, dan berlabel sekunder.

Asal pertanyaan ini harus diakui: pada uji tersegel A tampak lebih baik daripada semesta sebagai pengamatan tanpa uji ([SEALED-TEST-1](SEALED-TEST-1.md)), dan pada eksplorasi 2023-2024 selisihnya +0,18% (p 0,067). Keduanya menghasilkan hipotesis, bukan bukti; data forward adalah ujian independen pertama.

## Pertanyaan ketiga (deskriptif)

Siklus hidup setup B menurut D.4 dan D.5 (dibatalkan, kedaluwarsa, ter-trigger, stop, target 2R, 20 sesi). Dihitung dan dilaporkan sebagai hitungan dan hasil dalam R, tanpa uji, berstatus `Not tested`.

## Aturan melihat hasil

1. Hitungan sinyal dan kelengkapan perekaman boleh dilihat kapan saja.
2. **Hasil return tidak ditampilkan sebelum sampel minimum B terpenuhi** (300 sinyal dan 60 hari, F.2). `vg-record eval` menahan angkanya dalam kode, jadi tidak ada yang bisa diintip.
3. Analisis pertama dijalankan sekali saat minimum terpenuhi. Analisis berikutnya diberi label "pengamatan ulang" dengan tanggalnya di [LOG](../LOG.md), dan p-nya tidak dikoreksi untuk pengamatan berulang.
4. Mengubah pertanyaan, ukuran, atau aturan ini = amandemen bertanggal sebelum data yang terkena dilihat.
