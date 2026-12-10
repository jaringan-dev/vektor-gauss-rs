---
id: spec-prd
title: "PRD Vektor Gauss v2"
type: spec
status: current
updated: 2026-12-10
stage: "all"
tags: [prd, product, owner decisions, milestones]
aliases: [V2-PRD.md]
supersedes: []
---

# PRD Vektor Gauss v2

> Catatan 2026-12-09: dipindah dari repo `idx` (nama lama `V2-PRD.md`). Penyebutan repo `idx` dan folder `draft/` di bawah menggambarkan keadaan saat ditulis; dokumen v2 kini hidup di repo ini.

Versi 2.0, disetujui pemilik 9 Desember 2026. Menggantikan keenam docx di `draft/`. Rincian ada di dua dokumen pendamping:

| Dokumen | Isi |
|---|---|
| `docs/spec/PRD.md` (ini) | Apa yang dibangun, untuk siapa, kapan dianggap selesai |
| `docs/spec/ALGORITHMS.md` | Semua rumus, tag, indikator, setup, dan cara mengujinya |
| `docs/spec/RUST-DESIGN.md` | Arsitektur, data, urutan kerja, risiko |

`docs/spec/PRODUCTION-SPEC.md` tetap berlaku untuk produksi Python selama masa transisi.

## 1. Produk

Alat riset saham IDX untuk satu pemilik (swing, data harian). Versi lama berfokus bandarmologi, dengan beberapa ukuran
teknikal sebagai pelengkap. **Versi 2 menggabungkan bandarmologi dengan analisis teknikal** menjadi setup yang punya
status, zona masuk, dan trigger.

Tidak dibangun: eksekusi order, data intraday sebagai sinyal, model AI, skor komposit, fitur untuk banyak pengguna.

## 2. Keputusan pemilik (9 Desember 2026)

| # | Keputusan |
|---|---|
| P1 | v2 mengombinasikan bandarmologi dan teknikal |
| P2 | Sistem boleh menampilkan zona masuk dan trigger, termasuk label seperti PRIME dan HOLD |
| P3 | Memakai skema database yang sama |
| P4 | Rilis Rust pertama mencakup semuanya: engine, web, pengambil data, EOD |
| P5 | Arsitektur dan struktur algoritma dimatangkan di awal; penyesuaian boleh sambil jalan |

P2 mengubah aturan bahasa `AGENTS.md` bagian 5 (deskriptif saja) **untuk v2**. Produksi Python tidak berubah.

## 3. Keluaran per sesi

Untuk setiap saham yang diperdagangkan:

1. **Flow:** komponen, tag, BPI, HAKA, net kelompok broker (rentang).
2. **Teknikal:** tren, squeeze, breakout, jarak dari EMA20, support/resistance.
3. **Setup:** satu status (`PRIME`, `WATCH`, `LATE_MARKUP`, `DISTRIBUTION`, `WASH`, `NONE`, `N/A`).
4. Untuk `PRIME`: zona masuk, stop, level 1R/2R, keadaan trigger (`PENDING`, `TRIGGERED`, `CANCELLED`, `EXPIRED`).
5. **Status bukti** di samping setiap setup: `Not tested`, `Supported`, `Not supported`, `Inconclusive`.

## 4. Aturan produk yang tidak boleh dilanggar

| # | Aturan |
|---|---|
| R1 | Zona, trigger, dan level tidak pernah tampil tanpa status buktinya |
| R2 | Data kosong tampil N/A, tidak pernah 0 |
| R3 | Tidak ada angka dari masa depan: semua hitungan point-in-time |
| R4 | Rekaman sinyal forward hanya bisa ditambah, tidak ditimpa, dan membawa versi serta hash aturan |
| R5 | Perubahan aturan yang sudah dibekukan = versi baru, jam uji dari nol |
| R6 | Rahasia tidak masuk repo; dashboard tetap di balik login |

**Kejujuran soal harapan:** beberapa kerabat dekat setup ini sudah diuji dan gagal (`docs/spec/ALGORITHMS.md` bagian E). v2
dibangun untuk **menguji** gabungan itu dengan benar, bukan dengan anggapan bahwa hasilnya pasti menguntungkan.

## 5. Halaman

| Rute | Isi | Baru di v2 |
|---|---|---|
| `/` | Screener: harga, BPI, HAKA, overlap, divergensi, tag, status setup; filter cepat | Kolom dan filter setup, trend |
| `/stock/{ticker}` | Meter BPI, HAKA/HAKI, matriks overlap, riwayat 10 sesi, grafik | EMA20/50, S/R, zona dan stop pada grafik, riwayat setup |
| `/setups` | Setup aktif dan hasil yang sudah selesai | Halaman baru |
| `/eval` | Kinerja tag dan lengan A/B/C: n, interval, q, status | Panel A/B/C |
| `/system` | Status EOD, kuota, log, cakupan data | Filter `schema:` |

Halaman lain yang sudah ada di produksi tidak dipindahkan apa adanya: yang tumpang tindih digabung menjadi delapan halaman ([PAGES-PLAN](PAGES-PLAN.md), D-023, disetujui 2026-12-10), sesuai urutan di `docs/spec/RUST-DESIGN.md`. Gaya visual
"Quantitative Pro Terminal" (gelap, padat, angka tabular) berlaku untuk `vg-web`; ini pekerjaan tampilan dan tidak boleh
menghambat engine.

## 6. Kebutuhan non-fungsional

| Hal | Syarat |
|---|---|
| Kesetaraan | Lapisan flow Rust = Python, kolom demi kolom, sebelum menggantikan |
| Kecepatan | Diukur dulu pada Python; target ditetapkan dari angka itu |
| EOD | Aman diulang (idempoten); kegagalan satu saham tidak menghentikan yang lain; notifikasi Telegram dan healthcheck |
| Test | Setiap perubahan disertai test; `cargo test` dan `clippy` bersih sebelum commit |
| Kuota feed | Dipakai bersama produksi; Rust tidak memanggil feed selama berjalan paralel tanpa izin |
| Pemulihan | Rollback ke Python harus tetap mungkin sampai v2 berjalan 20 hari bursa sebagai produksi |

## 7. Kapan selesai

| Tonggak | Lulus bila |
|---|---|
| M1 Spesifikasi | Pemilik menyetujui tiga dokumen ini dan menjawab bagian 8 |
| M2 Flow | Komponen dan semua tag Rust = Python pada >= 20 sesi asli |
| M3 Teknikal dan setup | Test per rumus lulus; hitungan frekuensi A/B/C keluar; parameter dibekukan |
| M4 Bukti awal | Uji retrospektif A/B/C selesai dan statusnya tercatat |
| M5 Web | Halaman bagian 5 jalan di atas data yang sama |
| M6 Data dan EOD | Pengambil data Rust jalan bayangan 20 hari bursa dengan hasil sama |
| M7 Penggantian | Sesudah 1 Maret 2027, atas keputusan pemilik, dengan amandemen register |

Status sekarang: M1 lulus; sebagian M2 sudah ada (scoring broker setara pada 20 sesi asli).

## 8. Keputusan rancangan (disetujui pemilik, 9 Desember 2026)

Persetujuan ini bukan pembekuan: parameter baru dibekukan sesudah hitungan frekuensi (terjadi pada 2026-12-09 sebagai versi 2.0.0, lihat [FREEZE-1](../registry/FREEZE-1.md)) (`docs/spec/ALGORITHMS.md` F.4).

| # | Pertanyaan | Keputusan |
|---|---|---|
| Q1 | Parameter teknikal (EMA 20/50, squeeze persentil 10 dari 60 sesi, breakout 20 sesi, extension 3 ATR) | Seperti `docs/spec/ALGORITHMS.md` bagian C |
| Q2 | `PRIME` mensyaratkan flow akumulasi **dan** squeeze **dan** breakout | Ya; longgarkan hanya bila hitungan frekuensi menunjukkan terlalu jarang |
| Q3 | Rezim pasar menjadi syarat setup? | Tidak dulu; dipakai memecah hasil |
| Q4 | Bila uji menyatakan `Not supported`, zona tetap digambar? | **Sembunyikan garisnya**, tampilkan status. Sama dengan aturan situs sekarang |
| Q5 | Bila pustaka Rust tidak lolos Cloudflare IDX atau gagal membaca PDF KSEI | Bagian itu tetap Python, rilis lain jalan terus |
