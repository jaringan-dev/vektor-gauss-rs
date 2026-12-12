---
id: status
title: "Status proyek sekarang"
type: status
status: current
updated: 2026-12-12
stage: "4"
tags: [status, now, next, waiting, deadlines, resume]
aliases: [V2-PROGRESS.md]
supersedes: []
---

# Status proyek sekarang

Dokumen ini DITULIS ULANG di akhir setiap sesi (bukan ditambah). Riwayat ada di [LOG](LOG.md), rencana di [ROADMAP](ROADMAP.md), alasan keputusan di [DECISIONS](DECISIONS.md).

## Sekarang

Per 2026-12-10, **tahap 4 (perekam harian) selesai** dan pendaftaran pertanyaan forward **disetujui**. Forward berjalan sejak sesi 2026-12-10 (per 2026-12-12: 2 sesi forward, sinyal B 1 dari 300; lengan A 18 dan 15, C 2 dan 3).

- Tahap 0 sampai 3 selesai ([ROADMAP](ROADMAP.md)). Parameter bagian C dan D **beku sebagai 2.0.0** ([FREEZE-1](registry/FREEZE-1.md)): mengubah berkas beku = versi baru dan jam uji mulai dari nol. Periode tersegel 2025 sampai Desember 2026 dibuka **satu kali**, hasil `Inconclusive` ([SEALED-TEST-1](registry/SEALED-TEST-1.md)); jangan diulang.
- **Perekam berjalan** ([D-019](DECISIONS.md#d-019-perekam-harian-v2-menulis-ke-skema-v2-di-db-produksi-lewat-role-vg_v2-dijalankan-timer-di-vps)): `vg-record.timer` di VPS (tiap 15 menit 20:00 sampai 07:00 WIB) menulis ke skema `v2` lewat role `vg_v2`. Rekaman pertama: sesi 2026-12-09, 834 saham, A 23, B 0, C 0, berlabel `forward`, ditulis 00:15 WIB. Role baca `vg_rec_ro`; biner musl di `/home/ubuntu/vg-record/vg-record`; kredensial di `/home/ubuntu/.vg-record.env` (0600).
- **`vg-record eval` dan D.5 selesai dan teruji** ([D-020](DECISIONS.md#d-020-evaluasi-forward-dibaca-dari-ekspor-hasil-ditahan-sampai-minimum-d5-diturunkan-bukan-disimpan)): tabel identik dengan `final_test` beku pada 2023-2024 (`parity/eval_vs_final_test.sh`); pada baris forward menolak berjalan sebelum pendaftaran pertanyaan disetujui dan menahan angka return sampai B >= 300 sinyal dan >= 60 hari.
- Produksi Python tetap berjalan sebagai sumber data harian dan acuan paritas baca-saja; tidak ada pekerjaan baru di sana ([D-018](DECISIONS.md#d-018-fokus-ke-rust-dokumen-pindah-ke-repo-ini)). UI Rust v0 jalan lokal saja (lihat butir berikut); UI ada di tahap 5.

- **Peta halaman 8 butir (disetujui, [D-023](DECISIONS.md#d-023-peta-halaman-v2-delapan-halaman))** dan sistem tampilan bersama sudah jalan lokal: `/`, `/setups`, `/stock/{t}` (tab), `/eval`, `/system`, `/market`. Brokers (tab dominasi, Stalker, Inventory, Retail flow) dan Screener (tab Setup, Foreign flow, Broker flow, Price movers) dan Market (tab Summary, Sectors, Indices, Calendar, Groups) jalan lokal; data Market diisi `local/vg load-market` dari ekspor v1 dan tidak ikut `sync`. Halaman saham juga punya tab Ownership (KSEI) dan Seasonality. `/system` punya tab Coverage. Kedelapan halaman kini ada di versi lokal.
- **Data sumber v1 sudah diekspor** (34 tabel, 38,6 juta baris, plus 13 GB berkas mentah) ke `~/vg-data/`: lihat [V1-DATA](spec/V1-DATA.md). Sesi 2026-12-10 di ekspor itu belum lengkap.
- **Bisa dijalankan lokal** ([D-021](DECISIONS.md#d-021-lingkungan-lokal-sandbox-dan-vg-web-v0-baca-saja-hanya-loopback-bukan-bukti), `local/README.md`): `local/vg init`, `load`, `sync`, `record DATE`, `web`. Database `vg_rs_local` (sandbox, bukan bukti). `vg-web` v0 di `http://127.0.0.1:8088/` (`/`, `/stock/AVIA?date=2026-11-27` dengan indikator dan riwayat flow, `/eval`, `/health`). Perekam lokal menghasilkan 834 baris sesi 2026-12-09 yang identik dengan VPS. Belum ada autentikasi: jangan dipasang di VPS.

## Berikutnya

1. **Pemeriksaan berkala perekam** dengan `deploy/check_forward.sql` (cara di berkas itu): status `ok`, baris `forward` = jumlah saham, daftar sesi tanpa catatan forward kosong. Terakhir dicek 2026-12-12 21:15 WIB: semua terpenuhi (run 4, 5, 6 semuanya `ok`; sesi 2026-12-09, 10, 11 tercatat 834, 830, 834 saham, semua `forward`; tidak ada sesi terlewat; timer aktif).
2. Tahap 5 (`vg-web`): peta 8 halaman selesai dan terpasang di VPS (2026-12-12). Tidak ada halaman web yang tersisa kecuali Running trade langsung, yang menunggu perekam tahap 6. Pekerjaan web berikutnya hanya perapian kecil atas permintaan.

## Menunggu pemilik

Urut menurut mendesaknya:

1. **Konfirmasi: pengambilan IDX tetap Python** (Rust diblok Cloudflare, tahap 0b) dan produksi Python terus berjalan sebagai sumber data. Perekam v2 bergantung pada ini. Terkait: keputusan kuota feed arjum (paket berakhir sekitar 2027-01-02).
2. **`vg-web` terpasang di VPS** ([D-022](DECISIONS.md#d-022-akses-ke-vg-web-di-vps-terowongan-ssh)) sejak 2026-12-12; dibuka dengan `local/vg-tunnel`. Tab Pipeline (System) siap lokal 2026-12-12; sudah terpasang di VPS. Tab Insider (Screener) siap lokal 2026-12-12; terpasang di VPS. Tab Tape (halaman saham) siap lokal 2026-12-12; terpasang di VPS. Tab Financials terpasang di VPS 2026-12-12 (GRANT `sql/v2_web_role_financials.sql` dijalankan). Pencarian saham dan halaman Bantuan (`/help`) terpasang di VPS (GRANT `sql/v2_web_role_financials.sql` sudah dijalankan). Panel "Shadow compute (stage 6)" di tab Status halaman System siap lokal 2026-12-12; belum dipasang (menunggu izin Anda; `vg_web_ro` sudah punya SELECT pada `v2.shadow_runs`).
3. Pemeriksaan pagi otomatis (peringatan bila hari terlewat)? Sekarang manual. Bentuk peringatan perlu dipilih (email, atau berkas penanda).
4. Syarat 300 sinyal untuk uji forward: pada laju B sekitar 0,33 sampai 0,42 per hari itu butuh sekitar 2,9 sampai 3,7 tahun (estimasi). Terima, turunkan, atau ubah.
5. Aturan `is_confirmed` (jendela flow 5 hari): hanya pemilik yang menetapkan; tidak menghalangi apa pun sekarang.

6. **Tahap 6 (disetujui 2026-12-12, [STAGE6-PLAN](spec/STAGE6-PLAN.md)):** hanya `compute` bayangan. Langkah 1 (hak di VPS) selesai; draf `sql/v2_shadow_schema.sql` dan `sql/v2_shadow_reader.sql` siap, **dijalankan di VPS 2026-12-12 atas permintaan Anda**. Langkah 2 selesai: `vg-record shadow` dibangun dan lolos 16 sesi nyata (nol selisih), belum dipasang. Langkah 3a selesai (kedua berkas SQL dijalankan dan diverifikasi). Langkah 3b selesai 2026-12-12 22:37 WIB: binary baru dipasang (`vg-record.prev` = yang lama), `vg-shadow.timer` aktif (menit :07, 20:07 sampai 07:07 WIB). Hitungan 20 hari bursa **dimulai dari sesi 11 Desember** (baris pertama `same`, ditulis timer). Langkah 4: `deploy/check_shadow.sql` siap (baca-saja; jalankan seperti `check_forward.sql`); posisi 2026-12-12: **1 dari 20 hari `same`** (sesi 11 Desember), 0 `different`. Berikutnya: pemeriksaan harian tiap pagi hari bursa, bersama pemeriksaan perekam; kosong = lancar.

## Tenggat

- **Sebelum 2027-01-02:** keputusan kuota feed arjum. Paket Supporter berakhir sekitar tanggal itu (dashboard 2026-12-10: 23 hari lagi); sesudahnya kuota turun dari 61.000 ke 1.000 panggilan per hari, di bawah pemakaian hari kerja sekarang (sekitar 1.500 sampai 3.200). Menentukan apakah data harian terus masuk.
- **2027-02-15 dan 2027-03-01:** evaluasi forward register produksi (v1); produksi Python tidak diubah sebelum itu.
- Tahap 7 (penggantian Python oleh Rust) paling cepat sesudah 2027-03-01.

## Cara melanjutkan

1. Baca [ROADMAP](ROADMAP.md), lalu cari apa pun lewat `python3 tools/kb.py search "pertanyaan"` (jangan membaca semua dokumen).
2. Cek kesehatan: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` dan `sha256sum -c freeze/v2.0.0.sha256`.
3. Data ada di `~/vg-data/` (di luar repo), dijelaskan di `data/MANIFEST.tsv`. Database: baca-saja lewat ssh dan psql; satu-satunya penulisan yang diizinkan adalah skema `v2` (D-019).
4. Selesai bekerja: tulis ulang dokumen ini, tambah entri di [LOG](LOG.md), tambah keputusan di [DECISIONS](DECISIONS.md), jalankan `python3 tools/kb.py lint`.
