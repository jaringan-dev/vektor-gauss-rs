---
id: index
title: "Indeks dokumen dan cara mengambil informasi"
type: status
status: current
updated: 2026-12-10
stage: all
tags: [index, map, retrieval, rag, aliases, how to search]
aliases: []
supersedes: []
---

# Indeks dokumen

Peta semua dokumen proyek. Mulai dari [STATUS](STATUS.md) dan [ROADMAP](ROADMAP.md); sisanya diambil per potongan lewat pencarian.

## Cara mengambil informasi

Cara mengambil informasi proyek: jangan membaca semua dokumen, cari potongan yang relevan.

- `python3 tools/kb.py search "biaya transaksi"` memberi 5 potongan teratas (`path#anchor`, jenis, status, kutipan). Tambah `--full` untuk isi utuh, `--type spec` atau `--status current` untuk menyaring.
- `python3 tools/kb.py get docs/DECISIONS.md#d-015-biaya-transaksi-04-terverifikasi-dengan-tarif-broker-pemilik` mencetak satu potongan.
- Pencarian bersifat leksikal (kata kunci) dengan sinonim Indonesia-Inggris dari `tools/kb_synonyms.tsv`; bukan pencarian makna. Bila hasilnya kosong, coba kata lain atau istilah Inggris/Indonesia padanannya.
- Kutip `path#anchor` saat menjawab, supaya pemilik bisa memeriksa.

## Dokumen

| Dokumen | Jenis | Status | Isi |
|---|---|---|---|
| [STATUS](STATUS.md) | status | current | Keadaan sekarang, berikutnya, menunggu pemilik, tenggat |
| [ROADMAP](ROADMAP.md) | roadmap | current | Tahap 0 sampai 7, tonggak M1 sampai M7, ketergantungan |
| [DECISIONS](DECISIONS.md) | decision | current | Log keputusan D-001 dst: siapa, apa, kenapa |
| [LOG](LOG.md) | log | current | Catatan progres bertanggal per tahap |
| [GLOSSARY](GLOSSARY.md) | glossary | current | Istilah: BPI, wash, PRIME, lengan A/B/C, r5, tersegel |
| [PRD](spec/PRD.md) | spec | current | Produk, keputusan pemilik P1 sampai P5, Q1 sampai Q5, tonggak |
| [ALGORITHMS](spec/ALGORITHMS.md) | spec | current | Rumus teknikal (C), setup (D), evaluasi (F) |
| [RUST-DESIGN](spec/RUST-DESIGN.md) | spec | current | Arsitektur crate, data, urutan kerja, risiko, hasil tahap 0 |
| [PRODUCTION-SPEC](spec/PRODUCTION-SPEC.md) | spec | current | Spesifikasi produksi Python selama masa transisi |
| [PAGES-PLAN](spec/PAGES-PLAN.md) | spec | draft | Peta 8 halaman dari 25 halaman produksi, tumpang tindih, sistem tampilan |
| [STAGE6-PLAN](spec/STAGE6-PLAN.md) | spec | current | Usulan (belum disetujui) tahap 6: EOD bayangan hanya untuk compute, keputusan yang dibutuhkan |
| [V1-DATA](spec/V1-DATA.md) | spec | current | Data sumber v1 yang diekspor: 34 tabel, rentang, keterbatasan, berkas mentah |
| [ARJUM-QUOTA-PLAN](spec/ARJUM-QUOTA-PLAN.md) | spec | current | Rencana turun ke kuota arjum gratis, usulan untuk ditinjau |
| [GAP-MATRIX](spec/GAP-MATRIX.md) | spec | historical | Matriks kesenjangan draf lama dan kode |
| [FREQUENCY-ABC](studies/FREQUENCY-ABC.md) | study | current | Frekuensi lengan A/B/C, laju forward, asal data backfill |
| [BROKER-LEVELS-2023-2024](studies/BROKER-LEVELS-2023-2024.md) | study | current | Cakupan tangga broker, sebaran `bpi3` |
| [RETURN-2023-2024](studies/RETURN-2023-2024.md) | study | current | Studi return eksplorasi, 7 varian, 14 uji |
| [FREEZE-1](registry/FREEZE-1.md) | registry | frozen | Pembekuan 2.0.0: parameter, hash, protokol, aturan keputusan |
| [SEALED-TEST-1](registry/SEALED-TEST-1.md) | registry | frozen | Hasil uji tersegel (Inconclusive), catatan biaya |

## Nama lama

Dokumen dulu berada di repo `idx` dengan nama `V2-*.md`. Komentar di berkas kode beku masih memakai nama lama; tabel ini memetakannya.

| Nama lama | Sekarang |
|---|---|
| `V2-PROGRESS.md` | [STATUS](STATUS.md) (keadaan) dan [LOG](LOG.md) (riwayat) |
| `V2-PRD.md` | [PRD](spec/PRD.md) |
| `V2-ALGORITHMS.md` | [ALGORITHMS](spec/ALGORITHMS.md) |
| `V2-RUST-DESIGN.md` | [RUST-DESIGN](spec/RUST-DESIGN.md) |
| `V2-SPECIFICATION.md` | [PRODUCTION-SPEC](spec/PRODUCTION-SPEC.md) |
| `V2-GAP-MATRIX.md` | [GAP-MATRIX](spec/GAP-MATRIX.md) |
| `V2-FREKUENSI-ABC.md` | [FREQUENCY-ABC](studies/FREQUENCY-ABC.md) |
| `V2-STUDI-BROKER-2023-2024.md` | [BROKER-LEVELS-2023-2024](studies/BROKER-LEVELS-2023-2024.md) |
| `V2-STUDI-RETURN-2023-2024.md` | [RETURN-2023-2024](studies/RETURN-2023-2024.md) |
| `V2-FREEZE-1.md` | [FREEZE-1](registry/FREEZE-1.md) |
| `V2-HASIL-UJI-TERSEGEL-1.md` | [SEALED-TEST-1](registry/SEALED-TEST-1.md) |

## Aturan menulis dokumen (ditegakkan `kb.py lint`)

Aturan menulis dokumen supaya potongannya bisa ditemukan dan berdiri sendiri.

1. Front matter wajib: `id`, `title`, `type`, `status` (current, frozen, historical), `updated` (tanggal mutlak), `stage`, `tags`, `aliases`, `supersedes`.
2. Satu potongan = satu bagian H2 atau H3, mandiri: kalimat pertamanya menyebut subjeknya (bukan "ini" atau "itu" yang merujuk bagian lain), sekitar 400 kata atau kurang.
3. Satu sumber per fakta: status dan tahap hanya di STATUS dan ROADMAP; dokumen lain menautkan. Tanggal selalu mutlak.
4. Dokumen `frozen` tidak diedit selain koreksi tercatat; dokumen `historical` diturunkan peringkatnya di pencarian.
5. STATUS paling banyak 80 baris dan ditulis ulang tiap sesi; LOG dan DECISIONS hanya ditambah.
