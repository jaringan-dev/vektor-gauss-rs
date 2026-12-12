---
id: spec-rust-design
title: "Desain rombak ke Rust (Vektor Gauss v2)"
type: spec
status: current
updated: 2026-12-12
stage: "all"
tags: [architecture, crates, stages, risks, cloudflare, idx python]
aliases: [V2-RUST-DESIGN.md]
supersedes: []
---

# Desain rombak ke Rust (Vektor Gauss v2)

> Catatan 2026-12-09: dipindah dari repo `idx` (nama lama `V2-RUST-DESIGN.md`). Penyebutan repo `idx` dan folder `draft/` di bawah menggambarkan keadaan saat ditulis; dokumen v2 kini hidup di repo ini.

Dokumen arsitektur untuk `docs/spec/PRD.md`; rumus ada di `docs/spec/ALGORITHMS.md`.

Status: **tahap 1 selesai** (`vg-core` scoring, di folder lokal `vektor-gauss-rs`); rancangan disetujui
pemilik (9 Desember 2026), tahap lain belum dikerjakan. Ditulis
9 Desember 2026 dari kode `vektor-gauss-idx@1f8c4c8`. Tahap 1: 25 test lulus dan 40.000 kasus acak tanpa beda dengan
Python. Pada data asli 20 sesi (11 November s/d 8 Desember 2026, 18.894 saham-hari) juga tanpa beda. Pengukuran dasar kecepatan (tahap 0) belum dikerjakan.

Sumber kedua adalah catatan "Rancangan Awal Cargo Workspace & Kontrak Struct vg-core (Rust)" di notebook pemilik.
Yang saya terima hanya ringkasannya (nama crate, struct, dan fungsi) dan satu catatan arsitektur (bagian 9). Semua
yang berasal dari sana ditandai **[ringkasan]**; daftar field struct di dokumen aslinya belum saya lihat.

## 1. Tujuan dan cara menilainya

| Alasan pemilik | Dianggap tercapai bila | Keadaan sekarang |
|---|---|---|
| Kode terlalu rumit | Engine, akses data, dan web terpisah per crate; `vg-core` tanpa akses DB dan jaringan | Hitungan dan SQL bercampur di `engine/__init__.py`; `collect.py` 1.772 baris, `__main__.py` 1.625 baris |
| Keandalan | Data kosong bertipe `Option` di `vg-core`; tidak ada pengganti diam-diam dengan 0 | Ada beberapa tempat yang memakai 0 (bagian 5) |
| Kecepatan | Durasi compute EOD dan waktu buka halaman turun terhadap ukuran dasar | **Ukuran dasar ada** (2026-12-12, bagian 1a di bawah) |
| Memakai Rust | `vg-core` lulus uji kesetaraan | Scoring lulus pada data acak dan 20 sesi asli; tag belum |

**Soal kecepatan (dugaan awal, sudah diukur di bagian 1a):** `compute_day` menjalankan beberapa query **per saham** (bar, perubahan saham, KSEI dua kali,
free float, broker, scoring). Dengan sekitar 960 saham, waktu bisa banyak habis di bolak-balik database, dan itu
tidak hilang hanya karena ganti bahasa. Ini dugaan dari membaca kode, bukan hasil ukur. Ukur dulu (durasi per
langkah dari log run, waktu muat halaman utama dan `/stock`) sebelum menetapkan target. Mengukur di produksi
perlu izin.

### 1a. Ukuran dasar kecepatan Python (tahap 0c, diukur 2026-12-12)

Hanya pembacaan pasif di VPS: `run_log` (baca-saja) dan GET ke dashboard Python (`:8787`) dan `vg-web-v2` (`:8088`) dari dalam server, 5 kali tiap halaman, tanpa terowongan. Tidak ada yang ditulis atau diubah.

**Malam EOD.** `run_log.finished_at` sama dengan `started_at` (baris ditulis di akhir langkah), jadi durasi langkah diperkirakan dari jeda antar langkah berurutan; angka berikut batas atas yang ikut memuat tunggu jaringan.
- Hari bursa biasa 23 Nov sampai 11 Des: 18 sampai 25 menit dari 18:45 WIB (11 Des: 24 menit, 377 run, selesai 19:09). Hari lebih lambat: 2 Des 50 menit, 7 Des 36, 9 Des 62. Tiga hari lebih dari tiga jam (26 Nov 235 menit, 4 Des 212, 10 Des 191) karena run susulan setelah pukul 21:00; penyebabnya belum diselidiki.
- `compute` (dua putaran, sekitar 945 saham): **10 sampai 15 detik per putaran**, stabil pada 16 run sejak 1 Des. Itu sekitar 2% dari 24 menit.
- Terbesar di malam 11 Des: `collect_disclosure` 242 detik, `collect_free_float` 163, `collect_broker_full` 154, `edge_inference` 109, `paper_update` 90, `flag_signals` 53. Bagian terbesar waktu adalah pengambilan data dari feed (jaringan dan batas laju), bukan hitungan.
- Kesimpulan: dugaan bahwa `compute_day` lambat karena query per saham **tidak terbukti**. Mengganti bahasa tidak akan memendekkan EOD secara berarti; keuntungan Rust di tahap 6 bukan kecepatan.

**Halaman (median dari 5, di dalam server).**

| Halaman | Python `:8787` | Rust `:8088` |
|---|---|---|
| `/` | 0,22 s (pertama 1,39 s) | 1,56 s |
| `/market` | 0,02 s (pertama 1,36 s) | 0,77 s |
| `/screener` | 0,07 s | 1,57 s |
| halaman saham (BBCA) | `/inventory` 0,07 s, `/seasonality` 0,02 s | `/stock/BBCA` 1,72 s, tab flow 1,89 s, season 1,73 s |
| `/eval` atau `/track-record` | 0,16 s | 0,01 s |

Python memakai cache dalam proses, jadi panggilan berulang hampir seketika; panggilan dingin pertama sekitar 1,4 detik. `vg-web-v2` tidak punya cache dan menghitung ulang tiap permintaan (hitungan lengan dan baris dari seluruh saham), jadi tiap panggilan sebanding dengan panggilan dingin Python. Perbandingannya bukan sama dengan sama: Python berulang cepat karena cache, bukan karena lebih efisien. **Sesudah perbaikan (2026-12-12, lokal, 36 halaman keluarannya identik byte demi byte dengan sebelumnya).** Penyebabnya bukan database: pemuat yang dipakai bersama perekam membaca 250 sesi untuk sekitar 945 saham (240 ribu baris); Postgres menyelesaikannya dalam 75 ms, tetapi klien Rust 1,1 detik untuk menerimanya dan sekitar 0,5 detik untuk menghitung lengan A/B/C, pada setiap halaman. Dua perbaikan: (1) hasil hitungan disimpan di memori (`cache.rs`: satu sesi, kunci sesi dan tiga hitungan baris, umur 10 menit, sekitar 90 MB; `VG_WEB_CACHE=0` mematikannya) dan (2) query `idle` di `/market` memakai `MATERIALIZED` (1307 ms menjadi 194 ms, hasil identik). Halaman panas 0,01 sampai 0,08 detik (sebelumnya 1,2 sampai 1,9 detik); panggilan dingin pertama setelah data berubah tetap sekitar 1,2 detik. `VG_WEB_TRACE=1` mencatat tiap query 50 ms ke atas dan ringkasan tiap halaman ke stderr.

Target web yang masuk akal (sudah tercapai untuk halaman panas): waktu dingin di bawah 1 detik dan, untuk halaman yang hitungannya sudah disimpan perekam (`v2.setup_snapshot`), baca dari sana alih-alih menghitung ulang. Target resmi belum ditetapkan; itu keputusan pemilik.

## 2. Batas

- Python tetap produksi sampai **paling cepat 1 Maret 2027**.
- Rust hanya **membaca** tabel yang ada. Tidak menulis ke tabel produksi dan tidak memanggil feed tanpa izin.
  Hasil v2 ditulis ke skema PostgreSQL tersendiri (bagian 3.3).
- Engine Python, ruleset, outcomes2, dan tag tidak diubah.
- Identitas aturan sinyal adalah sha256 atas konstanta dan **teks sumber Python** (`src/vg/ruleset.py`). Engine Rust
  tidak mungkin punya identitas yang sama. Penggantian engine harus dicatat sebagai amandemen di
  `FORWARD-REGISTER.md` dengan bukti kesetaraan, dan diputuskan pemilik.

## 3. Arsitektur

### 3.1 Crate

| Crate | Isi | Asal Python (`src/vg/`) |
|---|---|---|
| `vg-core` | Hitungan murni, tanpa DB, jaringan, atau jam sistem | `engine/`, `broker_bounds.py`, `disclosure_rules.py` |
| `vg-db` | Query, tipe baris, migrasi skema `v2` | `db/`, query di `engine/` |
| `vg-sources` | Pengambilan dan parsing data | `sources/`, `collect.py`, `arjum_collect.py`, `brokerfull.py`, `tradeflow.py` |
| `vg-cli` | Perintah, urutan EOD, notifikasi | `__main__.py`, `digest.py`, `telegram.py`, `status.py` |
| `vg-web` | Dashboard | `web/` (39 route) |

Ketergantungan satu arah: `vg-core` ← `vg-db`, `vg-sources` ← `vg-cli`, `vg-web`.

Isi `vg-core` (disetujui pemilik, 9 Desember 2026). Folder dibuat saat ada isinya.

| Folder | Isi | Lapisan | Keadaan |
|---|---|---|---|
| `contracts/` | `market`, `ownership` (KSEI, free float, keterbukaan), `signal` | masukan, keluaran | `market`, `signal` ada |
| `concentration/` | BPI, konsentrasi pembeli bersih | B | ada |
| `orderflow/` | HAKA/HAKI | B | ada |
| `cohort/` | daftar broker, rentang pasti, divergensi ritel, metrik broker harian | B | ada |
| `ownership/` | KSEI bulanan: porsi dan perubahan 3 bulan | B | ada |
| `disclosure/` | arah keterbukaan (v1, v2), pengecualian bukan jual-beli pasar | B | ada |
| `anomaly/` | wash | B | ada |
| `components/` | arus asing, ATR, kekuatan relatif (KSEI: pemuat di `vg-db`) | B | ada |
| `tags/` | klasifikasi tag | B | ada |
| `technical/` | EMA, squeeze, breakout, support/resistance, rezim | C | tahap 3 |
| `setup/` | status, zona, trigger sebagai mesin keadaan | D | tahap 3 |
| `params.rs` | semua ambang; nomor versi dan hash menyusul | semua | ada (nilai Python) |

Lapisan B (bandarmologi) dan C (`technical/`) tidak saling mengimpor; hanya `setup/` yang menggabungkan.
`evaluation/` tidak dibuat sekarang: penilaian tag tetap di Python (lihat akhir bagian 3). Test berada di dalam tiap
crate, karena folder `tests/` di akar workspace tidak dijalankan Cargo.

### 3.2 Alur EOD

```
vg-sources ─> tabel yang ada (dibaca) ─> vg-db memuat satu sesi sekaligus (bukan query per saham)
   ─> vg-core: flow, technical, setup ─> vg-db menulis skema v2 ─> vg-web membaca ─> notifikasi
```

Riwayat yang dimuat: flow 26 sesi; teknikal minimal 150 sesi (EMA50), disesuaikan aksi korporasi.

### 3.3 Data

Tabel yang ada tidak diubah. Tambahan bersifat aditif, di skema `v2` pada database yang sama:

| Tabel | Isi | Aturan tulis |
|---|---|---|
| `v2.flow_features` | komponen dan tag hitungan Rust | boleh dihitung ulang |
| `v2.technical_features` | indikator lapisan C | boleh dihitung ulang |
| `v2.setups` | status, zona, stop, level per saham per sesi | boleh dihitung ulang |
| `v2.setup_events` | `TRIGGERED`, `CANCELLED`, `EXPIRED`, selesai | hanya tambah |
| `v2.setup_snapshot` | pertama kali sinyal terlihat, dengan versi dan hash parameter | hanya tambah; dasar uji forward |

Membuat skema ini di database produksi memerlukan izin pemilik. Sebelum ada izin, kerjakan di salinan lokal.

Jam forward setup baru berjalan setelah ada proses harian yang mengisi `v2.setup_snapshot` sebelum 08:00 WIB. Sampai
saat itu semua hasil berstatus retrospektif.

**Tidak ikut dipindahkan pada tahap awal:** `*_research.py` (sekitar 3.300 baris), `outcomes2.py`, `forward_eval.py`,
dan `opsmcp.py`. Evaluator tag tidak boleh berganti di tengah periode evaluasi.

## 4. Kontrak `vg-core`

### 4.1 Scoring: cocok dengan ringkasan

`score_ticker` (`engine/scoring.py`) memakai empat masukan:

| Masukan Python | Kolom | Struct **[ringkasan]** |
|---|---|---|
| `price_bars` | `value` | `SessionMarketContext` |
| `broker_flows` (`board = 'ALL'`) | `broker_code`, `buy_val`, `sell_val`, `net_val` | `BrokerFlowInput` |
| `broker_levels` | `side`, `broker_code`, `val` | belum jelas: struct tersendiri, misalnya `BrokerLevelInput` |
| `done_by_price` | `board`, `qty`, `buy_aggressor_qty`, `sell_aggressor_qty` | `DoneLevelInput` |

Tangga broker (`broker_levels`) wajib ada di kontrak: BPI dan batas ritel tidak bisa dihitung tanpanya. Keluarannya
empat hasil terpisah (`BandarPower`, `NetBuyerConcentration`, `AggressorRatio`, `RetailDivergence`), masing-masing
`Option`, ditambah alasan mengapa kosong.

`BrokerCategory` **[ringkasan]** perlu membedakan dua klasifikasi yang sekarang hidup berdampingan:

- tanda `side_flag` (`F`/`D`) dari feed, dipakai `_broker_metrics`;
- daftar kode `FOREIGN_BROKERS` / `RETAIL_BROKERS`, dipakai scoring dan batas pasti. Kelompok asing untuk batas
  pasti juga bergantung pada tanggal (`FOREIGN_DORMANT_FROM`).

### 4.2 Tag: butuh jauh lebih banyak

Kalau `evaluate_session` **[ringkasan]** dimaksudkan menghasilkan tag, tiga struct tadi tidak cukup. `_components`
dan `compute_day` juga memakai:

- riwayat 26 hari bursa per saham (harga, volume, arus asing, nilai nego, frekuensi);
- IHSG;
- KSEI bulanan (termasuk aturan jeda publikasi) dan free float;
- keterbukaan informasi (jumlah dan arah);
- perubahan jumlah saham dan `broker_inventory`.

**Keputusan pemilik (9 Desember 2026): `evaluate_session` mencakup scoring saja dulu** (setara `score_ticker`).
Tag (`_components` + `_classify`) menyusul pada tahap 2 sebagai fungsi tersendiri dengan konteks lengkap. Keduanya
murni; semua pembacaan data terjadi di `vg-db`.

## 5. Kesetaraan

Rust dan Python diberi baris masukan yang sama, lalu hasilnya dibandingkan per kolom.

| Jenis | Syarat |
|---|---|
| Bilangan bulat, teks, status, daftar tag | Sama persis |
| Pecahan | Selisih relatif paling besar 1e-9 |
| Kosong | `None` harus berpasangan dengan `None`; 0 tidak dianggap sama |

Dua hal yang harus diputuskan **sebelum** pengujian:

1. **0 pengganti data kosong.** `_Bar.nff_idr` dan `_Bar.foreign_net_shares` mengembalikan 0 bila data hilang;
   `aggressor_ratio` memakai `or 0`; `_broker_metrics` menganggap `net_val` kosong sebagai 0. Kesetaraan menuntut Rust
   menirunya, sedangkan tujuan keandalan menuntut sebaliknya. Usul: tiru dulu, tandai di kode, lalu perbaiki sebagai
   versi aturan baru setelah evaluasi.
2. **Urutan saat nilai seri.** `_ranked` mengurutkan menurut nilai saja, dan query-nya tanpa `ORDER BY`. Bila dua broker
   bernilai sama di batas top-3, `top_buyer` dan `overlap3` bergantung pada urutan baris dari database. Laporan uji
   harus memisahkan kasus seri dari selisih sungguhan.

Kasus uji awal diambil dari `tests/test_scoring.py` (19 test), lalu data asli yang diekspor baca-saja.

## 6. Urutan kerja

Semua bagian masuk rilis pertama (keputusan pemilik); urutan ini hanya menentukan mana dulu. Tonggak M ada di
`docs/spec/PRD.md` bagian 7.

| Tahap | Isi | Lulus bila | Tonggak |
|---|---|---|---|
| 0 | Ukur dasar kecepatan; buktikan pengambilan IDX dan pembacaan PDF di Rust (bagian 7) | Angka dan hasil uji tercatat | M1 |
| 1 | `vg-core` scoring dan batas pasti | **Selesai** | |
| 2 | `vg-core` komponen dan tag; `vg-db` baca | Sama dengan Python pada >= 20 sesi asli | M2 |
| 3 | `vg-core` `technical` dan `setup`; hitungan frekuensi A/B/C | Test per rumus; parameter dibekukan | M3 |
| 4 | Uji retrospektif A/B/C; skema `v2` dan rekaman harian | Status bukti tercatat | M4 |
| 5 | `vg-web`, dimulai dari `/stock` | Angka sama dengan Python; halaman setup jalan | M5 |
| 6 | `vg-sources`, `vg-cli`, EOD bayangan | Hasil sama selama >= 20 hari bursa | M6 |
| 7 | Penggantian | Sesudah 1 Maret 2027, keputusan pemilik, amandemen register | M7 |

Tahap 0 memuat uji risiko terbesar lebih awal. `scripts/compare_shadow.sh` sudah punya pola perbandingan database
bayangan.

## 7. Risiko

| Risiko | Yang harus dibuktikan dulu |
|---|---|
| IDX diblok Cloudflare. Sekarang lolos karena `curl_cffi` meniru TLS Chrome (`sources/idx.py`) | Pustaka Rust pengganti diuji ke IDX dari jaringan yang sama |
| PDF KSEI dan free float dibaca `pdfplumber` (`sources/disclosure_pdf.py`, `freefloat.py`) | Hasil pustaka pengganti sama pada arsip PDF; bila tidak, bagian ini tetap Python |
| Dua basis kode selama berbulan-bulan | Fitur baru dibatasi di Python selama porting |
| ±29.600 baris test Python tidak berpindah otomatis | Tiap crate membawa test sendiri sebelum dinyatakan lulus |
| Kesetaraan hanya pada data contoh | Selalu diulang dengan data asli |

### 7.1 Hasil tahap 0a dan 0b (9 Desember 2026, dari laptop)

| Uji | Hasil |
|---|---|
| 0a. PDF keterbukaan di Rust (`pdf-extract`, parser disalin dari Python) | Sama dengan Python: 106 field, 8 baris transaksi, 0 beda. Hanya **dua** contoh dengan satu templat; PDF free float dan arsip lebih luas belum diuji |
| 0b. IDX dari Rust (`wreq` 6.0.0-rc.31, meniru Chrome 149) | **Gagal:** HTTP 403 halaman tantangan Cloudflare, pada halaman pembuka dan endpoint data |
| Pembanding: `curl_cffi` 0.16.3 dari laptop yang sama, beberapa menit kemudian | Lolos: HTTP 200, 944 saham sesi 8 Desember |

Kesimpulan: **pengambilan IDX tetap di Python** (keputusan PRD nomor 5). Sebabnya belum diketahui; hanya satu profil
browser yang dicoba, dan percobaan lanjutan tidak dilakukan. `wreq` juga masih versi rilis kandidat dan butuh `cmake`
serta `libclang` untuk dikompilasi. Parser PDF boleh dipindahkan setelah diuji pada arsip yang lebih besar.

Konsekuensi arsitektur: `vg-sources` untuk IDX berupa program Python kecil yang tetap menulis ke tabel yang sama;
bagian Rust membaca dari database. Kode percobaan ada di `spikes/`.

## 8. Keputusan yang masih terbuka

1. **Repo Rust di GitHub.** `vektor-gauss-rs` baru repo git lokal (`c8458fb`). Usul: privat.
2. **Pustaka database dan web.** Usul: `sqlx` atau `tokio-postgres`, `axum`, template `askama`; dipilih saat tahap 2.
3. **Nol pengganti data kosong** di lapisan flow: tiru dulu demi kesetaraan (usul), perbaiki sesudahnya.
4. **Dokumen asli dari notebook:** simpan ke `idx/draft/` supaya bagian bertanda **[ringkasan]** bisa dicocokkan.

## 9. Pencocokan dengan catatan arsitektur notebook (9 Desember 2026)

Catatan itu sendiri menyebut sebagian isinya berasal dari draf dan diskusi, sehingga perlu disesuaikan dengan kode.

### 9.1 "Arah arsitektur baru" untuk `src/vg/`

| Butir catatan | Keadaan di `vektor-gauss-idx` |
|---|---|
| Sumber data Tier 0 + Tier 3 | Sudah berjalan |
| Pydantic v2, `psycopg` tanpa ORM, upsert, migrasi aditif | Sudah berjalan (`db/schema.sql` memakai `ADD COLUMN IF NOT EXISTS`) |
| BPI, rasio agresor, divergensi ritel, filter `AKUM-NETRAL-WASH` berstatus probation | Sudah berjalan |
| Batas uji maju `VG_FORWARD_SINCE` | Sudah berjalan |
| Dashboard `:8787`, EOD, Telegram, healthcheck | Sudah berjalan |
| Lingkungan WSL2 | Tidak sesuai: produksi memakai cron di VPS (`ARCHITECTURE.md`) |
| Gaya visual "Quantitative Pro Terminal" | Tidak ada di repo produksi; keputusan tampilan, terpisah dari porting |

Jadi bagian ini bukan pekerjaan baru. Untuk Rust, ia adalah daftar hal yang harus tetap ada setelah dipindahkan.

### 9.2 Workspace Rust

Nama kelima crate sama dengan bagian 3. Pembagian isi `vg-core` menurut catatan:

| Bagian menurut catatan | Di `vg-core` sekarang |
|---|---|
| Kontrak data | `contracts/` |
| Konsentrasi broker, order flow | `concentration/`, `orderflow/` |
| Kohort partisipan | `cohort/` |
| Deteksi anomali/manipulasi | Belum ada. Aturan wash (`is_wash`) menyusul bersama tag (tahap 2) |
| Evaluasi outcomes | **Berbeda:** tetap di Python sampai evaluasi forward selesai (bagian 3), dipindahkan terakhir |

Rust menulis hanya ke skema `v2` (tahap 4) dan, saat EOD bayangan, ke database bayangan (tahap 6). Tabel produksi yang
ada hanya dibaca (bagian 2).
