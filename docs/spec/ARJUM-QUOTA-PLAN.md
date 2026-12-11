---
id: spec-arjum-quota-plan
title: "Rencana turun ke kuota arjum gratis (1.000 panggilan per hari), untuk ditinjau pemilik"
type: spec
status: current
updated: 2026-12-11
stage: "5"
tags: [arjum, feed quota, production, plan, done details, backfill, deploy]
aliases: []
supersedes: []
---

# Rencana turun ke kuota arjum gratis

**Status: kode sudah di-deploy (2026-12-10, `598a540`). `VG_ILLIQUID=0` sudah diisi 2026-12-11. `VG_DONE_DETAILS=0` belum: rencananya sekitar 28 sampai 30 Desember, kecuali paket diperpanjang.** Rencana ini hanya dipakai bila paket Supporter tidak diperpanjang. Paket berakhir sekitar **2027-01-02**; sesudahnya kuota 1.000 panggilan per hari. Yang diubah adalah produksi (repo `vektor-gauss`, VPS), sehingga tiap langkah perlu izin pemilik.

## 1. Perkiraan pemakaian sesudah perubahan

| Pengambilan | Panggilan per hari | Keputusan |
|---|---|---|
| Ringkasan broker (`collect-broker-summary --full`) | ~350 | tetap: lengan A, B, C dan tag broker v1 |
| Tabel broker lengkap (`collect-broker-full`) | ~350 | tetap: halaman Brokers; tidak dipakai tag |
| Inventory, kapitalisasi pasar, peringkat, screener, status | ~30 | tetap: inventory dibaca tag `BANDAR-CANDIDATE` |
| Tape (`collect-done-details`) | 770 sampai 1.600 | **dimatikan** |
| Saham tidak likuid (`broker-illiquid`, 00:10) | 200 sampai 520 | **dimatikan** |
| **Jumlah** | **~730** | di bawah 1.000, sisa ~270 |

Dasar angka: `feed_call_log` 7 sampai 10 Desember 2026 dan dashboard (10 Desember: 1.498, cocok). Daftar saham broker memakai "likuid pada salah satu dari 20 sesi terakhir". Saat pasar ramai daftar itu bisa membesar (perkiraan sampai ~500, belum diukur), sehingga ringkasan plus tabel lengkap bisa mendekati 1.000. Lihat bagian 6.

## 2. Perubahan

### 2.1 Tape: satu saklar di `scripts/eod.sh` (kode, satu commit)

Tidak ada pengaturan yang bisa mematikannya sekarang (`VG_DONE_BUDGET_MINUTES=0` berarti tanpa batas, bukan mati). Baris 149 menjadi:

```bash
# VG_DONE_DETAILS=0 turns the harvest off (free feed quota: 1,000 calls a day).
if [ "${VG_DONE_DETAILS:-1}" = "1" ]; then
  feed vg collect-done-details --watchlist-only --max-pages 400 || true
fi
```

Saat dikerjakan ketemu bahwa `watch.py` akan memperingatkan "done details" setiap malam, sehingga saklar yang sama juga dibaca di sana (`CONFIG.done_details`). Nilai bawaan `1`, jadi deploy saja tidak mengubah perilaku. Tes perilaku ada di `tests/test_done_details_switch.py`. Tes yang ada tetap berlaku (baris masih diawali `feed`). `ruleset.fingerprint()` tidak mencakup skrip, jadi register forward v1 tidak berubah.

### 2.2 Pengaturan di `.env` VPS (tanpa kode)

```
VG_DONE_DETAILS=0
VG_ILLIQUID=0
```

`VG_ILLIQUID` sudah dibaca `scripts/deep_backfill.sh`. Backfill K7 sendiri sudah habis (0 hari tersisa), jadi sesudah ini pekerjaan 00:10 tidak memanggil feed. Bila K7 kelak punya sisa, ia memakai `VG_DEEP_BUDGET=37500`; baris itu diturunkan ke `0` atau jadwal 00:10 dihapus dari crontab.

### 2.3 Pengingat Telegram (`deploy/vps/crontab`, kosmetik)

Dua pengingat memakai tanggal lama (10 dan 17 Desember). Ganti menjadi 20 Desember 2026 ("putuskan kuota") dan 2 Januari 2027 ("kuota turun hari ini"). Pasang ulang crontab.

## 3. Urutan pelaksanaan (mengikuti `AGENTS.md` bagian 2 di repo produksi)

Paling lambat **30 Desember 2026**, di luar jendela 18:45 sampai 21:30 WIB.

1. Commit perubahan 2.1 dan 2.3 di `vektor-gauss`; tes lulus; push.
2. Di VPS: `git status` bersih, cadangkan, `git merge --ff-only origin/main`, `py_compile` dan `pytest`. `vg-web` di-restart (`watch.py` dipakai `/health`), lalu cek `/healthz` dan `/health`.
3. Tambahkan dua baris `.env`; pasang ulang crontab.
4. Malam pertama: cek `feed_call_log` (tidak ada `collect-done-details` dan `broker-illiquid`; total di bawah 800) dan `deploy/check_forward.sql` (sesi itu `forward`).

Menjalankannya sebelum 2 Januari memberi beberapa hari pembuktian selagi kuota masih longgar.

**Membatalkan:** hapus dua baris `.env`. Tidak ada data yang dihapus.

## 4. Yang hilang

- Rasio HAKA/HAKI di halaman web produksi berhenti terisi. Perekam transaksi gratis **belum bisa menggantikannya**: pada 85 saham-hari lengkap (9 November sampai 10 Desember) hanya 24% cocok (syarat 90%), selisih rata-rata 6,3 poin.
- Perbandingan `vg compare-flow` tidak mendapat saham-hari baru. Pesan checkpoint malam akan tetap memuat hasil lama.
- Tabel lengkap saham tidak likuid tidak bertambah lagi untuk backtest.
- Tag yang sedang diuji **tidak** terpengaruh: kode penentu 17 tag tidak membaca tape.

## 5. Yang tidak diubah

Daftar saham broker, aturan sinyal, perekam v2, register forward v1 dan v2, data yang sudah tersimpan.

## 6. Risiko dan batas

- **Hari terlewat harus disusul.** Dua hari sekaligus (~1.460) melebihi kuota. Ringkasan broker diambil lebih dulu, jadi data wajib masuk; tabel lengkap hari itu bisa terpotong dan perlu disusul di akhir pekan.
- **Pasar ramai.** Bila ringkasan dan tabel lengkap masing-masing mendekati 500, matikan juga tabel lengkap (butuh saklar kedua seperti 2.1).
- **Jangan** menyempitkan daftar saham menjadi likuid hari itu: perekam v2 menunda bila data di bawah 90% hari sebelumnya, yang akan terjadi pada 24 dari 250 hari.
- **Belum diperiksa:** apakah perekam transaksi WebSocket tetap bisa dipakai pada akun gratis; apakah ada penggunaan feed lain di luar produksi (MCP `idx-edge`) yang ikut memakan kuota.
- **Terpisah dari rencana ini:** disk VPS tinggal 9,3 GB (84% terpakai).
