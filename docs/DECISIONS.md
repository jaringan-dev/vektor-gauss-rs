---
id: decisions
title: "Log keputusan"
type: decision
status: current
updated: 2026-12-12
stage: all
tags: [decisions, owner, rationale, adr]
aliases: []
supersedes: []
---

# Log keputusan

Log ini hanya ditambah. Satu keputusan per bagian: siapa memutuskan, apa, kenapa, bukti, dan statusnya. Keputusan yang dibatalkan tidak dihapus; diberi status `diganti oleh D-xxx`.

## D-001 v2 menggabungkan bandarmologi dan analisis teknikal

Keputusan D-001 (2026-12-09, Pemilik (PRD P1)): v2 menjadi alat riset yang menggabungkan bandarmologi dengan teknikal menjadi setup berstatus, berzona masuk, dan bertrigger.

- Alasan: Pertanyaan riset: apakah flow menambah pada teknikal.
- Bukti: [PRD](spec/PRD.md) bagian 2
- Status: berlaku

## D-002 Zona masuk, trigger, dan label setup boleh ditampilkan

Keputusan D-002 (2026-12-09, Pemilik (PRD P2)): Sistem boleh menampilkan zona masuk dan trigger serta label seperti PRIME dan HOLD. Ini mengubah aturan bahasa deskriptif-saja produksi, hanya untuk v2.

- Alasan: Setup tanpa zona tidak bisa dipakai.
- Bukti: [PRD](spec/PRD.md) bagian 2
- Status: berlaku

## D-003 Skema database sama, hasil v2 ke skema v2

Keputusan D-003 (2026-12-09, Pemilik (PRD P3)): v2 memakai skema database yang sama dengan produksi; hasil v2 ditulis ke skema tambahan `v2`.

- Alasan: Rollback ke Python tetap mungkin; paritas bisa dibandingkan.
- Bukti: [PRD](spec/PRD.md) bagian 2
- Status: berlaku; skema `v2` belum dibuat (tahap 4)

## D-004 Rilis Rust pertama mencakup semuanya

Keputusan D-004 (2026-12-09, Pemilik (PRD P4)): Rilis Rust pertama memuat engine, web, pengambil data, dan EOD. Bagian yang gagal di Rust tetap Python.

- Alasan: Menghindari dua basis kode jangka panjang.
- Bukti: [PRD](spec/PRD.md) bagian 2
- Status: berlaku

## D-005 Arsitektur dimatangkan di awal, penyesuaian sambil jalan

Keputusan D-005 (2026-12-09, Pemilik (PRD P5)): Arsitektur dan struktur algoritma dimatangkan di awal; parameter baru dibeku sesudah hitungan frekuensi.

- Alasan: Persetujuan bukan pembekuan.
- Bukti: [PRD](spec/PRD.md) bagian 2 dan 8
- Status: berlaku

## D-006 Parameter teknikal dan syarat PRIME sesuai usulan

Keputusan D-006 (2026-12-09, Pemilik (PRD Q1 sampai Q3)): EMA 20/50, squeeze persentil 10 dari 60 sesi, breakout 20 sesi, extension 3 ATR. PRIME butuh flow akumulasi dan squeeze dan breakout. Rezim pasar bukan syarat setup, hanya memecah hasil.

- Alasan: Longgarkan hanya bila frekuensi terlalu jarang; ternyata tidak perlu untuk uji retrospektif.
- Bukti: [PRD](spec/PRD.md) bagian 8; [FREQUENCY-ABC](studies/FREQUENCY-ABC.md)
- Status: dibeku di 2.0.0

## D-007 Setup yang Not supported disembunyikan garisnya

Keputusan D-007 (2026-12-09, Pemilik (PRD Q4)): Bila uji menyatakan Not supported, garis zona disembunyikan dan status ditampilkan, sama dengan aturan situs sekarang.

- Alasan: Mencegah garis yang tampak meyakinkan tanpa bukti.
- Bukti: [PRD](spec/PRD.md) bagian 8
- Status: berlaku

## D-008 Pengambilan data IDX tetap Python

Keputusan D-008 (2026-12-09, PRD Q5 dan hasil tahap 0b): Bagian yang tidak lolos Cloudflare IDX atau gagal membaca PDF tetap Python. Tahap 0b: HTTP 403 dari Rust sementara `curl_cffi` lolos dari laptop yang sama.

- Alasan: Sebab 403 belum diketahui; hanya satu profil browser dicoba.
- Bukti: [RUST-DESIGN](spec/RUST-DESIGN.md) bagian 7.1
- Status: berlaku; konfirmasi permanen menunggu pemilik

## D-009 Produksi Python baca-saja sampai evaluasi forward 2027

Keputusan D-009 (2026-12-09, Pemilik): Engine, ruleset, dan tag produksi tidak diubah sebelum evaluasi forward 2027-02-15 dan 2027-03-01.

- Alasan: Menjaga register forward produksi tetap sah.
- Bukti: [LOG](LOG.md)
- Status: berlaku

## D-010 Akses database hanya baca-saja lewat ssh dan psql

Keputusan D-010 (2026-12-09, Pemilik): Transaksi READ ONLY, `SET LOCAL ROLE vg_ro`, ROLLBACK. Tidak ada port forwarding: `sshd` VPS memakai `AllowTcpForwarding remote` dan tidak disiasati. `PgSource` baru berjalan di VPS (tahap 6).

- Alasan: Pemilik memilih "tulis dulu, uji lewat psql".
- Bukti: [LOG](LOG.md) entri tahap 2.2c
- Status: berlaku

## D-011 Data produksi tidak pernah di-commit

Keputusan D-011 (2026-12-09, Pemilik): Data produksi disimpan di `~/vg-data/` (di luar repo, folder bisa diganti dengan `VG_DATA_DIR`) dan dijelaskan oleh `data/MANIFEST.tsv`; pengait pra-commit menolak file data dan file di atas 1 MB.

- Alasan: Data akan membesar; repo harus kecil dan bisa dibaca AI.
- Bukti: `data/README.md`
- Status: berlaku

## D-012 Nama file dan folder dalam bahasa Inggris

Keputusan D-012 (2026-12-09, Pemilik): Nama berkas Inggris; isi dokumen boleh Indonesia.

- Alasan: Konvensi proyek.
- Bukti: [STATUS](STATUS.md)
- Status: berlaku

## D-013 Periode studi: 2023-2024 eksplorasi, 2025 sampai Desember 2026 tersegel

Keputusan D-013 (2026-12-09, Pemilik): Eksplorasi hanya pada 2023-2024. Periode 2025 sampai Desember 2026 tidak dilihat sampai parameter dibeku. Daftar varian maksimal 10 dan semuanya dicatat; horizon return utama dikunci 5 sesi.

- Alasan: Mencegah overfitting pada data yang sama dengan bukti.
- Bukti: [BROKER-LEVELS](studies/BROKER-LEVELS-2023-2024.md); [RETURN](studies/RETURN-2023-2024.md)
- Status: terpenuhi

## D-014 Opsi A: bekukan parameter usulan 2.0.0, buka periode tersegel satu kali

Keputusan D-014 (2026-12-09, Pemilik): Parameter usulan dibeku apa adanya (tag `freeze-v2.0.0`, commit `bd8be1bb`, manifest `freeze/v2.0.0.sha256`). Aturan keputusan didaftarkan sebelum data tersegel dibuka; dijalankan sekali, hasil `Inconclusive`. Pilihan interpretasi tahap 3a (persentil linear, `<=` dan `>`, riwayat minimum, rezim BEAR) ikut beku.

- Alasan: Studi eksplorasi tidak memberi alasan mengubah parameter; tidak ada yang disetel, jadi tidak ada yang bisa overfit.
- Bukti: [FREEZE-1](registry/FREEZE-1.md); [SEALED-TEST-1](registry/SEALED-TEST-1.md)
- Status: berlaku; perubahan = versi baru

## D-015 Biaya transaksi 0,4% terverifikasi dengan tarif broker pemilik

Keputusan D-015 (2026-12-09, Pemilik): Saham reguler: fee beli 0,15% + fee jual 0,25% = 0,40% pulang-pergi (termasuk PPh final, levy, PPN). Bea meterai Rp10.000 per hari bila nilai di atas Rp10 juta; datafeed Rp16.650 per bulan diabaikan. Spread 1 tick dan dampak pasar tetap asumsi.

- Alasan: Angka 0,4% di register produksi tadinya asumsi tanpa dasar tarif; kini cocok dengan tarif nyata.
- Bukti: [SEALED-TEST-1](registry/SEALED-TEST-1.md) catatan biaya
- Status: berlaku

## D-016 Konteks AI: dokumen siap-RAG dengan indeks pencarian lokal

Keputusan D-016 (2026-12-09, Pemilik): Dokumen proyek ditulis per potongan kecil dengan metadata dan dicari lewat `tools/kb.py` (SQLite FTS5, tanpa layanan luar). Embedding dan server MCP ditunda.

- Alasan: Model apa pun harus bisa mengambil konteks tanpa membaca semuanya, dan tanpa data keluar.
- Bukti: `AGENTS.md`; [INDEX](INDEX.md)
- Status: berlaku

## D-017 Push ke GitHub hanya bila diminta pemilik

Keputusan D-017 (2026-12-09, Pemilik): Commit dibuat lokal; push dilakukan atas perintah. Tag pembekuan ikut di-push atas perintah.

- Alasan: Kebiasaan kerja pemilik.
- Bukti: [LOG](LOG.md)
- Status: berlaku

## D-018 Fokus ke Rust, dokumen pindah ke repo ini

Keputusan D-018 (2026-12-09, Pemilik): Repo `idx` (dokumen lama) dan `vektor-gauss-idx` (produksi) tidak dikerjakan lagi. Semua dokumen v2 kini di `docs/` repo ini. Produksi tetap berjalan sebagai sumber data dan acuan paritas baca-saja.

- Alasan: "Fokus kita ke Rust." Asumsi peran produksi perlu konfirmasi (lihat STATUS butir 5).
- Bukti: [ROADMAP](ROADMAP.md) ketergantungan pada produksi
- Status: berlaku

## D-019 Perekam harian v2 menulis ke skema `v2` di DB produksi lewat role `vg_v2`, dijalankan timer di VPS

Keputusan D-019 (2026-12-09, Pemilik): catatan sinyal forward disimpan di skema `v2` pada database produksi dengan role tulis khusus `vg_v2`, dan perekam (`vg-record`) dijalankan di VPS oleh timer systemd yang terpisah dari Python. Aturan "akses database hanya baca-saja" berubah menjadi: baca-saja untuk semua tabel produksi (`public`, role `vg_ro`); tulis hanya ke skema `v2` (role `vg_v2`, hak `INSERT` dan `SELECT` saja, tanpa hak apa pun di `public`). Kode, jadwal, dan tabel produksi Python tidak diubah. Menjalankan DDL (`sql/v2_schema.sql`) tetap butuh konfirmasi pemilik atas teks finalnya pada saat itu.

- Alasan: forward hanya sah bila sinyal tercatat sebelum harga masuk diketahui (sebelum 08:00 WIB hari berikutnya, [RUST-DESIGN 3.3](spec/RUST-DESIGN.md#33-data)); laptop yang bisa mati tidak menjamin itu. Skema terpisah bersifat aditif dan bisa dibuang (`DROP SCHEMA v2 CASCADE`).
- Role baca perekam: `vg_rec_ro` (opsi pemilik; `vg_ro` tidak diubah), `SELECT` hanya pada `trading_calendar`, `price_bars`, `signal_components`, `broker_levels` dan tabel `v2`, `default_transaction_read_only=on` ([sql/v2_reader_role.sql](../sql/v2_reader_role.sql)).
- Fakta VPS (2026-12-09): Ubuntu 24.04, x86_64, 2 CPU, RAM 3,6 GB (2,3 GB tersedia), disk 9,6 GB bebas (84% terpakai), tanpa `rustc` (biner dibangun di laptop, target musl karena glibc VPS 2.39 lebih lama dari laptop), Postgres 16.15, `pg_hba`: soket lokal `peer`, TCP 127.0.0.1 `scram-sha-256` (perekam memakai TCP loopback dengan sandi di berkas `0600`). EOD Python berjalan 18:45 dengan percobaan ulang tiap 10 menit pukul 19:00 sampai 22:59 dan 00:00 sampai 06:59; penanda selesai: baris `run_log` fase `edge_inference` berstatus `ok` untuk tanggal sesi.
- Batas jaminan: pemicu dan hak akses melindungi dari kesalahan perekam dan penulisan ulang tak sengaja, bukan dari pemilik server (superuser bisa mengubah apa pun).
- Bukti: [ROADMAP](ROADMAP.md) tahap 4; `sql/v2_schema.sql`.
- Status: berlaku; DDL dijalankan 2026-12-09 23:5x WIB (hash `sql/v2_schema.sql` `309b159b...`), diverifikasi di LOG.

## D-020 Evaluasi forward dibaca dari ekspor, hasil ditahan sampai minimum, D.5 diturunkan bukan disimpan

Keputusan D-020 (2026-12-10, dikerjakan sebagai bagian tahap 4.6): (1) `vg-record eval` membaca ekspor TSV baca-saja (`sql/forward_export.sql`), karena laptop tidak punya koneksi DB langsung. (2) Ukuran evaluasi sama dengan `final_test` beku; tes memastikan konstantanya sama dan `parity/eval_vs_final_test.sh` memastikan tabelnya identik pada 2023-2024. (3) Pada baris forward `eval` menolak berjalan tanpa baris `Disetujui pemilik:` di [FORWARD-QUESTIONS-1](registry/FORWARD-QUESTIONS-1.md) dan menahan seluruh angka return sampai B >= 300 sinyal dan >= 60 hari (hanya hitungan yang tampil). (4) Siklus hidup setup (D.4 dan D.5) diturunkan saat evaluasi dari snapshot hanya-tambah dan harga, tidak ditulis ke `v2.setup_events`: itu menghindari jalur tulis kedua pada proses malam, dan hasilnya bisa dihitung ulang kapan saja. Tabel `setup_events` dibiarkan ada, kosong. (5) Mode `--explore` hanya memuat data sebelum 2025-01-01 dan menolak rentang yang menyentuhnya.

- Alasan: aturan "daftarkan sebelum melihat" dan "jangan mengintip" lebih kuat bila ditegakkan oleh kode, bukan oleh disiplin; satu jalur tulis lebih sedikit risiko di server produksi.
- Bukti: `crates/vg-record/tests/eval_cli.rs`, `parity/eval_vs_final_test.sh`.
- Status: berlaku; pendaftaran pertanyaan masih menunggu persetujuan pemilik.

## D-021 Lingkungan lokal (sandbox) dan `vg-web` v0: baca-saja, hanya loopback, bukan bukti

Keputusan D-021 (2026-12-10, pemilik meminta proyek bisa jalan lokal sebelum migrasi ke VPS; cakupan dan sumber data dipilih pemilik): (1) database baru `vg_rs_local` di Postgres laptop (database `vg_local` milik pemilik tidak disentuh), tabelnya salinan definisi produksi (`sql/local_tables.sql`), skema `v2` dan role `vg_ro`, `vg_rec_ro`, `vg_v2` dibuat lokal; data dari ekspor `~/vg-data` dan sinkron baca-saja lewat ssh (`sql/local_sync.sql`, transaksi `READ ONLY`, role `vg_ro`). (2) Baris `v2.setup_snapshot` lokal berlabel `forward` oleh pemicu menurut jam laptop; label itu **tidak berlaku** di sana, bukti forward hanya baris yang ditulis perekam di VPS. Setiap halaman memuat spanduk "LOCAL SANDBOX". (3) `vg-web` memakai `tiny_http` sinkron dan HTML ditulis tangan dengan `esc()` (diuji), bukan `axum` (usulan RUST-DESIGN 6.2 yang belum diputuskan) dan bukan `askama` (rencana awal): satu pengguna, nol async, dependensi minimal. (4) Server hanya mau mengikat `127.0.0.1` atau `[::1]`, tanpa autentikasi, hanya membaca lewat `vg_rec_ro`; **tidak boleh dipasang di VPS sebelum ada autentikasi dan proksi**. (5) Halaman `/eval` tidak pernah menampilkan angka return.

- Alasan: pemilik ingin melihat dan menjalankan sistem di laptop; sandbox yang jelas berlabel mencegah baris lokal tercampur dengan bukti.
- Batas: UI Python punya 39 route; v0 hanya `/`, `/stock/{ticker}`, `/eval`, `/health`. Kesamaan dengan Python hanya untuk angka flow yang sudah paritas. Ekspor hanya memuat kolom yang dibutuhkan perekam (belum ada nama emiten, sektor, laporan).
- Bukti: `local/README.md`, `crates/vg-web/`; paritas lokal dengan VPS: md5 seluruh 834 baris sesi 2026-12-09 identik.
- Status: berlaku.

## D-022 Akses ke `vg-web` di VPS: terowongan ssh

**Keputusan pemilik (2026-12-12): pilihan A, terowongan ssh.** Tidak ada yang dipasang. Fakta VPS (dibaca 2026-12-10): Caddy menghadap internet di port 80 dan 443 untuk `vektorgauss.biz.id` dan meneruskan semuanya ke dashboard Python di `127.0.0.1:8787`; dashboard Python punya `auth.py` (login sesi bertanda tangan, Basic auth, pembatas percobaan gagal) dan sedang dalam mode `soft` (situs publik terbuka, halaman privat butuh login). Port 8088 bebas dan Postgres hanya di `127.0.0.1`.

Pilihan:
- **A. Terowongan ssh saja (usulan awal).** `vg-web` jalan di VPS pada `127.0.0.1:8088` sebagai layanan systemd terpisah; pemilik membukanya dengan `ssh -L 8088:127.0.0.1:8088`. Tanpa kode autentikasi baru, tanpa permukaan serangan baru, tidak mengubah Caddy. Kurang: tidak bisa dibuka dari ponsel tanpa ssh.
- **B. Di belakang Caddy dengan `basic_auth` di subdomain atau path terpisah.** HTTPS sudah otomatis; kata sandi di-hash bcrypt di Caddyfile; `fail2ban` sudah ada. Perlu mengubah `/etc/caddy/Caddyfile` (di luar lingkup `vg_v2`) dan pembatas percobaan gagal di Caddy tidak ada bawaan.
- **C. Autentikasi di dalam `vg-web` (port dari `auth.py`).** Paling lengkap (sesi, pembatas global) dan paling mahal; baru perlu bila ada lebih dari satu pengguna.

Syarat sebelum `vg-web` boleh jalan di VPS, apa pun pilihannya:
1. Query daftar broker memakai `broker_levels.broker_name` bila tabel lokal `local_broker_names` tidak ada (sekarang `/stock` bergantung pada tabel lokal itu).
2. Spanduk "LOCAL SANDBOX" diganti keterangan sumber sesuai database (di VPS baris `forward` memang bukti).
3. Biner musl, unit systemd dengan `User=ubuntu`, `Nice=10`, hanya `vg_rec_ro` (baca-saja), tanpa hak tulis; keluaran log tidak memuat URL database.
4. Pemeriksaan: `ss -ltn` menunjukkan hanya `127.0.0.1:8088`; `/eval` tetap tanpa angka return.

- Rekomendasi: A sekarang, B bila pemilik ingin akses ponsel, C hanya bila perlu banyak pengguna.
- Dikerjakan 2026-12-12 (kode, belum dipasang): server menolak `Host` yang bukan loopback (penangkal DNS rebinding), header CSP, nosniff, no-store, galat database tidak dikirim ke browser; spanduk menurut nama database; nama broker dari `broker_levels` bila tabel lokal tidak ada; `deploy/vg-web-v2.service`; `sql/v2_web_role.sql` (role `vg_web_ro` terpisah, karena `vg_rec_ro` hanya boleh membaca 4 tabel dan halaman membaca 16 ditambah 2 tabel `v2`). Semua 31 halaman dan tab diuji di sandbox dengan role berizin persis itu.
- Tidak ada layar login: kunci ssh adalah autentikasinya. Memasang di belakang proksi publik memerlukan keputusan baru.
- Dipasang 2026-12-12: role `vg_web_ro` (SELECT saja, 18 tabel), biner musl di `~/vg-web/`, layanan `vg-web-v2` mendengar hanya di `127.0.0.1:8088`, tidak terjangkau dari internet. Server melarang `ssh -L` (`AllowTcpForwarding remote`, `01-vg-forwarding.conf`, tidak diubah), maka `local/vg-tunnel` memakai `socat` + `ssh ... nc` lewat login biasa. Kueri nama broker yang memindai 30 hari butuh 6 detik di server (halaman saham 16-27 detik); diganti 5 sesi terakhir lewat kalender (0,16 detik; halaman 1,8 detik).
- Status: berlaku.

## D-023 Peta halaman v2: delapan halaman

Keputusan D-023 (2026-12-10, Pemilik: "setuju D-023"). Pemeriksaan situs produksi (2026-12-10) menemukan halaman yang tumpang tindih (`/today` identik dengan `/market`; beranda mengulang enam halaman lain; `/screener`, `/ranking`, `/movers` memuat tabel yang sama; tiga halaman bukti untuk pola yang sama). Delapan halaman (Today, Setups, Stock, Screener, Market, Brokers, Evidence, System), halaman per-saham jadi tab di `/stock`, Business groups, Seasonality dan Running trade dilebur atau ditunda (pilihan pemilik 2026-12-10), rute lama beralih 301. Putaran pertama: sistem tampilan bersama, `/`, `/stock`, `/eval`, `/system`, `/setups` di data lokal.

- Alasan: satu tempat untuk satu pertanyaan; layar tidak dipenuhi paragraf penjelasan; PRD sudah menyebut `/setups` dan `/system`.
- Bukti: [PAGES-PLAN](spec/PAGES-PLAN.md).
- Status: berlaku (disetujui pemilik 2026-12-10). Tidak mencakup posisi di VPS dan autentikasi (D-022, masih usulan) maupun jadwal Screener, Market, Brokers (butuh ekspor data tambahan).
