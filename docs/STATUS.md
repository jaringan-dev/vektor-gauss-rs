---
id: status
title: "Status proyek sekarang"
type: status
status: current
updated: 2026-12-09
stage: "4"
tags: [status, now, next, waiting, deadlines, resume]
aliases: [V2-PROGRESS.md]
supersedes: []
---

# Status proyek sekarang

Dokumen ini DITULIS ULANG di akhir setiap sesi (bukan ditambah). Riwayat ada di [LOG](LOG.md), rencana di [ROADMAP](ROADMAP.md), alasan keputusan di [DECISIONS](DECISIONS.md).

## Sekarang

Vektor Gauss v2 (Rust) sedang mengerjakan **tahap 4** (perekam harian). Selesai: 4.0 pra-cek VPS, 4.1 dokumen dan skema, 4.2 perekam inti `vg-record` (paritas persis dengan `freq_count` pada 938 hari: A 18385, B 353, C 2991), 4.3 skema `v2` dan role `vg_v2` terpasang di VPS dan diverifikasi. Per 2026-12-09:

- Tahap 0 sampai 3 selesai: scoring broker, komponen dan 40 tag, pemuat `vg-db`, lapisan teknikal dan setup, hitungan frekuensi lengan A/B/C.
- Parameter bagian C dan D **dibeku sebagai versi 2.0.0** (tag `freeze-v2.0.0`, lihat [FREEZE-1](registry/FREEZE-1.md)). Mengubah berkas beku = versi baru dan jam uji mulai dari nol.
- Periode tersegel 2025 sampai Desember 2026 dibuka **satu kali**: hasil `Inconclusive` (B 153 sinyal, perlu 300), lihat [SEALED-TEST-1](registry/SEALED-TEST-1.md). Jangan diulang.
- Produksi Python tetap berjalan di VPS sebagai sumber data harian dan acuan paritas baca-saja; tidak ada pekerjaan baru di sana ([D-018](DECISIONS.md#d-018-fokus-ke-rust-dokumen-pindah-ke-repo-ini)).

## Berikutnya

Tahap 4.4: dry-run `vg-record` di DB hidup (pertama kali `PgSource` jalan nyata). Ada satu pertanyaan terbuka: perekam butuh login baca untuk tabel produksi lewat TCP, sedangkan `vg_ro` belum punya sandi (lihat Menunggu pemilik). Lalu 4.5 bangun biner musl, pasang dan nyalakan timer, 4.6 laporan evaluasi dan D.5. Rencana lengkap: [ROADMAP](ROADMAP.md) tahap 4 dan [D-019](DECISIONS.md#d-019-perekam-harian-v2-menulis-ke-skema-v2-di-db-produksi-lewat-role-vg_v2-dijalankan-timer-di-vps).

## Menunggu pemilik

1. Daftarkan pertanyaan tambahan untuk forward, mis. lengan A dibanding semesta likuid? Harus sebelum data forward masuk; tidak mengubah parameter beku.
2. (Dijawab 2026-12-09; DDL 4.3 sudah dijalankan, [D-019](DECISIONS.md#d-019-perekam-harian-v2-menulis-ke-skema-v2-di-db-produksi-lewat-role-vg_v2-dijalankan-timer-di-vps).) Yang masih perlu: (a) cara perekam membaca tabel produksi: beri `vg_ro` sandi untuk login TCP (mengubah role yang sudah ada) atau buat role baca terpisah `vg_rec_ro`; (b) izin memasang biner dan timer di VPS (4.5).
3. Aturan `is_confirmed` (jendela flow 5 hari): hanya pemilik yang menetapkan.
4. Syarat 300 sinyal untuk uji forward: pada laju B sekitar 0,33 sampai 0,42 per hari itu butuh sekitar 2,9 sampai 3,7 tahun (estimasi). Terima, turunkan, atau ubah.
5. Konfirmasi: pengambilan IDX tetap Python (Rust diblok Cloudflare, tahap 0b) dan produksi Python terus berjalan sebagai sumber data.

## Tenggat

- **2026-12-09:** keputusan kuota feed arjum; paket berakhir sekitar 2026-12-17. Menentukan apakah data harian terus masuk.
- **2027-02-15 dan 2027-03-01:** evaluasi forward register produksi (v1); produksi Python tidak diubah sebelum itu.
- Tahap 7 (penggantian Python oleh Rust) paling cepat sesudah 2027-03-01.

## Cara melanjutkan

1. Baca [ROADMAP](ROADMAP.md), lalu cari apa pun lewat `python3 tools/kb.py search "pertanyaan"` (jangan membaca semua dokumen).
2. Cek kesehatan: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` dan `sha256sum -c freeze/v2.0.0.sha256`.
3. Data ada di `~/vg-data/` (di luar repo), dijelaskan di `data/MANIFEST.tsv`. Database: baca-saja lewat ssh dan psql; satu-satunya penulisan yang diizinkan adalah skema `v2` (D-019).
4. Selesai bekerja: tulis ulang dokumen ini, tambah entri di [LOG](LOG.md), tambah keputusan di [DECISIONS](DECISIONS.md), jalankan `python3 tools/kb.py lint`.
