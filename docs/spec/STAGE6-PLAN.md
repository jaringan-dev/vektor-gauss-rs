---
id: spec-stage6-plan
title: "Rencana tahap 6: EOD bayangan (disetujui pemilik 2026-12-12: hanya compute)"
type: spec
status: current
updated: 2026-12-12
stage: "6"
tags: [stage-6, shadow, eod, compute, parity, vg-sources, vg-cli, plan]
aliases: []
supersedes: []
---

# Rencana tahap 6: EOD bayangan

Disetujui pemilik 2026-12-12 (empat keputusan di bagian 5). Dikerjakan satu langkah satu commit; setiap perubahan di VPS (DDL, GRANT, pasang) hanya atas permintaan pemilik.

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

## 4. Rancangan (disederhanakan setelah langkah 1)

Tes `crates/vg-db/tests/live_parity.rs` sudah melakukan pembandingan yang dibutuhkan: memuat sesi dengan `vg_db::load_session`, menghitung dengan `vg_core`, lalu membandingkan dengan `signal_components` dan `signal_log` yang disimpan Python (16 sesi, nol selisih). Maka bayangan **tidak menyimpan nilai hitungan**; ia hanya menjalankan pembandingan itu tiap malam dan menulis **satu baris ringkasan**.

- **Perintah.** `vg-record shadow [--date D]`: memuat sesi lewat `PgSource` (role baca), menghitung, membandingkan sel demi sel (toleransi relatif 1e-9, sama dengan paritas sebelumnya) dan tag, lalu menulis satu baris ke `v2.shadow_runs`: status (`same`, `different`, `skipped`, `failed`), jumlah saham di kedua sisi, sel dibandingkan dan berbeda, selisih tag, dan 8.000 karakter pertama rincian selisih. Dijalankan oleh timer perekam yang sudah ada, sesudah perekaman, bukan timer baru.
- **Tidak menyentuh produksi.** Membaca tabel produksi; menulis hanya `v2.shadow_runs` (hanya-tambah, pemicu penolak ubah dan hapus, seperti `recorder_runs`).
- **Lulus bila.** 20 hari bursa dengan status `same`, atau `different` yang sebabnya dijelaskan dan dicatat (kriteria M2). Hitungan dimulai pada **malam pertama perintah berjalan di VPS** (tanggal dicatat di [STATUS](../STATUS.md)). Libur akhir tahun dapat menggeser selesai ke akhir Januari 2027.
- **Yang dibuktikan.** Hitungan Rust sama dengan Python pada data yang datang sesudah pembekuan. **Bukan** pengambilan data, notifikasi, atau urutan EOD (tetap Python).
- **Hari data kurang** (misalnya langkah broker berhenti): status `skipped` dengan alasan, bukan `different`, supaya selisih yang berasal dari data tidak terhitung sebagai selisih hitungan. Dasarnya: jumlah saham dan keberadaan baris `broker_levels` sesi itu.

## 5. Keputusan pemilik (2026-12-12: "setuju semua")

1. Tahap 6 dibatasi pada `compute` bayangan; pengambil data selain IDX dan orkestrasi EOD ditunda sampai sesudah keputusan kuota arjum dan 2027-03-01: **disetujui**.
2. Pengambilan data tetap Python: **disetujui**.
3. DDL tabel bayangan di skema `v2` dan hak baca tambahan: **disetujui**, dijalankan pemilik atas permintaan (draf di langkah 1).
4. Tanggal mulai: tidak disebut; dipakai malam pertama perintah berjalan (bagian 4).

## 6. Langkah kerja

1. **Hak baca `vg_v2` dan role pembaca: selesai 2026-12-12** (bagian 7).
2. **Selesai 2026-12-12 (bagian 9).** Bangun `vg-record shadow` dan uji pada 16 sesi yang sudah terbukti.
3. Pemilik menjalankan `sql/v2_shadow_schema.sql` dan `sql/v2_shadow_reader.sql` di VPS; sandi dan env tidak berubah (role dan URL perekam yang sama).
4. Pasang binary dan tambahkan pemanggilan ke timer perekam (atas permintaan).
5. Pemeriksaan harian dengan `deploy/check_shadow.sql` (baca-saja), dicatat di [STATUS](../STATUS.md); setelah 20 hari bursa, ringkasan di [LOG](../LOG.md) dan [ROADMAP](../ROADMAP.md) (M6 sebagian).

## 7. Hasil langkah 1: hak di VPS (diperiksa baca-saja, 2026-12-12)

- `vg_v2` (penulis perekam): hanya `INSERT` dan `SELECT` pada tiga tabel skema `v2` (`recorder_runs`, `setup_events`, `setup_snapshot`); **tidak ada** hak pada tabel `public`. Cukup untuk menulis `v2.shadow_runs` sesudah DDL; tidak perlu hak baru pada tabel produksi.
- `vg_rec_ro` (pembaca perekam, dipakai lewat `VG_RO_URL`): hanya `trading_calendar`, `price_bars`, `signal_components`, `broker_levels`. Pemuat sesi `vg-db` membaca dua belas tabel dan pembandingan membaca `signal_log`, jadi **kurang sepuluh `SELECT`**: `broker_flows`, `broker_inventory`, `corp_actions`, `disclosure_filings`, `disclosure_holdings`, `done_by_price`, `free_float_monthly`, `index_bars`, `ownership_monthly`, `signal_log`. Draf: `sql/v2_shadow_reader.sql` (hanya `SELECT`, belum dijalankan).
- `vg_ro` (role baca lama) sudah punya semuanya, tetapi sandinya milik produksi Python; tidak dipakai dan tidak disalin.
- Draf DDL: `sql/v2_shadow_schema.sql` (belum dijalankan). Diuji lokal dalam transaksi yang dibatalkan: tabel terbentuk, `INSERT` jalan, `UPDATE` ditolak, status di luar daftar ditolak.

## 8. Yang belum diketahui

- Waktu `vg-record shadow` pada data VPS (diperkirakan sekitar 2 detik hitung ditambah 1 sampai 2 detik muat).
- Aturan tepat pemisah `skipped` dan `different` (bagian 4) akan ditetapkan saat membangun perintah, dengan tes.
- Pada hari dengan data tidak lengkap, nilai tersimpan Python bisa sendiri tidak lengkap; pembanding hanya menilai hitungan, bukan kelengkapan.

## 9. Hasil langkah 2 (2026-12-12)

- **Kode.** Pembanding murni di `crates/vg-db/src/shadow.rs` (`compare`, `compare_session`; toleransi relatif 1e-8 dan mutlak 1e-12, sama dengan tes paritas sebelumnya) dan penulis baris di `crates/vg-record/src/shadow.rs`; perintah `vg-record shadow` di `main.rs`. Tes `live_parity` kini memanggil `compare_session`, jadi kode yang jalan tiap malam adalah kode yang diuji pada data nyata.
- **Uji nyata, baca-saja** (lewat ssh dan `psql`, 16 sesi 18 November sampai 9 Desember): 826 sampai 835 saham per sesi di kedua sisi, sekitar 40.800 sel per sesi, **nol selisih sel dan nol selisih tag** pada seluruh 16 sesi (199 detik, hampir semuanya ssh).
- **Uji lokal.** 9 tes baru (`201` lolos): toleransi, selisih satu sisi, selisih tag, kolom dalam urutan yang benar, status, SQL penulis (kutip, potongan 8000 karakter, waktu mulai tak bisa menyelipkan SQL). Cabang "bukan hari bursa" dan "Python belum menyimpan" dijalankan pada database lokal dengan `--dry-run`.
- **Aturan yang ditetapkan** (menutup butir bagian 8): status `skipped` hanya bila `signal_components` kosong sampai pukul 07:00 WIB hari berikutnya (sebelum itu perintah mencetak "waiting" dan tidak menulis apa pun, supaya timer 15 menit tidak menumpuk baris). Satu baris `same` atau `different` per sesi; perintah berikutnya melewatinya. Hari data kurang tidak dikecualikan: Rust dan Python membaca data yang sama, jadi hasilnya tetap sama bila hitungan sama.
- **Yang belum.** Pemuatan penuh pada data VPS lewat login `vg_rec_ro` (butuh `sql/v2_shadow_reader.sql`), penulisan ke `v2.shadow_runs` (butuh `sql/v2_shadow_schema.sql`), dan waktu jalan di VPS; semuanya langkah 3 dan 4. `deploy/check_shadow.sql` dibuat di langkah 4.

