---
id: log
title: "Catatan progres bertanggal (log)"
type: log
status: current
updated: 2026-12-12
stage: all
tags: [progress, log, history, stages]
aliases: [V2-PROGRESS.md]
supersedes: []
---

# Catatan progres bertanggal

Log ini hanya ditambah, tidak ditulis ulang. Keadaan sekarang ada di [STATUS](STATUS.md); rencana di [ROADMAP](ROADMAP.md); alasan keputusan di [DECISIONS](DECISIONS.md).
Entri 2026-12-09 di bawah dipindah dari `V2-PROGRESS.md` di repo `idx` (kini arsip). Entri baru ditambahkan di bagian bawah, dengan tanggal mutlak.

## 2026-12-09: Tahap 2.1 selesai

`params`, `anomaly` (wash), `components` (bagian turunan harga dari
`_components`) dan `tags` (`_classify`, 40 tag) ada di `vg-core`. Kesetaraan diuji diferensial: `parity/tags_gen.py`
menjalankan kode produksi Python pada 2.500 kasus acak (2.156 saham diperdagangkan), `tests/tags_parity.rs`
membandingkannya; semua tag pernah menyala dan dua mutasi ambang uji tertangkap. Fixture 6 MB tidak di-commit
(`.gitignore`); tanpa file itu test hanya mencetak SKIPPED.

## 2026-12-09: Tahap 2.2a selesai

logika murni pemuat sudah di `vg-core`: `ownership/` (KSEI v1 dan
`ksei2_from_rows`), `disclosure/` (`non_market_reason`, arah v1 dan v2), `cohort/metrics.rs` (`_broker_metrics`) dan
`Components::apply_*` (menyalin hasil ke komponen, seperti `compute_day`). `parity/loaders_gen.py` menjalankan fungsi
produksi Python dengan kursor palsu (tanpa database) pada 3.000 kasus; `tests/loaders_parity.rs` membandingkan. Tiga
mutasi uji (ambang scripless, pola keterbukaan, urutan seri broker) tertangkap setelah generator diperbaiki; dua di
antaranya lolos pada percobaan pertama karena kasusnya belum menyentuh batas itu.

Yang **belum** ada di Rust: semua pembacaan database. Dua hal memang SQL, bukan logika murni, jadi ikut `vg-db` apa adanya:
free float (`_free_float`, termasuk cek reset harga referensi) dan hitungan keterbukaan 5/20 hari. Juga `_bars`, kalender,
IHSG, `_share_changes`, dan urutan `compute_day`.

## 2026-12-09: Tahap 2.2b, kesetaraan pada data asli

ekspor baca-saja (`sql/parity_tags_20s.sql`, role `vg_ro`,
20 sesi 12 November sampai 9 Desember, 36 MB, disimpan di luar repo) dijalankan lewat jalur murni `vg-core`
(`tests/real_tags.rs`) dan dibandingkan dengan yang disimpan produksi (`signal_components`, `signal_log`).

| Hasil | Angka |
|---|---|
| Saham-sesi dibandingkan | 16.636 (tidak ada selisih keberadaan baris) |
| Sesi 18 November sampai 9 Desember (16 sesi, 13.306 saham-sesi) | **nol selisih** pada 47 kolom dan pada semua tag |
| Sesi 12 sampai 17 November (4 sesi, 3.330 saham-sesi) | selisih di batas pasti broker (`bkr_foreign_net_lo/hi`, `finst_*`, `retail_div_state`), satu `rs_ihsg_20d` (BUVA), dan 88 tag `BROKER2-*` / `FOREIGN-INST2` yang hanya menyala di Rust |

Sebab 4 sesi awal: nilai tersimpan dihitung sebelum ruleset 2026-11-21.1 (commit produksi `d5f0bcd`: broker asing dorman
keluar dari batas pasti; retur memakai reset harga referensi IDX) dan tidak dihitung ulang. Bukti: fungsi produksi
Python pada masukan yang sama menghasilkan angka yang sama dengan Rust pada seluruh 3.330 kasus itu (batas). Yang
belum dibuktikan langsung: bahwa nilai tersimpan memang berasal dari kode sebelum `d5f0bcd`; itu penjelasan yang paling
cocok dengan riwayat commit, bukan hasil uji. `data_flags` tersimpan sebagai `sorted(set(...))`; test menyesuaikan.

Batas uji ini: sebagian logika pemilihan baris (ketersediaan baris KSEI, aturan free float, hitungan keterbukaan)
dikerjakan skrip Python `parity/tags_real.py`, bukan Rust, dan itu belum diuji terpisah; jendela harga mulai 8 Oktober,
jadi cek reset harga referensi untuk free float bulan September tidak lengkap. `aggr_*` tidak dibandingkan (butuh
`done_by_price`, tidak diekspor). Kriteria M2 ("sama pada >= 20 sesi asli") terpenuhi untuk 16 sesi secara persis dan 4
sesi dengan penjelasan di atas.

## 2026-12-09: Tahap 2.2c, `vg-db`

crate `vg-db` memuat satu sesi dengan 16 pernyataan SQL (tidak ada yang per
saham), memetakan sel teks ke tipe `vg-core`, dan `vg-core::evaluate_ticker` merakitnya seperti isi loop `compute_day`.
Pemilihan baris yang tadinya di skrip Python (KSEI tersedia, aturan free float, hitungan keterbukaan) kini SQL di
`vg-db`. Diuji pada database nyata, baca-saja: `tests/live_parity.rs` menjalankan SQL yang sama lewat `psql` dan
membandingkan dengan `signal_components` dan `signal_log`: **16 sesi (18 November sampai 9 Desember), 13.306 saham-sesi,
nol selisih** pada 42 kolom, `data_flags`, dan semua tag, termasuk `aggr_*` dan `FLOAT2`. Dua mutasi SQL diuji: umur free
float tertangkap (10 selisih); cabang `month_end + 7` pada KSEI v2 **tidak** tertangkap karena pada data terbaru cabang
`fetched_at` selalu menutupinya (hanya berlaku untuk bulan yang di-backfill).

Batas: jalur `psql` dipakai karena `sshd` VPS memakai `AllowTcpForwarding remote`, sehingga program di laptop tidak bisa
menyambung ke Postgres (saya tidak menyiasatinya). Karena itu `PgSource` (driver `postgres`, protokol simple-query)
lulus kompilasi dan clippy tetapi **belum pernah dijalankan pada database hidup**; itu terjadi saat kode berjalan di VPS
(tahap 6). Sesi 12 sampai 17 November tidak diulang di sini (lihat 2.2b).

## 2026-12-09: Tahap 3a selesai

`vg-core::technical` (deret harga disesuaikan, EMA20/50, ATR14 teknikal,
lebar Bollinger, squeeze, squeeze_recent, r20/s20, breakout, extension, rasio volume naik/turun, rezim) dan
`vg-core::setup` (keadaan flow, urutan status D.2, zona masuk D.3 dengan fraksi harga, trigger D.4, lengan A/B/C F.1).
Diuji: 26 test dengan angka hitungan tangan dan 600 deret acak terhadap acuan Python polos yang independen
(`parity/ta_gen.py`). Keduanya saya tulis dari teks `docs/spec/ALGORITHMS.md`, jadi menangkap salah-hitung tetapi **tidak** salah
baca spesifikasi.

Hal yang saya putuskan sendiri karena teksnya tidak menentukan (periksa, ubah bila tidak sesuai):
- Persentil ke-10 memakai interpolasi linear (default numpy), pada 60 nilai `bbw20` sesi sebelumnya.
- `squeeze` memakai `<=`; `breakout` memakai `>` (ketat); `trend` UP/DOWN memakai ketidaksamaan ketat.
- "Riwayat minimum 20" untuk `r20`, `s20`, `breakout` dan rasio volume saya baca 20 sesi **sebelum** hari t, jadi butuh
  21 sesi (rasio volume juga butuh close sebelum sesi pertama jendelanya).
- "Indikator wajib" untuk status `UNKNOWN` = `trend`, `atr14_ta`, `extension`, `squeeze_recent`, `breakout`. Akibatnya saham
  dengan riwayat < 150 sesi (EMA50 butuh 3 x 50) selalu `UNKNOWN`/N/A, termasuk untuk status Wash dan Distribution.
- Rezim `BEAR` = indeks di bawah EMA50 **dan** kurang dari separuh saham likuid di atas EMA50-nya; selain Bull dan Bear
  adalah `NEUTRAL` (termasuk tepat 50%).
- `cost3` kosong bila salah satu dari tiga pembeli teratas tidak punya `val` atau `avg_price` positif.
- Volume tidak disesuaikan terhadap aksi korporasi; harga ya.
- D.5 (keluar sesudah trigger) belum dibuat; itu bagian evaluasi (tahap 4).

## 2026-12-09: Tahap 3b selesai

ekspor baca-saja 360 sesi (`sql/freq_prices_360s.sql`, 26 MB, di luar repo) dan program
`examples/freq_count.rs`. Hasil lengkap di `docs/studies/FREQUENCY-ABC.md`: A 3.671 ticker-hari, C 757 (bergerombol), **B 66 dalam 210
hari**, kurang dari seperlima syarat 300. Pelonggaran satu angka paling banyak menggandakan B. Koreksi: flow tersimpan ada
sejak 2 Januari 2023 (938 sesi), bukan hanya ~25 sesi; asal data sebelum 2 November 2026 sudah diperiksa: backfill (910 sesi, diambil 27 September sampai 13 November 2026), tidak point-in-time, cakupan 98 sampai 99% nilai transaksi. `TechParams`
(default = usulan) ditambahkan supaya parameter bisa diubah satu per satu dan nanti dibekukan.

## 2026-12-09: Tahap 3b, tambahan: ekspor 1.100 sesi dan hitungan 938 hari

ekspor 1.100 sesi (`sql/freq_prices_1100s.sql`, 73 MB) dan hitungan 938 hari (2023 sampai 2026,
retrospektif): B 353 ticker-hari pada 268 hari dari 149 saham, tersebar antar tahun. Syarat F.2 retrospektif terpenuhi
tanpa melonggarkan. Masalahnya laju forward (0,38/hari): 300 sinyal butuh sekitar 790 hari bursa.

## 2026-12-09: Studi broker_levels 2023-2024

`broker_levels` diekspor (14,1 juta baris, `~/vg-data/`, di luar repo); 2025+ tersegel. Hasil ukuran di `docs/studies/BROKER-LEVELS-2023-2024.md` (tangga top-25 menutup 99,7% nilai, `bpi3` tersimpan = hitungan ulang 100%, `bpi3` adalah indeks harian).

## 2026-12-09: Studi return 2023-2024 (eksplorasi)

`docs/studies/RETURN-2023-2024.md`. 7 varian, 14 uji, semua selang memuat 0, p Holm = 1,0; baseline B - C = +0,19% (p 0,55), B - A = 0,00% (p 0,94); semua lengan rugi setelah biaya. Tidak ada alasan mengubah parameter usulan. 2025+ tetap tersegel. Keputusan: bekukan usulan lalu buka 2025-2026 satu kali (disarankan), atau berhenti.

## 2026-12-09: Opsi A dijalankan

parameter usulan dibekukan sebagai 2.0.0 (hash manifest `4b5c1a7a...`), aturan keputusan didaftarkan, lalu periode tersegel dibuka satu kali: `Inconclusive` (B 153 sinyal, B-C -0,10% p 0,99; B-A -0,64% p 0,34; semua lengan rugi setelah biaya). Forward dimulai sesudah 9 Desember 2026; perekam harian v2 (tahap 4) belum ada.

Berikutnya: tahap 4 (skema v2 dan perekam harian), D.5, dan keputusan atas pertanyaan tambahan forward.

## 2026-12-09: Perapihan repo, tarif broker terverifikasi, dokumen pindah ke repo ini

Repo `vektor-gauss-rs` dirapikan: ekspor SQL dipindah ke `sql/` dengan nama menurut tujuan, skrip studi ke `studies/`, data di `~/vg-data/` dengan `data/MANIFEST.tsv`, dan pengait pra-commit menolak file data. Tarif broker pemilik (0,15% beli + 0,25% jual = 0,40% pulang-pergi) mengonfirmasi biaya 0,4% ([D-015](DECISIONS.md#d-015-biaya-transaksi-04-terverifikasi-dengan-tarif-broker-pemilik)). Atas keputusan pemilik ([D-018](DECISIONS.md#d-018-fokus-ke-rust-dokumen-pindah-ke-repo-ini)) seluruh dokumen v2 dipindah dari repo `idx` ke `docs/` di repo ini, ditata siap-RAG dengan pencari lokal `tools/kb.py` ([D-016](DECISIONS.md#d-016-konteks-ai-dokumen-siap-rag-dengan-indeks-pencarian-lokal)), dan `AGENTS.md` menjadi pintu masuk model apa pun. Berkas beku tidak disentuh (hash tetap cocok).

## 2026-12-09: Tahap 4.0 dan 4.1 (pra-cek VPS, keputusan D-019, skema)

Pemilik memilih skema `v2` di DB produksi dengan role tulis khusus dan perekam di VPS lewat timer terpisah ([D-019](DECISIONS.md#d-019-perekam-harian-v2-menulis-ke-skema-v2-di-db-produksi-lewat-role-vg_v2-dijalankan-timer-di-vps)). Pra-cek VPS (baca-saja): tidak ada `rustc` (biner dibangun di laptop, target musl), 9,6 GB disk bebas, RAM 3,6 GB, Postgres 16.15, TCP loopback memakai `scram-sha-256`; EOD Python 18:45 dengan percobaan ulang sampai 06:59, penanda selesai `run_log` fase `edge_inference`. `sql/v2_schema.sql` ditulis (belum dijalankan): tiga tabel hanya-tambah, pemicu cap waktu dan label `forward`/`late` di sisi server, role `vg_v2` tanpa hak di `public`. Tidak ada penulisan ke VPS sejauh ini.

## 2026-12-09: Tahap 4.2 selesai (perekam inti, paritas dengan freq_count)

Crate `crates/vg-record` (biner `vg-record`): `record [--date] [--dry-run]` untuk satu percobaan, `parity --tsv` untuk paritas tanpa database. Isi: `compute.rs` (baris per saham yang bertransaksi, lengan A/B/C, status, zona D.3 dengan `cost3` dari tiga pembeli teratas), `gate.rs` (gerbang kelengkapan: price_bars, signal_components dan tangga pembeli broker_levels masing-masing minimal 90% dari sesi sebelumnya), `sqlgen.rs` (satu transaksi, `ON CONFLICT DO NOTHING`, ticker divalidasi, angka tak hingga menjadi NULL). **Hasil:** `parity/record_vs_freq_count.sh 938` memberi A 18385, B 353, C 2991, 268 hari dengan B, identik dengan `freq_count`; 20 hari terakhir juga identik (A 352, B 3, C 27). 9 tes unit, termasuk tes bahwa `FREEZE_FINGERPRINT` sama dengan sha256 `freeze/v2.0.0.sha256`. Berkas beku tidak berubah.

Koreksi terhadap rencana: kalender sesi diambil dari tabel `trading_calendar` (ada), bukan disimpulkan dari `price_bars`; penanda selesai EOD Python (`run_log`) tidak dipakai agar perekam tidak bergantung pada urutan internal Python; zona D.3 sudah ikut karena `broker_levels.avg_price` ada. Yang belum teruji: jalur tulis (`vg_v2`) dan `PgSource` di DB hidup (4.3 dan 4.4).

## 2026-12-09: Tahap 4.3 selesai (skema `v2` dan role `vg_v2` terpasang di VPS)

Setelah pemilik menyetujui teks apa adanya, `sql/v2_schema.sql` (sha256 `309b159bfafcacb0b8203bff1adfca0c0c827f6f80b8afc08919dab710b60b79`) dijalankan sekali sebagai postgres dalam satu transaksi; keadaan awal bersih (skema dan role belum ada). Sandi `vg_v2` dibuat di VPS (`openssl rand`), dimasukkan lewat stdin dan disimpan di `/home/ubuntu/.vg-record.env` (mode 0600); tidak pernah ditampilkan atau masuk repo.

Verifikasi (semua uji tulis di transaksi yang di-rollback; sisa baris 0/0/0): `vg_v2` **ditolak** membaca dan menulis tabel `public`, membuat tabel di `public` maupun `v2`, `UPDATE`/`DELETE`/`TRUNCATE` pada `setup_snapshot`, dan menonaktifkan pemicu (bukan pemilik); **boleh** `INSERT` ke `setup_snapshot` (pemicu menimpa `computed_at` dengan `now()` dan memberi `evidence=forward` untuk sesi 2026-12-09) dan ke `recorder_runs` (nilai `status` di luar daftar ditolak oleh CHECK). Sebagai postgres, pemicu `refuse` menolak `UPDATE` dan `DELETE` (`append-only`), dan sesi lama (2026-12-01) diberi `evidence=late`. `vg_ro` dapat membaca skema `v2` dan `public`, tetapi ditolak menulis. Tabel produksi tidak berubah (`price_bars` terakhir ditulis 18:45 oleh EOD Python). Catatan: urutan `run_id` sudah maju karena uji yang di-rollback (urutan tidak dikembalikan), tidak berpengaruh.

## 2026-12-09: Role baca `vg_rec_ro` terpasang

Atas pilihan pemilik (role baru, `vg_ro` tidak diubah), `sql/v2_reader_role.sql` (sha256 dimulai `7e9b9706...`) dijalankan sekali sebagai postgres; role belum ada sebelumnya. Sandi dibuat di VPS dan ditambahkan sebagai `VG_RO_URL` ke `/home/ubuntu/.vg-record.env` (0600). Verifikasi sebagai `vg_rec_ro` lewat TCP: membaca `trading_calendar` (terakhir 2026-12-09), `price_bars` (945 baris), `signal_components` (360 dengan bpi3), `broker_levels` (360 ticker dengan pembeli 1-3) dan `v2.recorder_runs`; **ditolak** membaca tabel lain (`run_log`), menulis `v2` atau `public`, dan `UPDATE` bahkan dalam transaksi `READ WRITE` (tidak ada hak).

## 2026-12-10: Tahap 4.4 selesai (dry-run di DB hidup, `PgSource` pertama kali jalan nyata)

`rustup target add x86_64-unknown-linux-musl` di laptop, lalu `cargo build --release --target x86_64-unknown-linux-musl -p vg-record`: biner statis 2,2 MB (sha256 dimulai `6777356c...`), disalin ke `/home/ubuntu/vg-record/vg-record` (folder baru; tidak ada yang lain di VPS disentuh). Dry-run memakai `vg_rec_ro` lewat TCP loopback: 3,3 detik, memori puncak 216 MB (RAM tersedia 2,3 GB), dijalankan dengan `nice -n 10`.

**Hasil sama dengan paritas lokal (ekspor) pada lima sesi:** 2026-12-09 A 23, B 0, C 0; 2026-11-27 A 26, B 1 (AVIA), C 2; 2026-11-30 A 18, B 1 (ITMG), C 4; 2026-12-02 A 11, B 1 (FPNI), C 4; 2026-12-04 A 18, B 0, C 2. Zona D.3 tercetak untuk setiap B (misal AVIA 316-324, stop 304). Sabtu 2026-12-05 dan 2026-12-11 dilaporkan "bukan hari bursa", keluar 0. Tanpa `--date`, sesi bawaan = hari bursa terakhir sampai hari ini (WIB). Dry-run tidak menulis apa pun (`v2.setup_snapshot` dan `v2.recorder_runs` tetap 0 baris).

Batas yang diketahui: bila baris kalender hari itu tidak pernah muncul (EOD Python gagal total), perekam tidak menulis `missed` karena tidak tahu hari itu hari bursa; ketiadaan baris `recorder_runs` hari itu terlihat pada pemeriksaan pagi di 4.5.

## 2026-12-10: Tahap 4.5 selesai (timer terpasang, rekaman forward pertama)

Atas persetujuan pemilik dipasang `/etc/systemd/system/vg-record.service` dan `vg-record.timer` (berkas sumber di `deploy/`): `Type=oneshot`, pengguna `ubuntu`, `Nice=10`, `IOSchedulingClass=idle`, `CPUWeight=20`, `MemoryMax=700M`, `ProtectSystem=strict`, `NoNewPrivileges`; jadwal tiap 15 menit pukul 20:00-23:45, 00:00-06:45, dan 07:00 WIB. `systemd-analyze verify` lulus (satu peringatan URL pada `Documentation=` diperbaiki sebelum dipasang). Unit Python (`vg-web`) dan jadwal cron tidak disentuh; `vgauth` tercatat tidak aktif tetapi tidak pernah berjalan sejak boot (tanpa catatan journal), tidak berkaitan.

**Rekaman pertama:** timer menyala 2026-12-10 00:15:01 WIB, selesai 00:15:05 (1,2 detik CPU): sesi 2026-12-09, 834 saham, A 23, B 0, C 0, `evidence=forward` seluruhnya (ditulis 00:15:05, sebelum 08:00 WIB), `recorder_runs` baris `ok`, binary `78d889984924`. Satu panggilan manual berikutnya mencetak "already recorded" dan tidak menulis apa pun (idempoten). `deploy/check_forward.sql` adalah pemeriksaan pagi baca-saja. Sesi 2026-12-03 sampai 2026-12-08 sengaja tidak direkam (akan berlabel `late`, bukan bukti).

## 2026-12-10: Tahap 4.6 selesai secara kode (`vg-record eval`, D.5)

**Pustaka:** `eval.rs` (pengukuran F.2: masuk VWAP t+1, keluar close t+5, penyesuaian reset harga acuan, biaya 0,4% + 1 tick, selisih berpasangan per hari, bootstrap blok, Holm atas dua pertanyaan utama, ditambah pertanyaan sekunder A dibanding semesta di luar keluarga Holm), `d5.rs` (D.4 dengan `evaluate_trigger` beku, D.5: stop menang bila stop dan target tersentuh pada sesi yang sama, 20 sesi, hasil dalam R), `export.rs` (pembaca TSV). **Tes:** 18 tes unit dan 4 tes CLI; tes bahwa konstanta `eval.rs` sama dengan `final_test.rs`; enam tes siklus hidup D.4/D.5.

**Paritas:** `parity/eval_vs_final_test.sh` pada 2023-01-02 sampai 2024-12-31 (sebelum periode tersegel; keduanya tidak memuat data 2025+): 8 baris tabel identik (universe 73.775 sinyal, A 9.430, B 197 pada 158 hari, C 1.219; B-C +0,19% p 0,545; B-A -0,00% p 0,942). Pengamatan eksplorasi pada periode itu: A dibanding semesta +0,18% (-0,01% .. +0,39%), p 0,067. Itu dicatat terbuka di pendaftaran sebagai asal hipotesis, bukan bukti.

**Pengaman yang ditegakkan kode:** `eval` pada baris forward menolak berjalan tanpa baris `Disetujui pemilik: <tanggal>` di [FORWARD-QUESTIONS-1](registry/FORWARD-QUESTIONS-1.md) (draf ditulis, belum disetujui) dan menahan semua angka return sampai B >= 300 sinyal dan >= 60 hari; `--explore` menolak rentang yang menyentuh 2025-01-01 sebelum membaca berkas apa pun. Keputusan: [D-020](DECISIONS.md#d-020-evaluasi-forward-dibaca-dari-ekspor-hasil-ditahan-sampai-minimum-d5-diturunkan-bukan-disimpan). Yang belum ada: `eval` atas baris forward nyata (hanya ada satu sesi, dan t+5 belum terjadi); tahap 4 ditutup setelah pemeriksaan pagi 2026-12-11.

## 2026-12-10: Lingkungan lokal dan `vg-web` v0 (tahap 5 dimulai)

**L1:** `local/vg` (`init`, `load`, `sync`, `record`, `web`, `check`, `status`). Database `vg_rs_local`; definisi tabel dari `pg_dump -s` atas `vg_local` tanpa menyentuh isinya. Pemuatan ekspor 3 menit 21 detik; jumlah baris sama dengan berkas (kalender 1.100, harga 1.003.550, indeks 1.100, flow 308.969, broker_levels 14.112.441, sampai 2026-12-09). `sync --from 2026-12-04` mengambil ulang 4 sesi dari VPS lewat ssh baca-saja dan hasilnya identik dengan data sebelumnya.

**L2:** `vg-record record` lokal untuk 2026-12-09: 834 saham, A 23, B 0, C 0; md5 gabungan semua kolom per saham sama dengan baris di VPS. Dry-run 2026-11-27, 11-30, 12-02 memberi AVIA, ITMG, FPNI dengan zona yang sama seperti VPS. Refaktor: `load.rs` dan `forward.rs` dipindah ke pustaka `vg-record` (perilaku tak berubah; paritas `eval_vs_final_test` dan `record_vs_freq_count` tetap lulus).

**L3:** crate `vg-web` (`tiny_http`, HTML ditulis tangan dengan `esc`). Diperiksa dengan `curl`: `/` 200, `/stock/AVIA?date=2026-11-27` 200 (zona 316 sampai 324, stop 304, sepuluh pembeli dan penjual), `/eval` 200 (angka return tidak tampil), `/health` 200, ticker tak dikenal dan ticker berisi markup 404, tanggal salah 400; soket hanya di `127.0.0.1`; `VG_WEB_ADDR=0.0.0.0:...` ditolak (kode keluar 2). 6 tes unit (escape, aturan ticker, loopback, halaman `/eval` tanpa angka).

**Tidak disentuh:** `vg_local`, VPS (perekam dan timer tetap versi `78d889984924`, hanya dibaca), 12 berkas beku (hash lulus), periode tersegel, FORWARD-QUESTIONS-1. Pemeriksaan pagi 2026-12-11 tetap syarat penutupan tahap 4.

## 2026-12-10: `vg-web` tes rute dan halaman `/stock` lebih lengkap

**Tes rute:** penanganan permintaan dipindah ke pustaka dan diuji dengan `Source` palsu (200 dengan spanduk, 404, 400, galat database tidak bocor, `/eval` tanpa angka return). Ketemu bahwa `parse_date` bersama menerima bulan 13 dan bentuk pendek; `vg-web` kini memakai `valid_date` ketat (CLI tidak diubah).

**`/stock`:** menambah indikator teknikal sesi (EMA20, EMA50, ATR14, lebar Bollinger, squeeze, resistance dan support 20, breakout, extension, volume naik/turun) lewat `vg_core::technical` yang sama dengan perekam, dan riwayat flow 20 sesi (bpi3, overlap3, status) beserta jumlah sesi ACCUMULATING beruntun. Pemeriksaan AVIA 2026-11-27: EMA20 316,65 (zona 316 sampai 324, stop 304 cocok), flow 20 sesi sama dengan `signal_components`, beruntun 2 sesi. Belum dibandingkan dengan halaman Python `/stock`.

## 2026-12-10: Peta halaman, sistem tampilan, `/setups` (D-023 usulan)

**Pemeriksaan situs produksi (Chrome, sesi pemilik, hanya baca):** 25 halaman dibaca. Tumpang tindih: `/today` identik dengan `/market`; beranda mengulang `/market`, `/movers`, `/rotation`, `/calendar`, `/track-record`, `/screener`, `/ranking`; `/screener`, `/ranking` dan `/movers` memuat tabel yang sama; `/track-record`, `/research`, `/risk-test` tiga halaman bukti; `/inventory`, `/transaction-chart`, `/balance`, `/seasonality` per saham. Hasilnya peta 8 halaman di [PAGES-PLAN](spec/PAGES-PLAN.md) dan D-023 (usulan; Business groups, Seasonality, Running trade dilebur atau ditunda atas pilihan pemilik).

**Kode:** `crates/vg-web/src/ui.rs` (token CSS gelap dan terang, tata letak, bilah samping dengan 7 butir rencana dan penanda "not in local build", kotak pencarian `/go`, komponen tabel, kartu angka, tab `?tab=`, lencana bukti, sparkline SVG, blok lipat). Halaman dipindah ke komponen itu: `/` (Today ramping), `/setups` (baru: tab B, A, C, zona, 1R, 2R dari `d5::zone_from`), `/stock/{t}` (tab Overview, Broker flow, Setup dan bukti), `/eval` (tab Forward dan Sealed; angka return tetap ditahan), `/system` (`/health` beralih 301). 22 tes `vg-web` (escape di semua komponen dan halaman, tab tak dikenal, alihan, tanggal salah 400, galat tidak bocor). Diperiksa di Chrome pada 127.0.0.1:8088; tabel lebar menggulir di dalam kartunya.

**Belum:** Screener, Market, Brokers (butuh ekspor data tambahan), keadaan trigger di `/setups`, tab Kepemilikan dan Musiman di `/stock`.

**Persetujuan:** pemilik menyetujui D-023 (peta 8 halaman) pada 2026-12-10 setelah melihat halaman di localhost. D-022 (akses VPS) tetap usulan.

## 2026-12-10: Data arus broker harian dan halaman Brokers (tab dominasi)

**Data:** ekspor baca-saja `broker_flows_full` dari VPS (`sql/flows_export.sql`, transaksi `READ ONLY`, role `vg_ro`, 5 menit 16 detik, 99,7 MB terkompresi, 7.391.597 baris, 2023-01-02 sampai 2026-12-09). Dimuat ke `vg_rs_local` (`local/vg load-flows`, 2 menit 7 detik, 857 MB di Postgres lokal); jumlah baris sama dengan berkas; `sync` kini ikut membawa arus broker. Tabel lokal tanpa `fetched_at` dan `raw_sha`.

**Halaman `/brokers` (tab "One broker over half"):** aturan sama dengan `dominant.py` produksi: hanya tabel lengkap (jumlah beli dan jual beda paling banyak 1%), nilai hari = jumlah beli semua broker, porsi harus di atas 50%, seri jatuh ke kode broker yang lebih besar, pilihan nilai minimum dibatasi daftar putih. **Paritas dengan Python:** fungsi `shape` produksi disalin apa adanya dan dijalankan pada data lokal; daftar saham, broker, dan persentase di halaman Rust sama persis pada 6 hari uji (2026-12-09 dengan minimum Rp1M dan 0, 11-27, 11-16, 11-20 dengan Rp5M, 12-03). Hasil 2025-03-14 berbeda hanya karena pemilih tanggal terbatas 20 sesi terbaru dan jatuh ke sesi terbaru, sama seperti produksi. Tidak ada stock-day tidak lengkap di data nyata, jadi cabang itu hanya teruji lewat tes unit.

**Belum:** penanda "crossing day" (butuh `nonreg_value` di `price_bars`), tab per broker (stalker), tab Retail flow dan Inventory.

## 2026-12-10: Brokers, tab Stalker dan Inventory

Dua tab baru di `/brokers` (`?tab=stalker`, `?tab=inventory`), aturan dari `stalker.py` dan `inventory.py` produksi: hanya hari dengan tabel lengkap (beli dan jual beda paling banyak 1%); Stalker tidak menampilkan apa pun bila kurang dari separuh stock-day lengkap; Inventory tidak menampilkan apa pun bila kurang dari 80% hari ber-baris lengkap; asing = daftar bersama `FOREIGN_BROKERS`. Logika murni di `stalker.rs` dan `inventory.rs` (10 tes unit), SQL di `app.rs`, grafik garis SVG di `ui::lines_chart`. Tanpa kandil harga (belum), tanpa tombol-tombol lanjutan produksi.

**Pemeriksaan silang:** SQL terpisah pada data lokal sama persis dengan halaman: Stalker AK 5 hari (5 saham teratas, net dan hari di sisinya) dan Inventory BBCA 1M (BK 948,55 mi 13/21; BB 539,62 mi 13/20; KZ 482,29 mi 13/21). Ini cek terhadap SQL sendiri, bukan menjalankan kode Python produksi. Tidak disebut paritas Python.

Keduanya deskriptif: **Not tested** sebagai sinyal.

## 2026-12-10: Screener (tab Foreign flow dan Broker flow) dan ekspor penuh data sumber v1

**Screener `/screener`:** tab "Foreign flow" (arus asing IDX dari `price_bars.foreign_buy_vol/foreign_sell_vol`: selisih lembar kali harga rata-rata hari itu; jendela sesi itu sendiri atau 5 sesi sebelumnya; terdaftar bila rata-rata nilai minimal Rp1M per sesi dan net minimal 5% nilai atau Rp50M) dan tab "Broker flow" (net broker asing dan ritel dari `broker_flows_full`, hanya saham dengan tabel lengkap di semua hari jendela). Aturan dari `foreignflow.py` dan `ranking.py` produksi. **Paritas dengan produksi:** nilai `signal_components.nff_w1` 2026-12-09 untuk GOTO, BBCA, ASII, ANTM, ICBP, MEDC sama sampai dua desimal dengan halaman, dan jumlah saham terdaftar sama (57 beli, 99 jual). Tab broker sama dengan SQL independen (3 teratas dua daftar). Tab Movers (harga) belum dibuat.

**Ekspor v1:** `local/export_v1.py` mengekspor tabel sumber (arjum, IDX, KSEI) penuh (`SELECT *`) dari VPS dalam transaksi `READ ONLY` role `vg_ro` ke `~/vg-data/v1` (di luar git) dengan skema, jumlah baris yang diperiksa terhadap `count(*)` di transaksi yang sama, dan checksum. `local/vg load-v1 TABLE` memuat satu tabel ke database lokal; `price_bars` dimuat ulang penuh (1.420.355 baris, dari 2020-01-02, kolom asing dan `nonreg_*` kini terisi).

**Ekspor selesai (21:53 WIB):** 34 dari 34 tabel, 38.566.682 baris, checksum cocok. `broker_flows_full` sempat gagal sekali (koneksi ke VPS terputus) dan diulang; ssh kini memakai keepalive. Empat ekspor tabel besar sebelumnya gagal karena batas `statement_timeout` 30 menit (kesalahan saya), dinaikkan ke 8 jam. Berkas mentah 13 GB disalin dan diperiksa terhadap `raw_artifacts`. Inventaris: [V1-DATA](spec/V1-DATA.md).

## 2026-12-10: Screener, tab Price movers

`/screener?tab=movers`: lima papan (gainer, loser, value, volume, frequency), 20 teratas, tiga pemimpin tiap papan, saklar "Liquid only" (nilai di atas Rp5M) dan "Regular board only"; aturan dari `movers.py` produksi (`crates/vg-web/src/movers.rs`, 4 tes). `/movers` dialihkan (301). **Paritas dengan Python:** fungsi `rank` produksi dijalankan pada data lokal; urutan saham sama persis pada 100 kombinasi (5 sesi, 5 papan, 4 saklar). Yang diperiksa urutan saham, bukan format angka. Blok "From the data feed" produksi (market cap dan daftar milik feed) tidak dibuat.

## 2026-12-10: Brokers, tab Retail flow

`/brokers?tab=retail`: net broker ritel (YP, XL, XC, PD, AG, CP; daftar heuristik) per saham selama 15 sesi terakhir tabel broker lengkap, dua sisi penuh, urut rupiah atau porsi; aturan dari `retailflow.py` produksi (`crates/vg-web/src/retail.rs`, 4 tes). `/retail-flow` dialihkan (301). **Paritas dengan Python:** SQL dan fungsi `build` produksi dijalankan apa adanya pada data lokal (15 sesi sampai 2026-12-09): 41 saham jual dan 63 beli, urutan dan 1.352 sel per urutan sama (toleransi pembulatan). Halaman menyebut hasil uji produksi 17 Nov 2026 (tidak ada edge); uji itu tidak diulang di Rust, dan uji mingguan produksi tidak ditampilkan.

## 2026-12-10: Halaman Market

`/market` dengan lima tab (`crates/vg-web/src/market/`): **Summary** (indeks gabungan, saham naik/turun, arus asing, daftar arus masuk dan keluar saham likuid, laporan kepemilikan, suspensi, daftar kepemilikan terkonsentrasi, aksi korporasi, saham tidak diperdagangkan), **Sectors** (rotasi relatif sektor dan saham per sektor), **Indices**, **Calendar**, **Groups**. Aturan dari `market.py`, `today.py`, `rotation.py`, `indices.py`, `tradingcal.py`, `groups.py` produksi. `/today`, `/rotation`, `/indices`, `/calendar`, `/groups` dialihkan (301). Data: `local/vg load-market` (tickers, price_adj, corp_actions, corp_events, disclosure_filings, trading_halts, hsc_events, index_bars penuh 69.940 baris) dari ekspor v1.

**Paritas dengan Python** pada data lokal: urutan dan nilai indeks (46), titik rotasi sektor (300 baris pada 18 kombinasi), ringkasan grup (8), acara kalender (3 bulan), daftar libur, daftar saham tidak diperdagangkan. **Arus asing** dihitung dari `price_bars` (rumus `nff_idr`) karena `signal_components` lokal hanya berisi `bpi3`; dibandingkan dengan `signal_components` produksi 2026-12-09 (baca-saja): total pasar, saham likuid, 5 sesi, dan dua daftar 8 saham sama.

**Tidak dibuat:** watchlist pribadi; kolom kuadran, konsistensi asing, tag, dan batas arus broker di daftar arus; grafik interaktif indeks.

## 2026-12-10: Screener, tab Setup

`/screener?tab=setup` (tab bawaan): semua saham yang diperdagangkan pada sesi dengan harga, nilai, keadaan flow, BPI, overlap, trend, status setup dan lengan, dengan filter status, flow, trend, likuiditas (bawaan: hanya nilai minimal Rp5M) dan urutan. Angkanya dari `compute_rows` yang sama dengan `/setups` (`crates/vg-web/src/setupscreen.rs`, 2 tes). Dicek pada 4 sesi: himpunan lengan A, B, C sama dengan `/setups`, status PRIME sama dengan lengan B. Kolom HAKA, tag, dan divergensi produksi belum dibuat. Tidak ada padanan produksi untuk dibandingkan.

## 2026-12-10: halaman saham, tab Ownership dan Seasonality

`/stock/{t}?tab=ownership`: kepemilikan KSEI per bulan (tiga kelompok dibanding setahun sebelumnya, kategori bulan terakhir, lokal/asing 12 bulan dengan tanda lompatan scripless), jumlah pemegang saham dari laporan registrasi, pemegang di atas 1% beserta perubahannya. `?tab=season`: hari dan bulan, 5/10/12/15 tahun, saham atau COMPOSITE. Keduanya sampai tanggal sesi yang ditampilkan. Tiga tabel baru di sandbox (`ownership_monthly`, `free_float_monthly`, `holders_1pct`) lewat `local/vg load-market`.

Paritas dengan Python: kepemilikan 484 pemeriksaan pada 12 saham, 0 beda (BUAT tanpa data KSEI). Musiman sama pada 12 dari 16 kombinasi; 4 sisanya (BBCA 10th, BBRI 10th, BUMI 5th dan 10th) beda dengan sengaja.

**Temuan di produksi:** `vg/season.py` membuang hari di sekitar perubahan jumlah saham tetapi lalu menghitung return melompati celahnya, sehingga stock split terbaca sebagai kejatuhan (BBCA 2021-10-18: -79,4%). v2 tidak menghitung return yang melompati celah. Repo Python tidak diubah.

Belum dibuat: insider filings, heat shading.

## 2026-12-10: halaman Evidence

Keputusan pemilik: `/eval` tetap tanpa angka return. Track record, uji tepi, dan stop/target pola produksi tidak disalin; tetap dibaca di sistem Python (tab Production patterns hanya menjelaskan).

`/eval` sekarang: tab Forward A/B/C (sinyal B menuju 300, hari berisi B menuju 60, sesi forward dan late, daftar sesi tercatat, status pra-registrasi), uji tersegel (hitungan per kelompok, Inconclusive), pola produksi. Angka di sandbox lokal bukan bukti forward. Hitungan di halaman adalah sinyal tercatat; putusan memakai sinyal terukur (ada t+1 dan t+5), jadi bisa lebih sedikit.

## 2026-12-10: halaman System, tab Coverage

`/system?tab=coverage`: baris per hari bursa dan sumber (harga, indeks, tangga broker, sinyal) untuk 30/60/120/250 hari, dinilai normal/partial/gap dengan aturan `web/coverage.py` produksi; sel yang tidak normal menampilkan kode yang hilang dibanding hari normal terdekat. Paritas dengan Python pada database lokal: 1.840 sel di empat jendela, 0 beda; daftar kode hilang pada 12 sel yang diambil sebagai contoh sama.

Pada 250 hari, hanya Signals yang bertanda (83 partial, 13 gap): dinilai terhadap median, sedangkan tangga broker dinilai terhadap jumlah saham likuid hari itu. Bukan cakupan EOD produksi; kuota feed, disk, dan status pengumpulan tidak ada di v2 lokal.

## 2026-12-10: pemeriksaan perekam, tahap 4 selesai

Dicek 23:20 WIB (baca-saja). Sesi 2026-12-10: `ok` pada percobaan pertama 20:00 WIB, 830 baris, semua `forward`, A 18, B 0, C 2. Sesi 2026-12-09: 834 baris, A 23, B 0, C 0, ditulis 2026-12-10 00:15. Daftar sesi tanpa catatan forward kosong. Pada 23:20, close, nilai, bpi3, dan overlap3 di tabel produksi masih sama dengan rekaman untuk 830 saham. Timer aktif tiap 15 menit.

Pemeriksaan dilakukan malam ini, bukan pagi 2026-12-11 seperti rencana: rekaman sudah ada dan label `forward` ditetapkan database saat ditulis. Dengan itu syarat tahap 4 (sinyal dicatat pada harinya) terpenuhi.

## 2026-12-10: FORWARD-QUESTIONS-1 disetujui pemilik

Sebelum disetujui, satu pertentangan dibetulkan: draf menyebut sesi forward pertama 2026-12-09, sedangkan FREEZE-1 menyebut forward mulai sesudah tanggal itu. Berlaku **2026-12-10**. `vg-record eval`, `sql/forward_export.sql`, dan halaman Evidence kini mengabaikan rekaman 2026-12-09 (tetap tersimpan; A 23, B 0). Belum ada hasil return forward yang dilihat. Tiga pertanyaan, ukuran, dan aturan melihat hasil tidak diubah.

## 2026-12-10: tanggal akhir paket feed arjum dibetulkan

Dashboard pemakaian (dibaca 2026-12-10, sudah login pemilik): paket Supporter berakhir dalam 23 hari, sekitar **2027-01-02**, bukan sekitar 2026-12-17 seperti yang tertulis sebelumnya. Kuota 61.000 per hari (1.000 gratis + 60.000 paket), hari itu terpakai 1.498, bulan berjalan 82.736. Sesudah berakhir: 1.000 per hari.

Pemakaian hari kerja pada ekspor `feed_call_log`: sekitar 1.500 sampai 3.200, satu lonjakan 69.406 (2026-12-03). Apakah 1.000 panggilan cukup untuk lengan A/B/C saja belum diperiksa.

## 2026-12-10: rencana kuota arjum gratis (usulan)

`docs/spec/ARJUM-QUOTA-PLAN.md`: bila paket tidak diperpanjang, matikan tape (saklar `VG_DONE_DETAILS` di `eod.sh`) dan saham tidak likuid (`VG_ILLIQUID=0`), perkiraan ~730 panggilan per hari. Dicek lebih dulu: 17 tag v1 tidak membaca tape; perekam WebSocket belum cocok sebagai pengganti (24% dari 85 saham-hari). Belum ada yang dijalankan; produksi tidak diubah.

## 2026-12-10: saklar kuota dipasang di produksi

`598a540` di VPS (3.780 tes lulus, `vg-web` dan `/healthz` sehat, dua pengingat crontab diganti). Perilaku belum berubah: tape dan saham tidak likuid masih diambil. Tersisa dari `ARJUM-QUOTA-PLAN.md`: dua baris `.env` sekitar 28 sampai 30 Desember.

## 2026-12-11: saham tidak likuid dimatikan di produksi

`VG_ILLIQUID=0` di `.env` VPS. Pengambilan itu sudah berhenti karena disk < 10 GB, jadi tidak ada data tambahan yang hilang. Tape masih menyala.

## 2026-12-12: halaman `/stock` dilengkapi (lokal)

Tab Overview: grafik harga disesuaikan dengan EMA20/50 (60, 120, atau 250 sesi; tiap titik dari kode indikator beku) dan tabel indikator dikelompokkan beserta definisinya. Tab Broker flow: riwayat sepanjang jendela yang sama, grafik bpi3, jumlah per status, close dan nilai. Dua perbaikan: hitungan ACCUMULATING berurutan tidak lagi mentok di 20, dan sesi tanpa data kini memutus hitungan (dulu dilompati). `local/vg web` selalu membangun binary dulu (sebelumnya menyajikan versi lama).

## 2026-12-12: grafik transaksi dan inventory di tab Broker flow (lokal)

Aturan `txchart.py` produksi: grup asing, ritel, institusi per rumah broker, garis Sultan (3 pembeli bersih terbesar, dipilih sesudah kejadian), hanya tabel lengkap, hari tak lengkap jadi celah. Dibandingkan dengan modul Python pada data lokal yang sama: 32 kasus (8 saham, 60/120/250 sesi dan satu tanggal lama), 0 selisih. Grup "Zombi" tidak dibuat karena daftarnya di produksi kosong. Keduanya dibatasi sampai tanggal sesi yang ditampilkan.

## 2026-12-12: halaman Today dilengkapi (lokal)

Baris ringkasan pasar (kode yang sama dengan `/market`), jumlah A/B/C, setup B, dan 10 saham lengan A terbesar menurut nilai hari itu (tambahan di luar rencana halaman, karena daftar B sering kosong). Bila ringkasan broker sesi itu belum tersimpan, halaman mengatakan bahwa nol pada A dan B bukan berarti tidak ada yang lolos.

## 2026-12-12: `vg-web` disiapkan untuk VPS lewat terowongan ssh (belum dipasang)

Keputusan D-022 = A. Ditemukan: role `vg_rec_ro` di VPS hanya boleh membaca 4 tabel, jadi dibuat berkas role `vg_web_ro` terpisah. Ujian dengan role berizin sempit menemukan satu halaman (`/brokers`) yang masih membaca tabel nama lokal; sudah diperbaiki. Tidak ada yang ditulis ke VPS.

## 2026-12-12: `vg-web` dipasang di VPS

Role `vg_web_ro`, biner, layanan `vg-web-v2` (loopback). Terowongan `ssh -L` ditolak server, dibuat `local/vg-tunnel`. Halaman saham awalnya 16-27 detik karena kueri nama broker; diperbaiki jadi 1,8 detik. 27 halaman dan tab menjawab 200 lewat terowongan.

## 2026-12-12: tab Pipeline di System

Status tiap tahap batch malam (5 tanggal terakhir) dan panggilan feed per hari, dibaca dari `run_log` dan `feed_call_log` (teks galat tidak dibaca). Lokal: `local/vg load-pipeline`. Di VPS butuh `sql/v2_web_role_pipeline.sql` untuk role `vg_web_ro`; belum dijalankan. Tahap `collect_corpactions` mencatat tanggal akhir tahun, jadi tanggal sesudah hari ini disembunyikan.

## 2026-12-12: pemeriksaan tampilan di Chrome, tiga perbaikan

Dilihat di Chrome lewat terowongan (data server, tema terang dan gelap, jendela 640 px). Diperbaiki: lebar halaman 1100 ke 1500 px (kolom Evidence di Setups terpotong; paragraf tetap dibatasi 96 karakter), judul tab tanpa "(local)", dan kartu Pipeline memakai batch lengkap terakhir (tanggal terbaru sering baru berisi job 00:10, jadi "1 tahap, 0 gagal" menyesatkan). Belum dipasang di VPS.

## 2026-12-12: tab Insider di Screener

`/insider` produksi menjadi tab Insider filings di Screener (bukan halaman kesembilan, D-023 tetap delapan halaman). Sumber: `disclosure_holdings` dan `disclosure_filings`; aturan non-pasar memakai `non_market_reason` yang sudah ada di vg-core. Dibandingkan dengan modul Python `insider.py` pada data lokal 10 Nov-9 Des: 989 baris, 132 saham, 884 tampil, 105 tersembunyi, serta filter beli+direksi 413/67/380/33, baris pertama dan total per saham sama. Tautan dari tab Kepemilikan di halaman saham. Lokal: `local/vg load-market` (kini memuat `disclosure_holdings` dan `pdf_url`). Di VPS role `vg_web_ro` perlu `GRANT SELECT ON disclosure_holdings` (`sql/v2_web_role_insider.sql`), belum dijalankan.

## 2026-12-12: tab Tape di halaman saham

Versi baca-saja dari `/running-trade`: arus beli/jual per 15 menit dari `trade_flow_1m` dan transaksi besar (>= Rp500 juta) dari `trade_tape` untuk satu saham dan satu sesi; tanpa tampilan langsung (perekam WebSocket tetap milik Python). Total cocok dengan SQL langsung (BBCA 11 Des: beli 166,78B, jual 323,49B, 8.359/15.890 transaksi, 107 transaksi besar). Rentang harga dari tape sengaja tidak ditampilkan: tape memuat cetakan di luar pasar reguler (negosiasi), BBCA 8 Des tape 5650-7506 padahal batang harian 6000-6075. Lokal: `local/vg load-tape` (12 saham, 20 hari). Di VPS role `vg_web_ro` perlu `sql/v2_web_role_tape.sql`; belum dijalankan.

## 2026-12-12: tab Financials di halaman saham

Bagian fundamental dari `/research` produksi menjadi tab Financials: tujuh akun utama untuk 8 kuartal (akun dipilih hanya bila nama persisnya dikenal, jika tidak tanda hubung) dan laporan lengkap kuartal terbaru apa adanya, dari `financial_statements`. Dibandingkan dengan `company.py` pada data lokal (8 saham x 7 akun x 8 kuartal = 56 baris): sama persis. Sumber tidak menyebut apakah angka kuartal kumulatif, jadi tidak ada perubahan antar kuartal yang dihitung. Urutan akun mengikuti nama (tanpa `preserve_order`, agar tidak menambah paket). Lokal: `local/vg load-financials`. Di VPS role `vg_web_ro` perlu `sql/v2_web_role_financials.sql`; belum dijalankan.

## 2026-12-12: pencarian saham dan halaman Bantuan

Kotak pencarian `/go` kini membuka saham bila kodenya ada di `tickers`, dan bila tidak, mengalihkan ke `/search?q=` yang mendaftar saham (25 teratas, terlihat 60 hari terakhir) dengan kode berawalan atau nama memuat teks itu. Teks dibersihkan dahulu (`search::clean`: huruf, angka, spasi, `. & -`, huruf besar, maks 40) sehingga aman dalam pola SQL dan tautan; tes mencakup tanda kutip, titik koma, `%`, `_`, markup. `/help` memuat peta halaman dan glosarium (flow broker, setup, bukti, data) dalam kata biasa, selaras dengan `docs/GLOSSARY.md`. Tidak ada tabel baru, tidak ada GRANT baru (memakai `tickers`, `price_bars`).

## 2026-12-12: urut klik pada judul kolom

Semua tabel `vg-web` bisa diurutkan dengan mengklik judul kolom (naik, klik lagi turun, panah di judul). Dilakukan di peramban oleh skrip inline kecil (`SORT_JS` di `ui.rs`); tidak ada permintaan ke server dan tidak ada sumber luar, sehingga CSP tidak berubah. Angka, `Rp15.69T`, persen dibaca sebagai angka; tanggal dan jam sebagai teks urut; sel bukan angka (tanda hubung) selalu di akhir. Tabel yang dipotong server per halaman (Insider, 50 baris) hanya terurut di baris yang tampil. Diuji di Chrome pada Search, Financials dan Insider.

## 2026-12-12: tahap 0c, ukuran dasar kecepatan Python

Diukur pasif di VPS (`run_log` baca-saja, GET ke `:8787` dan `:8088` dari dalam server). EOD biasa 18 sampai 25 menit; `compute` 10 sampai 15 detik per putaran (sekitar 2%); sisanya pengambilan data dan langkah Python lain. Dugaan "query per saham memperlambat compute" tidak terbukti. Halaman Python cepat berulang karena cache (0,02 sampai 0,22 detik; dingin sekitar 1,4); `vg-web-v2` 0,8 sampai 1,9 detik per permintaan tanpa cache. Rincian dan batasan metode di [RUST-DESIGN](spec/RUST-DESIGN.md) bagian 1a. Target belum ditetapkan.

## 2026-12-12: halaman Rust dipercepat (cache hasil hitungan, query idle)

Diukur dengan pelacak baru (`VG_WEB_TRACE=1`): satu query pemuatan menghabiskan 1,4 sampai 1,5 detik dari 1,9 detik per halaman; 75 ms di Postgres, sisanya di klien (240 ribu baris, 250 sesi) ditambah hitungan lengan. Perbaikan: cache satu sesi di memori (`crates/vg-web/src/cache.rs`) dan `MATERIALIZED` pada query `idle` `/market`. Hasil: halaman panas 0,01 sampai 0,08 detik, `/market` 1,27 menjadi 0,21 detik. 36 halaman dibandingkan dengan binary sebelumnya pada database yang sama: tidak ada beda. Memori proses naik sekitar 90 MB selama cache terisi. Belum dipasang di VPS.

## 2026-12-12: tahap 6 disetujui (hanya compute), langkah 1 selesai

Pemilik menyetujui [STAGE6-PLAN](spec/STAGE6-PLAN.md): bayangan hanya untuk `compute`, pengambilan data tetap Python, DDL dan hak atas permintaan. Hak di VPS diperiksa baca-saja: `vg_v2` hanya menulis skema `v2`; `vg_rec_ro` kurang sepuluh `SELECT` untuk pemuat sesi dan pembandingan. Rancangan disederhanakan: `tests/live_parity.rs` sudah membandingkan hitungan Rust dengan nilai tersimpan Python, jadi bayangan hanya menulis satu baris ringkasan per malam ke `v2.shadow_runs`, tanpa menyimpan nilai hitungan. Draf `sql/v2_shadow_schema.sql` (diuji lokal, dibatalkan) dan `sql/v2_shadow_reader.sql` (belum diuji di VPS, hanya `SELECT`); tidak ada yang dijalankan di VPS.

## 2026-12-12: tahap 6 langkah 2, `vg-record shadow`

Perintah bayangan dibangun: `vg_db::shadow` (pembanding murni) dan `vg-record shadow` (satu baris ringkasan ke `v2.shadow_runs`). Tes `live_parity` dialihkan ke fungsi yang sama dan dijalankan baca-saja pada 16 sesi nyata: nol selisih sel dan tag (sekitar 40.800 sel per sesi). 201 tes lolos. Belum dipasang dan belum menulis ke database mana pun; langkah 3 butuh Anda menjalankan dua berkas SQL di VPS.

## 2026-12-12: tahap 6 langkah 3a, DDL dan hak dijalankan di VPS

Atas permintaan pemilik, `sql/v2_shadow_schema.sql` dan `sql/v2_shadow_reader.sql` dijalankan sebagai postgres (exit 0). Verifikasi baca-saja: `v2.shadow_runs` ada (0 baris) dengan pemicu `refuse` dan `refuse_truncate`; `vg_v2` INSERT dan SELECT, `vg_rec_ro`/`vg_ro`/`vg_web_ro` hanya SELECT; `vg_rec_ro` membaca 14 dari 14 tabel yang dibutuhkan, tanpa hak selain SELECT; `vg_v2` tanpa hak di `public`. Binary dan timer belum disentuh.

## 2026-12-12: tahap 6 langkah 3b, uji kering di VPS

Binary musl baru dikirim sebagai `~/vg-record/vg-record.new` (binary perekam yang jalan tidak diganti). `vg-record shadow --dry-run` di VPS lewat login `vg_rec_ro`: sesi 10 dan 11 Desember (dua sesi forward, di luar 16 sesi pembangunan) `same`, 830/834 saham, 40.670/40.866 sel, nol selisih; 1,18 detik dan 26 MB. Tidak menulis apa pun. Draf `deploy/vg-shadow.service` (sama dengan servis perekam kecuali perintah) dan `deploy/vg-shadow.timer` (setiap 15 menit pada menit :07, 20:07 sampai 07:07 WIB) dibuat; belum dipasang.

## 2026-12-12: tahap 6 langkah 3b selesai, bayangan berjalan

Atas permintaan pemilik: binary `vg-record` diganti atomik (hash 98b7cbec…; yang lama disimpan `vg-record.prev`), `vg-shadow.service` dan `vg-shadow.timer` dipasang di `/etc/systemd/system` dan diaktifkan; `vg-record.timer` dan servis perekam tidak diubah. Eksekusi pertama timer 22:37 WIB (Result=success): sesi 11 Desember `same`, 834/834 saham, 40.866 sel, nol selisih, satu baris di `v2.shadow_runs`. Perekam forward sesudahnya tetap "already recorded". Hari hitung ke-1 dari 20 = sesi 11 Desember (koreksi dari perkiraan "malam Senin": sesi default adalah hari bursa terakhir).

## 2026-12-12: tahap 6 langkah 4, skrip pemeriksaan bayangan

`deploy/check_shadow.sql` (baca-saja, login `vg_rec_ro`): 12 baris terakhir, satu baris per sesi (baris konklusif terbaru), hitungan hari `same` dari 20 (mulai sesi 11 Desember), sesi bursa tanpa baris konklusif, dan rincian selisih hanya untuk sesi yang baris terbarunya `different`. Dijalankan di VPS: 1 dari 20. Bagian rincian diuji dengan baris buatan di sandbox lokal (transaksi dibatalkan); uji itu menemukan rincian lama tetap tampil setelah ada baris `same` yang menggantikan, lalu diperbaiki.

## 2026-12-12: web, panel bayangan di halaman System

Tab Status halaman System menampilkan "Shadow compute (stage 6)": hari `same` dari 20, hari `different`, dan 12 baris terakhir `v2.shadow_runs`; hanya bila tabel itu ada dan terbaca (di sandbox lokal tanpa tabel panel tidak muncul). Tes: escape, panel hadir dan absen, 111 tes `vg-web`. Dilihat pada sandbox lokal dengan baris asli sesi 11 Desember. Belum dipasang di VPS.

Panel bayangan dipasang di VPS 2026-12-12 (hash vg-web 04f18c5f…, yang lama disimpan `vg-web.prev`); `vg-web-v2` aktif, hanya 127.0.0.1:8088, nol galat di jurnal; `/system`, tab Pipeline, `/` dan `/help` menjawab 200 lewat tunnel; panel menampilkan 1 dari 20 hari `same`.
