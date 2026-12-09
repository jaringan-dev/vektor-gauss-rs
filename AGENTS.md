# vektor-gauss-rs: panduan untuk model AI apa pun

Rewrite Rust (v2) dari sistem analisis saham IDX. Pemilik berbahasa Indonesia: jawab dalam bahasa Indonesia, singkat, hasil dulu, dan jujur tentang yang belum diverifikasi.
Seluruh pengetahuan proyek ada di `docs/`. **Jangan membaca semuanya dan jangan menjawab dari ingatan.**

## Protokol konteks (lakukan berurutan)
1. Baca `docs/STATUS.md` (keadaan sekarang, berikutnya, menunggu pemilik, tenggat), lalu `docs/ROADMAP.md` (tahap dan tonggak).
2. Untuk fakta apa pun (angka, keputusan, definisi, alasan): `python3 tools/kb.py search "pertanyaan"`; isi utuh dengan `--full` atau
   `python3 tools/kb.py get <path#anchor>`. Pencarian berbasis kata kunci dengan sinonim Indonesia-Inggris; coba kata lain bila kosong.
   Kutip `path#anchor` dalam jawaban supaya pemilik bisa memeriksa. `docs/INDEX.md` memuat peta dokumen dan nama lama (`V2-*.md`).
3. Selesai bekerja: tulis ulang `docs/STATUS.md` (<= 80 baris), tambah entri bertanggal di `docs/LOG.md`, tambah keputusan di `docs/DECISIONS.md`,
   lalu `python3 tools/kb.py lint` (harus nol galat).

## Peta repo
`crates/vg-core` logika murni (README di dalamnya) · `crates/vg-db` pemuat baca-saja · `sql/` ekspor baca-saja, satu file per tujuan ·
`parity/` pembanding Python-Rust · `studies/` skrip studi · `spikes/` percobaan selesai · `freeze/` hash pembekuan dan log uji tersegel ·
`data/` kebijakan dan `MANIFEST.tsv` (datanya di `~/vg-data/`, di luar repo) · `docs/` seluruh dokumen · `tools/kb.py` pencari dokumen.

## Aturan keras (keputusan pemilik; alasan di `docs/DECISIONS.md`)
- **Produksi Python (`vektor-gauss-idx`) baca-saja**; tidak ada pekerjaan baru di sana atau di repo `idx` (arsip). Jangan ubah engine, ruleset, atau tag sebelum evaluasi forward 2027-02-15 dan 2027-03-01.
- **Database produksi: baca-saja** lewat ssh + psql (transaksi `READ ONLY`, `SET LOCAL ROLE vg_ro`, `ROLLBACK`), tanpa port forwarding; ekspor baru butuh izin pemilik. **Satu pengecualian sempit (D-019):** perekam v2 boleh menulis hanya ke skema `v2` lewat role `vg_v2`. DDL atau perubahan hak apa pun butuh konfirmasi pemilik atas teks finalnya saat itu.
- **Parameter 2.0.0 beku.** Dua belas berkas di `freeze/v2.0.0.sha256` (`params.rs`, `technical/*`, `setup/*`, `examples/final_test.rs`) tidak boleh diubah, termasuk komentarnya: mengubahnya = versi baru dan jam uji mulai dari nol. `tests/frozen.rs` menjaganya.
- **Periode tersegel 2025 sampai Desember 2026 sudah dibuka satu kali** (hasil `Inconclusive`). Jangan dijalankan ulang atau dipakai untuk menyetel apa pun.
- Data produksi tidak pernah di-commit (pengait `.githooks/pre-commit`; aktifkan sekali: `git config core.hooksPath .githooks`).
- Nama file dan folder dalam bahasa Inggris; isi dokumen boleh Indonesia. **Push ke GitHub hanya bila pemilik meminta.**
- Rencana yang diubah setelah melihat hasil adalah menipu diri sendiri: pertanyaan baru didaftarkan sebelum datanya dilihat.

## Perintah baku
`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` · `sha256sum -c freeze/v2.0.0.sha256` · `python3 tools/kb.py lint`
Lokal (sandbox, bukan bukti; lihat `local/README.md`, D-021): `local/vg init|load|sync|record DATE|web|check|status`
