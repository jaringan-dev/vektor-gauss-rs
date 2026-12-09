---
id: registry-sealed-test-1
title: "Hasil uji tersegel #1 (retrospektif, 2025 sampai Desember 2026)"
type: registry
status: frozen
updated: 2026-12-09
stage: "3d"
tags: [sealed test, inconclusive, cost, broker fee]
aliases: [V2-HASIL-UJI-TERSEGEL-1.md]
supersedes: []
---

# Hasil uji tersegel #1 (retrospektif, 2025 sampai Desember 2026)

Dijalankan **satu kali** pada 9 Desember 2026 (malam), sesudah pembekuan `docs/registry/FREEZE-1.md` (commit `bd8be1bb`, tag `freeze-v2.0.0`) dan
pra-registrasi aturan keputusannya (commit `9079fb0` di repo `idx`, kini arsip). Catatan jalan: `freeze/sealed-run.log`
(`OPENED ... B=153 days=109`). Tidak ada jalan kedua, tidak ada galat, tidak ada parameter yang diubah. Label: **retrospektif**
(flow sebelum 2 November 2026 adalah backfill), bukan bukti forward.

Sinyal 2 Januari 2025 sampai 2 Desember 2026 (457 hari; sinyal sesudahnya belum punya t+5). Satu konfigurasi, parameter 2.0.0.

| Kelompok | Sinyal | Hari | r5 bruto | r5 bersih (biaya B) |
|---|---|---|---|---|
| Semesta likuid | 85.563 | 457 | -0,47% | -1,48% |
| A (flow saja) | 8.651 | 457 | +0,08% | -0,82% |
| **B (PRIME)** | **153** | **109** | -0,33% | -1,19% |
| C (teknikal saja) | 1.696 | 349 | -0,29% | -1,36% |

| Pertanyaan | Selisih (bruto) | Selang 95% | p | p Holm (2) |
|---|---|---|---|---|
| B - C | -0,10% | -1,82% sampai +1,71% | 0,994 | 0,994 |
| B - A | -0,64% | -2,12% sampai +0,79% | 0,344 | 0,689 |

## Putusan menurut aturan yang ditetapkan sebelumnya: **Inconclusive**

Sampel B **153 sinyal** (minimum 300), 109 hari (minimum 60). Sampel kurang, jadi hasilnya `Inconclusive` dan setup tetap berlabel `Not tested`.
Perkiraan saya sebelumnya ("sekitar 353 sinyal B") adalah jumlah di seluruh 2023-2026; periode uji ini sendiri hanya 153.

## Yang bisa dan tidak bisa dikatakan

- Tidak ada bukti bahwa flow menambah pada teknikal atau sebaliknya; selang terlalu lebar (sekitar +/-1,7 poin) untuk menyimpulkan ada atau tidaknya efek.
- Titik taksiran B - C dan B - A keduanya negatif, tetapi dalam noise; itu bukan temuan.
- **Semua kelompok rugi setelah biaya** (-0,82% sampai -1,48% per 5 sesi); pasar likuid 2025-2026 turun rata-rata -0,47% bruto per 5 sesi.
- **Pengamatan tanpa uji (bukan temuan):** A (flow saja) lebih baik daripada semesta di kedua periode: +0,08% dibanding -0,47% (2025-2026) dan
  -0,06% dibanding -0,29% (2023-2024). A - semesta tidak terdaftar sebagai pertanyaan, jadi tidak diuji dan tidak boleh disebut hasil. Bila ingin dijadikan
  pertanyaan forward, itu harus didaftarkan **sebelum** data forward masuk (amandemen baru; parameter beku tidak berubah).
- Menggabungkan 2023-2024 dan 2025-2026 (sekitar 350 sinyal B) memenuhi 300, tetapi itu mengubah aturan yang sudah didaftarkan (2023-2024 adalah eksplorasi).
  Tidak dilakukan; hanya bisa dengan keputusan pemilik dan amandemen tercatat.

## Langkah berikut yang mungkin

1. **Biarkan forward berjalan** dengan parameter 2.0.0 (laju 0,33 sampai 0,42 sinyal B per hari; 300 sinyal butuh sekitar 2,9 sampai 3,7 tahun; koreksi 2026-12-09: semula tertulis "2 sampai 3 tahun", salah hitung dari 300 dibagi 0,33 sampai 0,42 per hari). Bangun perekam harian v2 (tahap 4) supaya sinyal dicatat pada harinya.
2. **Daftarkan pertanyaan tambahan untuk forward** (mis. A dibanding semesta) sebelum data forward masuk.
3. Selesaikan komponen yang belum ada: keluar setelah trigger (D.5), skema v2, perekam harian.

## Catatan biaya (diverifikasi pemilik, 9 Desember 2026)

Tarif broker pemilik untuk saham reguler: fee beli 0,15% + fee jual 0,25% (sudah termasuk PPh final jual 0,1%, levy, PPN) = **0,40% pulang-pergi**,
sama dengan 0,4% yang dipakai di register dan di `final_test.rs`. Tidak termasuk di angka itu: bea meterai Rp10.000 per hari bila nilai transaksi
> Rp10 juta (tetap, bukan persen; 0,1% untuk transaksi Rp10 juta dan 0,01% untuk Rp100 juta) dan biaya datafeed Rp16.650 per bulan (diabaikan).
Selisih spread (1 tick) dan dampak pasar tetap asumsi tersendiri. Tarif ETF, right, dan warrant berbeda (0,15% + 0,15%) dan tidak dipakai di uji ini.
Tidak ada angka yang diubah; uji beku tetap berlaku.
