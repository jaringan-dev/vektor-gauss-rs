---
id: spec-gap-matrix
title: "Vektor Gauss Versi 2: matriks kesenjangan dokumen vs kode"
type: spec
status: historical
updated: 2026-12-10
stage: "0"
tags: [gap matrix, old drafts, docx]
aliases: [V2-GAP-MATRIX.md]
supersedes: []
---

# Vektor Gauss Versi 2: matriks kesenjangan dokumen vs kode

> Catatan 2026-12-09: dokumen historis (dipindah dari repo `idx`). Rujukan ke repo `idx` dan folder `draft/` di bawah menggambarkan keadaan saat ditulis; `idx` kini arsip dan `draft/` tidak ikut dipindah.

Ditulis 9 Desember 2026. Kode acuan: `vektor-gauss-idx` commit `1f8c4c8`. Dokumen yang dinilai: enam docx di `draft/`.

Cara memeriksa: kode dan dokumen dibaca saja. Database, VPS, feed, situs, dan `pytest` tidak disentuh. Butir yang
butuh data nyata ditulis **belum dicek**.

## Keputusan pemilik (9 Des 2026)

1. v2 dikerjakan di repo `idx`, dokumen dulu. Kode tetap di `vektor-gauss-idx`.
2. Sampai evaluasi forward pertama (15 Feb 2027; 9 tag: 1 Mar 2027) hanya dokumen dan UI. Engine, ruleset, `outcomes2`,
   dan tag tidak diubah (`OBSERVATION-CHECKLIST.md` §1).
3. Asumsi: paket feed arjum diperpanjang.

## Cara membaca

| Status | Arti |
|---|---|
| **Ada** | Sudah berjalan di kode sesuai dokumen |
| **Beda** | Ada, tetapi definisi, angka, atau namanya tidak sama |
| **Belum** | Tidak ditemukan di kode |
| **Terkunci** | Mengubahnya dilarang sampai evaluasi forward |

Path relatif terhadap `vektor-gauss-idx`. `engine` = `src/vg/engine/__init__.py`, `scoring` = `src/vg/engine/scoring.py`.

## 1. Ringkasan

- **UI yang diminta sebagian besar sudah ada.** Meter BPI, batang HAKA/HAKI, matriks overlap, pil filter, `/eval`,
  `/system`, dan sidebar lipat sudah berjalan.
- **vg-ta tidak ada.** Tidak ada EMA, squeeze, atau S/R di `src/`. Control B dan C belum bisa diuji, dan PRD §2.3 keliru
  menyebutnya sudah ada.
- **Pasal X bertabrakan dengan register forward yang sudah beku** (definisi BPI, harga entry, pembanding, ambang q, sampel
  minimum). Selama evaluasi pertama belum selesai, register yang menang, jadi Pasal X yang perlu disesuaikan atau
  dinyatakan berlaku hanya untuk uji baru sesudahnya.

## 2. Pasal X (Zero-Assumption Rule, status DRAFT)

| Butir | Status | Bukti | Usulan |
|---|---|---|---|
| X.1 tanpa skor komposit atau model AI | Ada | `scoring` docstring; `ARCHITECTURE.md` §1 | Pertahankan |
| X.1/X.2 tanpa konstanta heuristik | Beda, Terkunci | `engine:35` `PRICE_FLAT_BAND`, `:38` `NONREG_HIGH`, `:95` `BROKER_FOREIGN_BAND`, `:106` `BPI_HIGH` | Dokumen mengakui ambang v1 sebagai beku; aturan kuantil hanya untuk tag baru |
| X.2 normalisasi terhadap ADTV20 (N-BPI) | Belum | BPI dibagi nilai transaksi hari itu (`scoring:96-118`) | Metrik baru, tunda |
| X.2 persentil atau z-score gulir per emiten | Belum | Hanya `avg_ticket_z` dan kuantil panel Price zones (`src/vg/zones.py`) | Tunda |
| X.2 `rules_v2.toml`, `CALIBRATION-REGISTRY.md` | Belum | Berkas tidak ada. Peran register kini di `FORWARD-REGISTER.md` dan `src/vg/ruleset.py` | Putuskan satu register, jangan dua |
| X.3 Net Value Flow dan Overlap3 | Ada | `scoring:96-126` (`overlap3`); nilai broker dari `broker_flows_full` | - |
| X.3 BPI = porsi **net buy** Top-N | Beda | Kode: `cr_buy - cr_sell` dari nilai **gross** (`scoring:118`), sama dengan PRD §2.3 | Perbaiki teks Pasal X |
| X.3 Aggressor Ratio = HAKA/(HAKA+HAKI) | Beda (nama) | Itu `aggr_haka_share` (`scoring:197`); `aggr_ratio` = HAKA/HAKI (`scoring:198`) | Pasal X memakai nama kolom yang ada |
| X.3 aturan baru berbobot 0 | Ada | Semua tag berstatus probation; `AKUM-NETRAL-WASH` sudah ditulis (`engine:842`) dan masuk keluarga 17 tag | Sebut bahwa tag ini sudah berjalan, bukan baru |
| X.4 entry **Open** T+1 | Beda, Terkunci | VWAP T+1 (`src/vg/outcomes2.py:6`, `:65`) | Dokumen ikut VWAP |
| X.4 horizon 1/3/5/10 | Ada | `engine` `_FWD_HORIZONS`; keputusan register memakai r5 | - |
| X.4 pembanding **median** Ukuran x Likuiditas | Beda | `research.py` memakai **rata-rata** 25 bucket ukuran x likuiditas (docstring baris 14); register memakai rata-rata kelas arah harga yang sama (`FORWARD-REGISTER.md` §3 B2) | Dokumen menyebut kedua pembanding dan mana yang menentukan |
| X.4 block bootstrap 95% | Ada | `src/vg/forward_eval.py:125`; `src/vg/research.py` | - |
| X.4 BH q <= 0,05 | Beda, Terkunci | `forward_eval.py:81` `Q_MAX = 0.10`; `research.py:134` `bh_qvalues` | Dokumen ikut 0,10 untuk evaluasi pertama |
| X.4 gerbang N < 30 / N < 150 sinyal | Beda, Terkunci | `forward_eval.py:79` 300 sinyal dan 60 hari; `research.py:52` 150 **hari** | Dokumen ikut register |
| X.5 NULL, bukan 0 atau forward-fill | Beda sebagian | Lihat §2.1 | Catat sebagai pengecualian; periksa dampaknya dengan data |

### 2.1 Tempat kode mengisi 0 untuk data kosong

| Lokasi | Perilaku |
|---|---|
| `engine:141` `nff_idr` (dan `foreign_net_shares`) | Mengembalikan 0 bila beli/jual asing atau nilai kosong. `wsum` (`engine:676`) menjumlahkannya |
| `engine:565` | `COALESCE(SUM(net_val) ... 'F'), 0)`: tidak ada baris asing di top-20 net beli dibaca sebagai 0 |
| `engine:590` | `net_val` kosong dihitung 0 |
| `scoring:188` | `qty` kosong di `done_by_price` dihitung 0 |

**Belum dicek:** berapa baris nyata yang terkena. Audit 2 Nov mencatat arus asing di `price_bars` null 0%
(`ARSITEKTUR-DATA-v1.md` §1); angka itu belum diukur ulang. Mengubahnya menyentuh perhitungan tag: Terkunci. Pemeriksaan
baca-saja di database boleh, dengan izin.

## 3. PRD v1.0

| Butir | Status | Bukti | Usulan |
|---|---|---|---|
| Lingkungan WSL2 | Beda | Produksi di VPS Helipod; PC rumah hanya relay IDX (`ARCHITECTURE.md` §2) | Perbarui dokumen |
| EOD 19:15 WIB | Beda | 18:45 (`deploy/vps/crontab`) | Perbarui dokumen |
| Tier 0 IDX dan KSEI, Tier 3 feed | Ada | `ARCHITECTURE.md` §3 | Lihat Tier 3 di §6 |
| psycopg tanpa ORM, Pydantic v2, upsert, `init-db` idempoten | Ada | `pyproject.toml:8`, `:20`; `db/schema.sql` | - |
| Galat skema masuk `run_log` berprefiks `schema:` | Ada | `src/vg/collect.py:101` | - |
| Arsip mentah + sha256 | Ada | `ARCHITECTURE.md` §5 | - |
| Daftar broker asing memuat `CC`; ritel memuat `NI` | Beda, Terkunci | `src/vg/sources/vektorgauss.py:69` dan `:108`: `CC` bukan asing, `NI` bukan ritel; daftar asing 15 kode, ritel 6 | Dokumen menyalin dari konstanta |
| Netting broker terafiliasi (`broker_affiliation_groups`) | Belum | Tabel ada (`db/schema.sql:355`), tidak dibaca kode mana pun di `src/`. Juga diwajibkan `PRINSIP-DATA.md` C5 | Hapus klaim mitigasi dari PRD sampai dibangun |
| `vg-ta`: EMA-20/50, squeeze, S/R | Belum | `grep` di `src/` kosong. `atr14` ada | Tandai rencana, bukan fitur |
| Sinyal tercatat sebelum 08:00 WIB T+1 | Ada | `FORWARD-REGISTER.md` §3; `engine:67` `EVAL_SOURCE` | - |
| Probation 20-30 sesi forward | Beda, Terkunci | Minimum 60 hari bersinyal dan 300 sinyal | Dokumen ikut register |
| `pytest` 726-821 test | Beda | Catatan 9 Des: 3.782 lulus, 1 dilewati (tidak dijalankan ulang di sini) | Jangan tulis angka tetap |

## 4. Spesifikasi stack dan roadmap

| Butir | Status | Bukti | Usulan |
|---|---|---|---|
| Image `postgres:16-alpine` | Beda | `docker-compose.yml`: `timescale/timescaledb:2.17.2-pg16`. Versi yang terpasang di VPS **belum dicek** | Perbarui dokumen |
| `VG_FORWARD_SINCE = 2026-09-04` | Beda | `engine:55` `FREEZE_SINCE` = 2026-11-09; nilai di VPS 2026-11-09 menurut catatan 6 Des. Register §0: tidak ada periode sebelum 4 Sep yang out-of-sample, dan jam forward mulai 9 Nov | **Perbaiki dulu**, ini paling berbahaya bila disalin |
| PIT `ownership_monthly <= akhir bulan lalu` | Beda (lebih ketat di kode) | `engine:494` `_ksei_metrics2` memakai ketersediaan berkas (jeda 7 hari). Tag KSEI v1 dipensiunkan karena membaca berkas sebelum terbit (amandemen A1) | Dokumen mengikuti aturan KSEI2 |
| PIT `disclosure_holdings.published_date <= as_of` | Beda (nama) | Kolom yang dipakai `filed_date` (`engine:284`, `:340`) | Perbaiki nama |
| PIT `corp_actions.ex_date <= as_of` | Ada | `engine:386` `_share_changes` | - |
| Dead-man's switch `VG_HEALTHCHECK_URL` | Ada | `scripts/eod.sh:210` | - |
| Done details berbatas 15 menit | Ada | `src/vg/config.py:108` | - |
| Skrip pre-flight P6A/P6B memakai `trade_date` | Beda (skrip akan gagal) | `signal_log` dan `broker_flows` memakai `session_date` (`db/schema.sql:293`, `:398`) | Perbaiki sebelum dijalankan |
| Pre-flight di `~/vektor-gauss` (WSL) | Beda | Lihat lingkungan di §3 | Tulis ulang untuk mesin yang dipakai |
| RIR-01..25, bukti Round 4, `docs/PDR-002.md` | Belum | Tidak ada di kedua repo | Lihat keputusan terbuka |

## 5. vg-ta G1-G8 dan Control A/B/C

| Butir | Status | Bukti | Usulan |
|---|---|---|---|
| G1 volatility squeeze | Belum | - | Draf pra-registrasi, Not tested |
| G2 jarak dari EMA-20 dalam ATR | Belum | EMA tidak ada | Sama |
| G3 S/R swing 20 hari | Belum | `src/vg/zones.py` memberi level kuantil, bukan swing | Sama |
| G4 relative strength vs IHSG | **Ada** | `engine:746` `rs_ihsg_5d/10d/20d` | Coret dari daftar celah |
| G5 rezim pasar | Beda | `research.py:223` `regime_labels`: tren COMPOSITE 60 hari, bukan EMA-50 + breadth | Pilih satu definisi di draf |
| G6 rasio volume naik/turun terpisah | Belum | Hanya `vol_surge` (`engine:690`) | Draf |
| G7 prioritas Entry Zone | Belum | - | Lihat §6 butir saran transaksi |
| G8 `entry_trigger` | Belum | - | Lihat §6 butir saran transaksi |
| Control A (flow saja) | Beda | `vg eval` menilai per tag; tidak ada label "PRIME" | Definisikan sinyal A di draf |
| Control B dan C | Belum | Menunggu vg-ta | Tunda sampai sesudah evaluasi pertama |

Menulis draf `PRAREGISTRASI-*-DRAF.md` boleh sekarang. Membekukannya atau menambah tag tidak boleh
(`OBSERVATION-CHECKLIST.md` §1).

## 6. Benturan dengan aturan repo

| Butir | Benturan | Usulan |
|---|---|---|
| Tier 3 | `PRINSIP-DATA.md` Bagian A: Tier 3 = scrape platform ritel, "tidak untuk produksi". Feed arjum berlabel Tier 3 dan dipakai di produksi. Amandemen (RIR-01) belum ada | Amandemen `PRINSIP-DATA.md`: definisikan feed arjum dan syarat pakainya |
| PRIME ACCUMULATION, HOLD/TRAILING, Entry Zone, trigger masuk | `AGENTS.md` §5: deskriptif, tanpa saran beli/jual | Ganti label menjadi deskripsi, atau keluarkan dari v2 |
| Nama "v2" | Sudah dipakai: `V2_TAGS` (`engine:59`), `ret2_*`, `outcomes2` | Beri nama lain, misalnya "Terminal" untuk rilis UI |

## 7. Checklist UI/UX

| Butir | Status | Bukti | Usulan |
|---|---|---|---|
| Tema slate gelap tanpa blur, angka tabular | Beda | Ada tema gelap `#0b1220` (`web/static/css/base.css:49`) di antara beberapa palet; PRD meminta `#0B0F17`/`#1E293B`. `backdrop-filter` tidak dipakai; `tabular-nums` ada | Putuskan apakah palet lain dibuang |
| Sidebar lipat, tersimpan di `localStorage`, laci di ponsel | Ada | `web/templates/base.html:10`, `:44`, `:62` | - |
| `/`: empat kartu KPI | Belum (sengaja dibuang) | `ARCHITECTURE.md` §6 baris Screener | Hapus dari checklist, kecuali pemilik berubah pikiran |
| `/`: pil filter | Ada | `web/home.py:61-65` | - |
| Ambang "Haka Dominant" > 0,60 | Beda | `web/home.py`: `HAKA_DOMINANT = 0.55` | Dokumen ikut kode, atau ubah dengan alasan tertulis |
| `/`: BPI, aggressor bar, overlap, lencana wash | Ada | `web/templates/home.html:305-320`; kolom aggressor hanya bila >= 10% baris punya data | - |
| `/`: kolom divergensi ritel | Belum | Dibaca (`retail_div_state`) tetapi hanya masuk kolom Evidence | Kandidat UI |
| `/stock`: Bandar Power Meter, HAKA/HAKI, matriks overlap, broker map | Ada | `web/templates/stock.html:174`, `:403`, `:409`, `:419` | - |
| `/stock`: riwayat 10 sesi dengan BPI, ritel, aggressor | Beda | Panel Broker scoring sudah punya tabel BPI, shared, porsi HAKA, dan label ritel vs institusi (koreksi: terlewat pada versi pertama). Tabel "Last 10 sessions" belum memuatnya, dan net ritel dalam rupiah per hari belum tampil | **Kandidat UI paling kecil** |
| `/stock`: kartu historical edge | Ada | `stock.html:466` | - |
| `/stock`: stop/target ATR mekanis | Beda (sengaja diganti) | Panel Price zones (`stock.html:491`, `src/vg/zones.py`) menggantikan rencana risiko ATR | Dokumen ikut panel zona |
| `/eval`: H+1..H+10, CI, q, akumulasi vs wash, sparkline bulanan | Ada | `web/app.py:567`, `:328`; `forward_test.html:86`, `:124`, `:158` | - |
| `/eval`: panel Control A/B/C | Belum | Lihat §5 | Tunda |
| `/system`: anggaran done details, run log berfilter | Ada | `web/templates/health.html:24`, `:151-155` | Filter khusus `schema:` belum ada |
| `/system`: heatmap cakupan | Ada, di halaman lain | `/coverage` (`web/coverage.py`) | - |
| NULL tampil N/A tanpa galat 500 | Ada (huruf beda) | `web/home.py` `N/A`; `web/fmt.py:19` `n/a`. Perilaku di situs **belum dicek** | Seragamkan bila mau |
| Rute web baca-saja | Beda sebagian | Ada POST watchlist dan login (`ARCHITECTURE.md` §6) | Perbarui dokumen |

## 8. Yang boleh dikerjakan sekarang

Dokumen (repo `idx`):

1. Koreksi fakta di draf: `VG_FORWARD_SINCE`, jam EOD, lingkungan, daftar broker, nama kolom, vg-ta "belum ada".
2. Selaraskan Pasal X dengan `FORWARD-REGISTER.md`.
3. Draf pra-registrasi vg-ta (G1-G3, G5, G6), berlabel Not tested, tidak dibekukan.
4. Usulan amandemen `PRINSIP-DATA.md` untuk feed arjum.

UI (repo `vektor-gauss-idx`, dengan test, deploy hanya dengan izin):

1. Tambah BPI, aliran ritel, dan aggressor ke tabel 10 sesi di `/stock`.
2. Kolom divergensi ritel di `/`.
3. Filter `schema:` di run log.

## 9. Keputusan sesudah matriks ini (9 Des 2026)

1. Roadmap "Round 4 / RIR-01..25" diarsipkan, bukan gerbang.
2. Pasal X diselaraskan ke register forward.
3. `draft/` tidak masuk commit pertama.

Rinciannya di `docs/spec/PRODUCTION-SPEC.md`. Sesudah keputusan itu `pytest` dijalankan dari klon sekali pakai: 3.782 lulus,
1 dilewati.

Di luar v2: perpanjangan paket arjum (berakhir sekitar 2 Jan 2027; dikoreksi 2026-12-10 dari dashboard, semula tertulis 17 Des) masih harus dilakukan pemilik; keputusan di atas hanya
asumsi untuk dokumen ini (`AGENDA-VPS.md` butir 14).
