---
id: spec-algorithms
title: "Vektor Gauss v2: spesifikasi algoritma"
type: spec
status: current
updated: 2026-12-09
stage: "3"
tags: [algorithms, formulas, technical, setup, evaluation, arms, F.4]
aliases: [V2-ALGORITHMS.md]
supersedes: []
---

# Vektor Gauss v2: spesifikasi algoritma

> Catatan 2026-12-09: dipindah dari repo `idx` (nama lama `V2-ALGORITHMS.md`). Penyebutan repo `idx` dan folder `draft/` di bawah menggambarkan keadaan saat ditulis; dokumen v2 kini hidup di repo ini.

Ditulis 9 Desember 2026. Bagian A dan B disalin dari `vektor-gauss-idx@1f8c4c8`; bila teks ini berbeda dari kode, **kode
yang benar**. Bagian C sampai F adalah rancangan baru, **disetujui pemilik 9 Desember 2026**. **Diperbarui 2026-12-09 (malam): parameter bagian C dan D kini DIBEKU sebagai versi 2.0.0** ([FREEZE-1](../registry/FREEZE-1.md)); angka di bawah tidak boleh diubah kecuali sebagai versi baru dengan jam uji dari nol. Kalimat asli: "boleh diubah sampai
langkah beku (bagian F.4)."

## Alur

```
data tersimpan (per sesi t)
   ├─> B. lapisan FLOW (bandarmologi)   -> komponen + tag        [beku]
   ├─> C. lapisan TEKNIKAL              -> indikator + kondisi   [baru]
   └─> D. SETUP = FLOW x TEKNIKAL       -> status, zona, trigger [baru]
                                             └─> F. evaluasi (A, B, C)
```

Lapisan B dan C tidak saling membaca. Hanya D yang menggabungkan keduanya, supaya masing-masing bisa diuji sendiri.

## A. Aturan dasar

1. **Point-in-time.** Hitungan sesi t hanya memakai data yang sudah tersedia sebelum 08:00 WIB hari berikutnya.
2. **Data kosong** = kosong (`None` / `NULL`), tidak diisi 0, rata-rata, atau sesi sebelumnya. Pengecualian warisan di
   lapisan B dicatat di B.6.
3. **Kalender** = `trading_calendar`. "k sesi lalu" berarti hari bursa, bukan hari kalender.
4. **Penyesuaian harga.** Bila `prev` dari IDX (hanya baris Tier 0) berbeda lebih dari 2% dari close sebelumnya, itu aksi
   korporasi dengan faktor `prev / close_sebelumnya`. Harga lama dikalikan faktor semua aksi sesudahnya sampai t.
5. **Likuid** = nilai transaksi hari t >= Rp5 miliar.
6. **Fraksi harga BEI:** < 200 → 1; < 500 → 2; < 2.000 → 5; < 5.000 → 10; selain itu 25.

## B. Lapisan flow (beku, ruleset `2026-11-21.1`)

### B.1 Masukan

| Data | Tabel | Dipakai untuk |
|---|---|---|
| Harga, volume, nilai, asing, nego, frekuensi, bid/offer, saham beredar (26 sesi) | `price_bars` | komponen B.3 |
| IHSG | `index_bars` (`COMPOSITE`) | kekuatan relatif |
| Net broker (top-20 pembeli bersih) | `broker_flows` | konsentrasi, kelompok |
| Tangga beli/jual (25 per sisi) | `broker_levels` | BPI, batas pasti |
| Transaksi per harga | `done_by_price` | HAKA/HAKI |
| Posisi kumulatif broker | `broker_inventory` | kandidat bandar |
| Kepemilikan bulanan | `ownership_monthly` | KSEI2 |
| Free float | `free_float_monthly` | FLOAT2 |
| Keterbukaan | `disclosure_filings`, `disclosure_holdings` | insider, pemegang besar |
| Perubahan jumlah saham | `corp_actions` | penanda ATR |

### B.2 Scoring broker (sudah ada di Rust, `vg-core`)

- `cr{N}_buy` / `cr{N}_sell` = nilai gross N pembeli / penjual terbesar ÷ nilai transaksi hari itu.
- `bpi{N} = cr{N}_buy - cr{N}_sell`, N = 3 dan 5. `overlap3` = broker yang ada di kedua top-3.
- `haka_share = HAKA / (HAKA + HAKI)`; `aggr_ratio = HAKA / HAKI`; papan RG saja.
- Net ritel, institusi asing, dan lainnya = **rentang pasti** `[lo, hi]`: broker yang tidak tampak di tangga penuh bernilai
  `[0, batas potong]`. Daftar broker: 15 asing, 6 ritel (`sources/vektorgauss.py`); broker asing nonaktif keluar dari
  kelompok sejak tanggalnya kecuali muncul hari itu.

### B.3 Komponen

| Nama | Definisi |
|---|---|
| `nff_d0` | (beli asing - jual asing, lembar) × (nilai ÷ volume) hari t |
| `nff_w1..w4` | jumlah `nff` sesi t-1..t-5, t-6..t-10, t-11..t-15, t-16..t-20. **Hari t tidak ikut.** Kosong bila ada bar hilang |
| `foreign_consistency_10d` | jumlah hari asing net beli dari 10 sesi t-9..t |
| `price_chg_5d` | close_t ÷ (close_t-5 disesuaikan) - 1 |
| `rs_ihsg_{5,10,20}d` | return saham - return IHSG pada jendela sama |
| `atr14` | rata-rata sederhana true range 14 hari **bertransaksi** (mundur maks. 28 sesi, minimal 10); kosong bila jumlah saham berubah |
| `vol_surge` | volume t ÷ rata-rata volume 20 sesi sebelumnya (minimal 10 bervolume) |
| `nonreg_ratio` | nilai nego ÷ nilai total; > 0,20 → penanda `CROSSING-TINGGI` |
| `avg_ticket_z` | z-score nilai/frekuensi terhadap 20 sesi sebelumnya; hanya bila frekuensi >= 20 dan >= 10 pembanding |
| `bid_offer_imb` | (bid - offer) ÷ (bid + offer) |
| `foreign_float_5d` | net asing 5 sesi (lembar) ÷ `tradable_shares` |
| `foreign_float2_5d` | sama, ÷ free float asli; laporan <= 75 hari, sudah terbit, tanpa aksi korporasi sesudahnya |
| `ksei2_*` | perubahan 3 bulan porsi asing / institusi lokal / individu; hanya berkas yang sudah tersedia (jeda 7 hari); batal bila porsi scripless melompat >= 5 poin |
| `bkr_foreign_net_d0` | jumlah `net_val` broker bertanda `F` (hanya pembeli bersih) |
| `bkr_foreign_net_lo/hi` | batas pasti net broker asing |
| `bkr_foreign_inst_net`, `bkr_dom_retail_net` | net broker `F` non-ritel; net broker `D` ritel |
| `bkr_cr1`, `bkr_cr3` | porsi pembelian bersih milik 1 dan 3 pembeli bersih teratas |
| `disclosure_5d`, `_20d` | jumlah pelaporan kepemilikan |

Kuadran (butuh `price_chg_5d` dan `nff_w1`): arah harga = naik (> +2%), turun (< -2%), datar.
naik+asing positif `MARKUP`; naik+negatif `DISTRIBUSI`; datar/turun+positif `AKUMULASI`; datar/turun+negatif `MARKDOWN`;
`nff_w1 = 0` `NETRAL`.

### B.4 Tag: keluarga 17 yang diuji

"nilai" = nilai transaksi hari t. "datar/turun" dan "naik" memakai arah harga 5 sesi.

| Tag | Syarat |
|---|---|
| `AKUM-ASING` | datar/turun, `nff_w1` > 0, `nff_w2` > 0, konsistensi >= 6 |
| `DISTRIBUSI-ASING` | naik, `nff_w1` < 0, konsistensi <= 3 |
| `MARKUP` | naik dan `nff_w1` > 0 |
| `MARKDOWN` | turun dan `nff_w1` < 0 |
| `FLOAT-ASING-PADAT` | `foreign_float_5d` > 1% |
| `TIKET-BESAR-AKUM` | `avg_ticket_z` > 1,5 dan datar/turun |
| `TIKET-KECIL-MARKUP` | `avg_ticket_z` < -1,0 dan naik |
| `CROSSING-TINGGI` | `nonreg_ratio` > 0,20 |
| `KSEI2-INST-AKUM` | perubahan institusi lokal > +0,5 poin |
| `KSEI2-RITEL-EXIT` | perubahan individu lokal < -0,5 poin |
| `BROKER2-ASING-AKUM` | `lo` asing >= 5% nilai dan datar/turun |
| `BROKER2-DOMISILI-KONFIRM` | `nff_d0` dan rentang broker asing sama arah, masing-masing >= 1% nilai |
| `FOREIGN-INST2` | `lo` institusi asing >= 5% nilai |
| `DOM-RETAIL2` | `lo` ritel >= 5% nilai |
| `AKUM-NETRAL-WASH` | `bpi3` >= 0,10 dan `overlap3` >= 2 |
| `BANDAR-CANDIDATE` | `bkr_cr1` >= 0,40, tiket pembeli teratas >= Rp50 juta, posisi kumulatifnya tidak terbukti turun (data kosong lolos) |
| `INSIDER2-AKUM` | pelaporan hari t oleh orang dalam berupa pembelian pasar (bukan repo, gadai eksekusi, hibah, transfer grup, opsi) |

Tanpa `price_chg_5d` atau `nff_w1`, yang masih bisa menyala hanya `KSEI2-*` (institusi dan ritel), `FLOAT-ASING-PADAT`,
`INSIDER2-AKUM`, dan `AKUM-NETRAL-WASH` (juga tag di luar keluarga dari sumber yang sama). Sisanya, termasuk
`CROSSING-TINGGI`, `FOREIGN-INST2`, `DOM-RETAIL2`, dan `BANDAR-CANDIDATE`, butuh keduanya. Saham yang tidak bertransaksi
hari t tidak dihitung sama sekali.

### B.5 Tag lain yang tetap dihitung

Di luar keluarga uji: `BROKER2-ASING-DIST`, `BROKER2-DOMISILI-DIVERGEN`, `INSIDER2-DIST`, `SUBSTANTIAL2-*`,
`FLOAT2-ASING-PADAT`, `KSEI2-KONFIRM`, `KSEI2-DIVERGEN`, `LAPOR-KEPEMILIKAN-RAMAI`, serta tag v1
(`KSEI-*`, `BROKER-ASING-*`, `BROKER-DOMISILI-*`, `FOREIGN-INST`, `DOM-RETAIL`, `INSIDER-*`, `SUBSTANTIAL-*`).
Porting wajib menghasilkan semuanya, supaya riwayat forward tidak putus.

### B.6 Kelemahan warisan (ditiru dulu, diperbaiki sebagai ruleset baru sesudah evaluasi)

- Data asing yang kosong dihitung 0 (`nff_idr`, `foreign_net_shares`); `net_val` dan `qty` kosong dihitung 0.
- Broker terafiliasi belum digabung (`broker_affiliation_groups` tidak dibaca).
- Nilai seri di batas top-3 bergantung urutan baris database.

## C. Lapisan teknikal (baru, dibeku 2.0.0)

Dihitung pada harga **disesuaikan** (A.4), hanya hari bertransaksi, jendela berakhir di t. Parameter di bawah menjawab
G1-G6 dari `draft/`.

| Kode | Definisi | Riwayat minimum |
|---|---|---|
| `ema20`, `ema50` | EMA, k = 2/(N+1), diawali rata-rata N pertama | 3N sesi |
| `atr14_ta` | seperti `atr14` tetapi pada harga disesuaikan (tidak kosong saat split) | 10 true range |
| `trend` | `UP`: close > ema20 > ema50. `DOWN`: close < ema20 < ema50. Selainnya `SIDE` | ema50 |
| `bbw20` (G1) | 4 × simpangan baku populasi close 20 sesi ÷ rata-ratanya | 20 |
| `squeeze` | `bbw20` <= persentil 10 dari `bbw20` 60 sesi sebelumnya | 80 |
| `squeeze_recent` | `squeeze` benar di salah satu sesi t-5..t-1 | 85 |
| `r20`, `s20` (G3) | high tertinggi / low terendah sesi t-20..t-1 | 20 |
| `breakout` | close_t > `r20` | 20 |
| `extension` (G2) | (close - ema20) ÷ `atr14_ta`; `overextended` bila >= 3,0 | ema20 |
| `up_vol_ratio`, `down_vol_ratio` (G6) | rata-rata volume hari naik (atau turun) ÷ rata-rata volume, 20 sesi | 20 |
| `regime` (G5) | `BULL`: IHSG > EMA50-nya dan > 50% saham likuid di atas EMA50-nya. `BEAR`: kebalikannya. Selainnya `NEUTRAL` | 150 |
| `rs20` (G4) | `rs_ihsg_20d` dari B.3 | 20 |

Catatan atas draf lama: Pasal X menyebut squeeze sebagai "persentil ke-**90**" lebar pita. Squeeze berarti pita sempit,
jadi di sini persentil ke-**10**. `squeeze_recent` diperlukan karena pada hari breakout pita sudah melebar.

`regime`, `rs20`, dan rasio volume **tidak** menjadi syarat setup versi pertama; ditampilkan dan dipakai memecah hasil
uji. Menambah syarat tanpa bukti hanya memperkecil sampel.

## D. Setup: gabungan flow dan teknikal (baru, dibeku 2.0.0)

### D.1 Keadaan flow

| Keadaan | Syarat (memakai ambang yang sudah ada) |
|---|---|
| `UNKNOWN` | `bpi3` atau `overlap3` kosong |
| `WASH` | `bpi3` >= 0,10 dan `overlap3` >= 2 |
| `ACCUMULATING` | `bpi3` >= 0,10 dan `overlap3` < 2 |
| `DISTRIBUTING` | `bpi3` <= -0,10 dan `overlap3` < 2 |
| `NEUTRAL` | selainnya |

### D.2 Status setup (diperiksa berurutan, yang pertama cocok menang)

| # | Status | Syarat | Label tampil |
|---|---|---|---|
| 1 | `UNKNOWN` | flow `UNKNOWN` atau indikator wajib kosong | N/A |
| 2 | `WASH` | flow `WASH` | Wash warning |
| 3 | `DISTRIBUTION` | flow `DISTRIBUTING` | Distribution |
| 4 | `LATE_MARKUP` | `overextended` dan `trend` = `UP` | HOLD / TRAILING |
| 5 | `PRIME` | flow `ACCUMULATING`, `squeeze_recent`, `breakout`, `trend` ≠ `DOWN`, likuid | PRIME ACCUMULATION |
| 6 | `WATCH` | flow `ACCUMULATING` | Accumulation, no confirmation |
| 7 | `NONE` | selainnya | — |

### D.3 Zona masuk (G7), hanya untuk `PRIME`

- `cost3` = harga beli rata-rata top-3 pembeli gross hari t: Σ`val` ÷ Σ(`val` ÷ `avg_price`) dari `broker_levels`
  (tidak bergantung satuan `vol`).
- Bila `cost3` ada dan |`cost3` - `ema20`| < `atr14_ta`: zona = [min, max] dari keduanya.
  Selainnya: zona = [`ema20`, `ema20` + 0,5 × `atr14_ta`].
- Batas bawah dibulatkan turun, batas atas dibulatkan naik ke fraksi harga. `mid` = tengah zona.
- `stop` = zona bawah - 1 × `atr14_ta`, dibulatkan turun. `R` = `mid` - `stop`. Level `1R` dan `2R` = `mid` + R, + 2R.

### D.4 Trigger (G8): `OnCloseAboveEntryMid`

Setup berlaku 5 sesi sesudah t. Zona, stop, dan level tidak dihitung ulang selama itu.

```
untuk s = t+1 .. t+5:
    bila flow_s = WASH atau DISTRIBUTING        -> CANCELLED
    bila close_s < stop                          -> CANCELLED
    bila low_s <= zona_atas dan close_s > mid    -> TRIGGERED di s (harga masuk acuan: VWAP s+1)
sesudah t+5 tanpa trigger                        -> EXPIRED
```

Syarat `low_s <= zona_atas` perlu: sesudah breakout, close hampir selalu di atas `mid`, sehingga "close di atas mid" saja
akan menyala tanpa harga pernah kembali ke zona.

Satu saham hanya punya satu setup aktif; `PRIME` baru selama setup masih `PENDING` diabaikan.

### D.5 Sesudah trigger (deskriptif)

- Selesai pada yang pertama: low <= `stop`; high >= `2R`; atau 20 sesi.
- Bila stop dan target tersentuh pada hari yang sama, dihitung **stop**.
- Pada `LATE_MARKUP`: `trail` = max(trail sebelumnya, close tertinggi sejak overextended - 2 × `atr14_ta`).

## E. Bukti yang sudah ada, dibaca sebelum berharap

Diringkas dari `RINGKASAN-PENGUJIAN.md` di repo produksi. Semuanya uji retrospektif.

| Gagasan yang mirip | Hasil |
|---|---|
| Masuk di bawah/di dalam pita biaya pembeli, dengan stop dan target | Tidak didukung; kedua lengan rugi setelah biaya |
| Stop 2 × ATR dengan target 1R-3R | Rugi setelah biaya |
| Tanda akumulasi pada saham uptrend (5 dan 20 sesi) | Tidak didukung |
| Pola harga SMC (FVG, sweep, BOS) dengan aliran asing | Tidak didukung |
| BPI 5 sesi kuintil atas vs bawah | Tidak ada keunggulan |

Setup D belum pernah diuji (squeeze dan breakout belum ada di uji mana pun), tetapi kerabat dekatnya gagal. Karena itu
**setiap zona, trigger, dan level ditampilkan bersama status buktinya**, dan statusnya sekarang `Not tested`.

## F. Evaluasi

### F.1 Tiga lengan

| Lengan | Sinyal pada hari t |
|---|---|
| A (flow saja) | flow `ACCUMULATING`, likuid |
| B (gabungan) | status `PRIME` |
| C (teknikal saja) | `squeeze_recent`, `breakout`, `trend` ≠ `DOWN`, likuid |

Dua pertanyaan utama: **B - C > 0** (apakah flow menambah sesuatu pada teknikal?) dan **B - A > 0** (sebaliknya).
Uji trigger dan zona (D.3-D.5) adalah pertanyaan ketiga, dihitung terpisah.

### F.2 Cara mengukur

Mengikuti register forward supaya tidak ada dua standar: masuk VWAP t+1; return 5 sesi (utama), 10 dan 20 (sekunder);
disesuaikan harga acuan dan dividen; biaya 0,4% + 1 tick (juga dilaporkan dengan dampak pasar); selisih berpasangan per
hari dengan block bootstrap 2.000 ulangan; koreksi Holm atas dua pertanyaan utama; minimal 300 sinyal dan 60 hari.

### F.3 Aturan keputusan (ditetapkan sebelum angka dilihat)

| Hasil | Syarat | Akibat |
|---|---|---|
| `Supported` | B - C dan B - A positif (interval 95% di atas 0) **dan** return B bersih > 0 | Label boleh menyebut hasil uji |
| `Not supported` | selain itu, sampel cukup | Status `Not supported` tampil di samping setup |
| `Inconclusive` | sampel kurang | Tetap `Not tested` |

### F.4 Urutan, agar tidak menipu diri sendiri

1. Hitung **frekuensi** saja (berapa sinyal A, B, C; tanpa return). Bila B terlalu jarang, ubah parameter sekarang.
2. **Bekukan** parameter C dan D (nomor versi + hash), dicatat di register sebagai amandemen tersendiri (seperti A2).
3. Uji retrospektif, berlabel retrospektif.
4. Rekam forward sejak tanggal beku; hanya ini yang boleh disebut forward.

Mengubah parameter sesudah langkah 2 = versi baru dengan jam uji dari nol.
