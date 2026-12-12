---
id: spec-stage6-plan
title: "Rencana tahap 6: EOD bayangan (usulan, menunggu keputusan pemilik)"
type: spec
status: current
updated: 2026-12-12
stage: "6"
tags: [stage-6, shadow, eod, compute, parity, vg-sources, vg-cli, plan]
aliases: []
supersedes: []
---

# Rencana tahap 6: EOD bayangan

Usulan, belum disetujui. Tidak ada kode, izin, atau perubahan di VPS yang dikerjakan sebelum pemilik memutuskan.

## 1. Apa yang diminta tahap 6

[ROADMAP](../ROADMAP.md): "`vg-sources`, `vg-cli`, EOD bayangan; lulus bila hasil sama selama >= 20 hari bursa" (tonggak M6). Python tetap produksi sampai paling cepat 2027-03-01, jadi tahap ini hanya boleh **membaca** tabel produksi dan menulis ke tempat tersendiri.

## 2. Tiga fakta yang membentuk rencana

1. **Kecepatan bukan alasan.** Pengukuran 0c ([RUST-DESIGN 1a](RUST-DESIGN.md)): EOD 18 sampai 25 menit, `compute` hanya 10 sampai 15 detik per putaran (sekitar 2%). Sisanya pengambilan data dari feed dan langkah Python lain. Nilai tahap 6 adalah kesetaraan dan kesederhanaan, bukan waktu.
2. **Pengambilan IDX tetap Python** (Rust diblok Cloudflare, tahap 0b; [STATUS](../STATUS.md) menunggu konfirmasi pemilik). Karena itu `vg-sources` untuk IDX tidak ada. Feed arjum memakai kuota **satu akun bersama** dan kuota turun dari 61.000 ke 1.000 panggilan per hari sesudah sekitar 2027-01-02, jadi EOD bayangan **tidak boleh memanggil feed** (Python sendiri melewati langkah feed di `VG_EOD_MODE=shadow`).
3. **Kesetaraan hitungan sudah terbukti sekali.** Pada 16 sesi asli (18 November sampai 9 Desember, 13.306 saham-sesi) `vg-core` memberi nol selisih pada 47 kolom `signal_components` dan semua tag ([LOG](../LOG.md), tahap 2.2). Yang belum ada: pembandingan **terus-menerus**, tiap malam, pada data yang masuk sesudahnya.

## 3. Tiga lingkup yang mungkin

| Lingkup | Isi | Penilaian |
|---|---|---|
| **A. `compute` bayangan** | Tiap malam Rust menghitung `signal_components` dan tag untuk sesi itu dari data yang sudah disimpan Python, menulisnya ke tabel bayangan di skema `v2`, dan dibandingkan dengan tabel Python | **Layak sekarang.** Tidak memanggil jaringan, tidak mengubah produksi, memakai jalur tulis yang sudah disetujui (D-019, skema `v2`) |
| **B. `vg-sources` selain IDX** | Pengambil data arjum, KSEI, PDF dalam Rust | **Ditunda.** Bayangan harus memanggil feed berkuota bersama; keputusan kuota arjum belum ada (batas 2027-01-02); manfaat kecil |
| **C. `vg-cli`** (urutan EOD, notifikasi) | Orkestrasi dan Telegram dalam Rust | **Ditunda.** Notifikasi ganda membingungkan dan urutan EOD akan berubah bersama keputusan A dan B; bukan tempat risiko hitungan |

## 4. Usulan: hanya lingkup A

- **Apa dibangun.** Satu perintah di `vg-record` yang memuat sesi (pemuat yang sama dengan web), menjalankan `vg-core`, dan menulis hasil ke satu tabel bayangan di skema `v2` (satu baris per saham per sesi, kolom sama dengan `signal_components` ditambah tag). Dijalankan oleh timer perekam yang sudah ada sesudah EOD Python selesai, bukan timer baru.
- **Pembanding.** Skrip SQL baca-saja (`deploy/check_shadow.sql`, pola `deploy/check_forward.sql`) yang membandingkan tabel bayangan dengan `signal_components` dan `signal_log` Python: jumlah baris, 47 kolom, tag, per sesi; daftar selisih.
- **Lulus bila.** 20 hari bursa berturut-turut dengan nol selisih, atau selisih yang sebabnya sudah dijelaskan dan dicatat (kriteria sama dengan M2). Bila mulai pekan depan, 20 hari bursa jatuh sekitar pertengahan Januari 2027 (libur akhir tahun dapat menggeser).
- **Yang dibuktikan.** Hitungan Rust sama dengan Python pada data yang datang sesudah pembekuan. **Yang tidak dibuktikan:** pengambilan data, notifikasi, dan urutan EOD; itu tetap Python.
- **Izin yang diperlukan.** `CREATE TABLE` satu tabel di skema `v2` (DDL dijalankan pemilik, seperti `sql/v2_schema.sql`); `vg_v2` perlu membaca tabel input dan `signal_components`/`signal_log` produksi (belum diperiksa apa yang sudah dimilikinya). Tidak ada izin tulis ke tabel produksi.
- **Beban.** `compute` Rust 1 sampai 2 detik per sesi pada data lokal ditambah pemuatan sekitar 1,2 detik, di luar jam EOD; diabaikan terhadap malam 18 sampai 25 menit.

## 5. Keputusan yang dibutuhkan

1. Setuju tahap 6 dibatasi pada lingkup A sekarang, B dan C ditunda sampai sesudah keputusan kuota arjum dan 2027-03-01?
2. Konfirmasi bahwa pengambilan data tetap Python ([STATUS](../STATUS.md), menunggu pemilik nomor 1). Tanpa ini tahap 6 tidak punya dasar.
3. Izin DDL tabel bayangan di skema `v2` dan pemeriksaan hak baca `vg_v2` (saya siapkan SQL-nya; Anda yang menjalankan).
4. Kapan mulai menghitung 20 hari bursa.

## 6. Urutan kerja bila disetujui (satu langkah, satu commit, izin per langkah)

1. Periksa hak baca `vg_v2` (baca-saja di VPS) dan susun DDL tabel bayangan.
2. Bangun perintah bayangan dan uji lokal pada 16 sesi yang sudah terbukti (harus nol selisih, bila tidak ada yang salah dengan perintahnya).
3. Anda menjalankan DDL; saya pasang perintah di timer perekam.
4. Pemeriksaan harian dengan `check_shadow.sql`, dicatat di [STATUS](../STATUS.md); hitungan 20 hari bursa dimulai.
5. Ringkasan hasil di [LOG](../LOG.md) dan perbarui [ROADMAP](../ROADMAP.md) (M6 sebagian).

## 7. Yang belum diketahui

- Hak baca `vg_v2` pada tabel input dan tabel Python.
- Apakah `compute` Python dua putaran (pass 1 dan 2) memberi hasil akhir yang sama dengan satu hitungan Rust bila dijalankan sesudah EOD selesai (paritas 16 sesi dibuat terhadap tabel akhir, sehingga seharusnya ya).
- Perilaku pada hari dengan data tidak lengkap (misalnya `broker_illiquid` berhenti karena disk): selisih bisa berasal dari data, bukan hitungan. Pembanding harus memisahkan keduanya.
