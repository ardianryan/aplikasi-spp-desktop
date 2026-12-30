# Catatan Perubahan (CHANGELOG.md)

Semua perubahan penting pada proyek **Partisipasi Sekolah Desktop Client** didokumentasikan dalam berkas ini.

Format dokumen ini mengacu pada [Keep a Changelog](https://keepachangelog.com/en/1.0.0/) dan proyek ini mematuhi [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [0.3.3] - 2026-12-30

### Keamanan (Security Audit Remediation)
- **Fix Windows Command Injection di `on_sso_login` (`slint_app.rs`):** Memvalidasi ulang `api_url` dengan `normalize_and_validate_api_url` dan mengganti `cmd /C start` / `open` / `xdg-open` menjadi `open::that(&login_url)`.
- **Fix Heartbeat & Startup Ping:** Menambahkan validasi URL, `redirect::Policy::none()`, dan berhenti mengirim `X-API-Key` / token sesi ke `/api/v1/ping`.
- **Fix Deep-Link Login CSRF & Secret Logging:** Menolak tautan otorisasi ulang jika sesi sudah aktif (`is_logged_in`), menyertakan `api_key`, dan menghapus query parameter sebelum mencetak log IPC single-instance.
- **Pengikatan PIN Offline ke `user_id` (`commands.rs`, `sync.rs`):** Menyimpan `cashier_offline_pin_user_id` (dilindungi di `PROTECTED_LOCAL_SETTINGS_KEYS`) dan memfilter token `offline_pin_*` agar tidak dikirim sebagai Bearer token ke server.
- **Hardening File Lokal & CI Signing (`db.rs`, `reports.rs`, `release.yml`):** Pembuatan `.cipher_seed` atomik `0600` di Unix, izin `0600` + validasi tanggal pada export `.xlsx`, serta perbaikan `if:` scoping, cek `$LASTEXITCODE`, dan cleanup PFX `try..finally` di `release.yml`.
- **Pembaruan Patch `serde_json`:** Menutup `RUSTSEC-2026-0649`, `0650`, dan `0659` (`>= 1.0.157`).

---

## [0.3.2] - 2026-12-23

### Ditambahkan (Added) — Laporan Komprehensif Desktop
- **Modul Laporan Baru (`src-tauri/src/reports.rs`):** Pemisahan logika laporan dengan dukungan rentang tanggal (`Hari Ini`, `Kemarin`, `Bulan Ini`, `Kustom`), filter jenis tagihan (`Semua`, `Bulanan (SPP)`, `Bebas`), dan agregasi per kasir, transaksi harian, pos bayar, serta kelas.
- **Export Excel Native (`.xlsx`):** Menggunakan `rust_xlsxwriter` murni Rust (3 worksheet: *Ringkasan & Kasir*, *Rincian Transaksi*, *Per Pos & Kelas*), disimpan otomatis ke folder `Downloads`.
- **Cetak / Simpan PDF:** Menghasilkan laporan A4 ber-kop sekolah (`html_escape` penuh, izin file `0600` di folder privat `0700`) dan membukanya ke dialog cetak / Save-as-PDF sistem.
- **UI Laporan Baru (`reports_view.slint`):** Filter periode & jenis tagihan, kartu ringkasan Total / Bulanan / Bebas / Metode, dan 3 sub-tab komprehensif.
- **Bundel Migrasi `034`:** Menambahkan `034_fix_relief_paid_status_to_lunas.sql` selaras dengan `partisipasi-web` `v1.4.3`.

---

## [0.3.1] - 2026-12-22

### Keamanan (Security Audit)
- **Penegakan HTTPS & Validasi URL Terpusat (`sync.rs`, `slint_app.rs`):** Menambahkan `normalize_and_validate_api_url` pada seluruh handler URL (`save_server_url`, `save_sync_settings`, `test_sync_connection`, `test_wizard_connection`, `finish_wizard`, dan fungsi sync). Menolak protokol `http://` ke host non-loopback, kredensial tersemat (`user:pass@`), query string, serta menonaktifkan HTTP redirect otomatis (`redirect::Policy::none()`) agar token/`X-API-Key` tidak pernah bocor.
- **Perbaikan Kebocoran Kredensial Uji Sambungan:** `on_test_sync_connection` tidak lagi mengirim `X-API-Key`/`Bearer` token ke URL yang belum diverifikasi saat menguji `/api/v1/ping`.
- **Hardening File Kuitansi Cetak:** Menambahkan izin eksplisit `0600` pada file HTML kuitansi sementara di macOS/Linux serta encoding spasi `%20` untuk argumen `file:///` pada Microsoft Edge di Windows.

### Diperbaiki (Fixed) & UI/UX
- **Perbaikan Endpoint Uji Koneksi Setup Wizard:** Mengganti endpoint yang tidak ada (`/api/v1/sync/status`, selalu 404) menjadi `/api/v1/ping` yang menampilkan nama sekolah dari server.
- **Perbaikan Query SQL Uji Sambungan:** Menghapus query `UNION ... ORDER BY expires_at` yang gagal di SQLite pada `on_test_sync_connection`.
- **Penyempurnaan UI/UX Setup Wizard (`wizard_view.slint`):** Menambahkan label tahapan (`1. Ringkasan`, `2. Server Sekolah`, `3. Konfirmasi`), memperbaiki posisi placeholder input URL, menambahkan indikator fokus & petunjuk format domain, validasi sebelum lanjut ke langkah 3, wrapping teks pesan error, dan binding versi dinamis (`app-version`).

---

## [0.3.0] - 2026-12-22

### Diubah (Changed) — Migrasi 100% Slint Native Rust
- **Menghapus Tauri & React WebView Sepenuhnya:** Menghapus `src/`, `package.json`, `vite.config.ts`, `tsconfig*.json`, `tauri.conf.json`, `capabilities/`, dan dependensi `tauri` / `tauri-plugin-*` dari `Cargo.toml`. Aplikasi kini dibangun sebagai biner **Slint Native Rust murni** dari `src-tauri/src/main.rs`.
- **Pembersihan `commands.rs` & `db.rs`:** Menyimpan hanya fungsi inti standalone (`perform_sync`, `perform_full_sync`, `verify_offline_pin_conn`, dll.) tanpa wrapper IPC Tauri.
- **Pemeriksa Pembaruan GitHub Releases API:** Memperbarui `check_updates_background` di `slint_app.rs` agar menggunakan endpoint resmi `api.github.com/repos/ardianryan/aplikasi-spp-desktop/releases/latest`, menyelaraskan versi dinamis (`env!("CARGO_PKG_VERSION")`), dan menambahkan tombol **Buka Unduhan** di dialog Tentang.

### Ditambahkan (Added) — EULA & Standar Packaging Windows/macOS
- **EULA Standar (`EULA.txt`):** Menambahkan perjanjian lisensi pengguna akhir dalam bahasa Indonesia (hak cipta, batasan lisensi, keamanan data SQLCipher/UU PDP, dan disclaimer).
- **Installer Windows NSIS (`installer/windows/installer.nsi`):** Menampilkan halaman persetujuan **EULA**, mendaftarkan shortcut, uninstaller, protokol `partisipasi-sekolah://`, dan metadata publisher resmi (`PMTI SMAN 1 GEDEG`).
- **Metadata PE Windows (`winresource`):** Menyematkan `ProductName`, `CompanyName`, `FileDescription`, `LegalCopyright`, dan `icon.ico` langsung ke executable Windows melalui `build.rs`.
- **GitHub Actions CI/CD Baru (`.github/workflows/release.yml`):** Membangun `.dmg` (macOS arm64) dan NSIS `-setup.exe` (Windows x64) langsung dari biner Slint murni, dilengkapi dukungan opsional *Authenticode code signing* via secrets `WINDOWS_CERT_PFX_BASE64` & `WINDOWS_CERT_PASSWORD`.

---

## [0.2.4] - 2026-12-22

### Keamanan & Dependensi (Security & Dependencies)
- **Perbaikan Advisory npm:** Menjalankan `npm audit fix` untuk menutup kerentanan moderate `semver` (`GHSA-rfgr-cjwv-66j6`, ReDoS).
- **Penyelarasan Tauri JS & Core:** Memperbarui `@tauri-apps/api`, `@tauri-apps/cli`, `@tauri-apps/plugin-opener`, dan `@tauri-apps/plugin-updater` agar selaras dengan runtime Tauri `2.13.x`.

### Dirapikan (Changed)
- **Pembersihan Warning Rust:** Menghapus variabel `nama` dan `role` yang tidak terpakai pada `process_deep_link_url` di `src-tauri/src/slint_app.rs` serta menandai parameter `_nama` / `_role` di `src-tauri/src/commands.rs::save_session` (0 warning compiler).
- **Sinkronisasi Komentar Versi:** Memperbarui komentar versi pada `src-tauri/src/bin/partisipasi.rs` menjadi `v0.2.4`.

---

## [0.2.3] - 2026-12-07

### Diperbaiki (Fixed)
- **Perbaikan Cetak Rincian Kuitansi Transaksi Lokal (`payment_details`):** Menghapus kolom `notes` yang tidak ada di skema pada `INSERT INTO payment_details` di `slint_app.rs` serta menambahkan `tx.rollback()` saat gagal agar rincian item pembayaran selalu tersimpan dan tampil pada kuitansi cetak maupun riwayat.
- **Fallback Rincian Kuitansi Lama:** `generate_receipt_html` kini menampilkan baris *fallback* berbasis catatan/total pembayaran apabila suatu transaksi lama belum memiliki baris `payment_details`.

### Diperbarui (Updated)
- **Bundel Migrasi Performa (`033_add_performance_indexes.sql`):** Menyelaraskan `migrations_bundle` dan `migrations.rs` dengan skema indeks performa terbaru dari `partisipasi-web` (`v1.4.1`).

---

## [0.2.2] - 2026-12-03

### Keamanan (Security)
- **Penyimpanan Kunci SQLCipher di OS Keychain / Credential Manager:** `db.rs` kini menyimpan kunci enkripsi `partisipasi.db` di Keychain macOS / Windows Credential Manager menggunakan `keyring` (dengan migrasi otomatis dari `.cipher_seed` lama dan pembersihan cadangan `corrupt_backup_*.db` berlebih).
- **Pengetatan PIN Kasir Offline:** Menghapus pembuatan otomatis PIN bawaan `123456` di Slint, meningkatkan hashing PIN ke **PBKDF2-HMAC-SHA256** (100.000 iterasi), serta menambahkan *lockout* 5 menit setelah 5 kali percobaan salah.
- **Hardening Deep-Link & Sesi:** Menghapus penerimaan `?token=` tanpa verifikasi & default `role=admin` pada Slint `process_deep_link_url`, serta menghapus bypass `offline_` dan `api_url` kosong di `commands.rs::save_session`.
- **Otorisasi IPC & Pengaturan:** Menambahkan `require_active_session` pada command mutasi Tauri (`save_payment`, `save_savings_transaction`, `set_sync_config`, `set_offline_pin`), menyaring `get_school_settings` hanya untuk key branding/publik, mengaktifkan CSP ketat di `tauri.conf.json`, serta memvalidasi skema URL pada `openUrl` dan `set_sync_config`.
- **Allowlist Sinkronisasi & Bearer Token:** `sync.rs` kini membatasi `table_name` pull/push dengan *allowlist* eksplisit, mengirim `Authorization: Bearer <token>` bersama `X-API-Key`, dan `fetch_image_as_base64` hanya mengirim `X-API-Key` ke origin yang sama.
- **Keamanan Cetak Kuitansi & LaunchAgent:** `send_receipt_to_printer` kini menulis HTML ke direktori privat aplikasi (`0700`) dengan nama acak, mengoper path PowerShell Windows lewat variabel lingkungan `$env:PSK_RECEIPT_PATH`, melakukan `html_escape` pada `generate_receipt_html`, serta XML-escape pada plist LaunchAgent.

### Diperbarui (Updated)
- **Pembaruan Dependensi Vendor:** Menjalankan `npm audit fix` (0 kerentanan npm) dan `cargo update` untuk memperbarui paket Rust kompatibel (termasuk `tauri`, `slint`, `openssl-sys`, `reqwest`, `tokio`), serta mengganti `npm install` → `npm ci` di `.github/workflows/release.yml`.

---

## [0.2.1] - 2026-11-05

### Dibuat (Added)
- **Desain Baru Ikon & Identitas Aplikasi Partisipasi Sekolah:** Merilis set ikon resmi berstandar modern berbasis vektor geometris (monogram P beraksen gotong-royong, pilar pendidikan, dan bintang capaian akademik), menggantikan ikon bawaan templat dan mendukung seluruh resolusi platform (macOS ICNS, Windows ICO, dan set PNG 16x16 hingga 512x512).
- **Alur Mandiri Pencetakan Kuitansi (*In-App*):**
  - Dialog pratinjau kuitansi di layar kasir otomatis menutup seketika saat tombol cetak ditekan (*auto-dismiss*), mengembalikan fokus kasir ke transaksi berikutnya tanpa perlu menekan tombol tutup terpisah.
  - Dialog cetak pada Windows dialihkan ke mode jendela mandiri (*App-Mode*) dengan parameter penutupan otomatis pasca-cetak (`window.onafterprint = window.close()`), mencegah terbukanya peramban luar dengan bilah tautan atau deretan tab.
- **Pembersihan Istilah Terlarang:** Menghapus seluruh residu istilah non-standar pada penamaan fungsi perantara (`run_slint_desktop`) demi kepatuhan penuh terhadap pedoman pengembangan proyek.

---

## [0.2.0] - 2026-11-04

### Dibuat (Added)
- **Pembaruan Kerangka Antarmuka Slint UI:** Memigrasikan antarmuka grafis ke Slint UI berbasis Rust, menghasilkan waktu luncur instan, performa rendering tinggi, serta konsumsi memori (*RAM*) yang sangat hemat dibandingkan versi peramban sebelumnya.
- **Paritas 1:1 Pembayaran Kasir POS:** Pemisahan sub-kelompok *Tagihan Bebas* dan *Tagihan Bulanan* per tahun pelajaran, penambahan kolom catatan transaksi kasir, dukungan riwayat angsuran cicilan pos bebas, badge lunas berformat tanggal bayar terakhir (`LUNAS: dd/mm/YYYY`), serta pembakuan format kode transaksi menjadi `TRX-YYYYMMDD-XXXXXX`.
- **Pencatatan Otomatis Jurnal Kas Masuk:** Setiap transaksi pembayaran kasir lokal otomatis mencatat pembukuan kas masuk (`type = 'pemasukan'`) ke tabel `journals` lokal yang otomatis terdorong ke peladen saat proses sinkronisasi.
- **Penyelarasan Format Kuitansi Digital & Fisik:** Menghormati konfigurasi `show_nominal_receipt` dari pengaturan sekolah (menampilkan status lunas bila nominal disembunyikan), penyelarasan format keterangan pos kuitansi, serta penataan ulang lebar daftar dropdown pencarian siswa agar tombol aksi tidak terpotong.
- **Adapter Pencetakan Kuitansi Fisik Langsung:** Integrasi adapter cetak langsung berbasis CUPS (`lpr`) di macOS/Linux dan spooler sistem di Windows. Kuitansi dicetak langsung ke printer kasir USB/LAN tanpa perlu membuka jendela PDF atau peramban web, dengan tata letak 1:1 identik dengan versi web.
- **Fitur Sinkronisasi Penuh (*Full Baseline Sync*):** Penambahan tombol *Sinkronisasi Penuh (Semua Data)* di menu Pengaturan yang mampu menarik dan merekonsiliasi seluruh data acuan dan riwayat transaksi sekolah (~56 MB) dalam tempo ~11 detik melalui transaksi SQLite teroptimasi.
- **Penyegaran Otomatis Layar Kasir POS:** Tampilan kasir otomatis memuat ulang rincian tagihan siswa aktif sesaat setelah sinkronisasi (baik manual maupun otomatis di latar belakang) selesai tanpa perlu pencarian ulang.
- **Urutan Kalender Akademik Sekolah:** Penataan urutan tagihan bulanan berstandar tahun ajaran sekolah dimulai dari bulan Juli hingga Juni.
- **Pencegahan Instans Ganda (*Single Instance Lock*):** Menggunakan Unix Domain Socket IPC lokal untuk memastikan hanya ada satu instans aplikasi yang aktif dan meneruskan fokus saat pengguna membuka aplikasi kembali.
- **Penyelamatan Basis Data Otomatis:** Mengganti penghapusan berkas rusak dengan pembuatan salinan cadangan otomatis berstempel waktu (`.corrupt_backup_{timestamp}.db`).

### Diubah (Changed)
- **Perbaikan Mesin Sinkronisasi Tagihan (`payment_assignments`):** Menghilangkan penguncian status lokal `pending_push` pada `payment_assignments` yang sebelumnya menghalangi pembaruan data tagihan siswa dari peladen web, otomatis memulihkan baris terisolir pada proses *pull*.
- **Penegakan Default Protokol HTTPS:** Seluruh komunikasi jaringan ke peladen pusat (`https://partisipasi.sekolah.sch.id`) kini menggunakan enkripsi TLS/HTTPS secara bawaan guna mencegah risiko penyadapan data keuangan pada jaringan lokal sekolah.
- **Restriksi Hak Akses Push Sync:** Membatasi endpoint `syncPush` di peladen pusat dengan *allowlist* khusus tabel transaksi kasir (`payments`, `payment_details`, `reliefs`, `journals`, `savings`, `savings_transactions`), menolak penimpaan data pengguna atau pengaturan sistem sekolah.
- **Perbaikan Keamanan Rate Limiting OTP:** Reset batas laju pada `exchangeDesktopPairingCode` kini hanya dieksekusi setelah kode otorisasi 6-digit terbukti valid, belum pernah dipakai, dan belum kedaluwarsa.
- **Penyensoran Kredensial Log:** Menyensor token otorisasi pada catatan log konsol deep-link untuk mencegah kebocoran informasi sensitif.
- **Pembersihan Anti-Slop (Bahasa & Komentar Kode):**
  - Menghapus klaim bombastis, pleonasma ("header atas"), dan emoji dekoratif pada tombol web.
  - Menghapus pembatas banner garis dekoratif dan penomoran alur mekanis pada basis kode sumber.
  - Menetapkan identitas resmi tim pengembang: **PMTI SMAN 1 GEDEG**.

---

## [0.1.1] - 2026-09-30

### Dibuat (Added)
- **Arsitektur Autentikasi Endpoint-First (Zero-Config API Key):** Pengguna tidak perlu lagi menyalin dan menempel *API Key* secara manual. Klien desktop cukup mengarahkan alamat web sekolah, lalu masuk via peramban (SSO) atau memasukkan kode OTP 6-digit. *API Key* sekolah langsung disediakan dan disimpan secara otomatis (*auto-provisioning*) ke basis data lokal.
- **Masuk Cepat Kasir via Kode OTP 6-Digit:** Implementasi perintah `login_with_pairing_code` yang menukarkan kode otorisasi 6-digit dari peramban ke server dengan proteksi *single-use token* dan pembatasan percobaan gagal.
- **Dynamic Per-Device Salt untuk PIN Kasir Offline:** Implementasi pengacakan unik per perangkat (`cashier_offline_pin_salt`) untuk hash SHA-256 PIN offline kasir, memberikan ketahanan maksimal terhadap serangan *rainbow table*.
- **Restriksi Hak Akses Berkas Seed Kunci (`chmod 0600`):** Berkas `.cipher_seed` pada sistem operasi macOS/Linux otomatis dikunci dengan izin hanya dapat dibaca dan ditulis oleh pemilik proses (*owner read-write only*).
- **Indikator & Pemantauan Antrean Sinkronisasi Kasir:** Penambahan perintah `get_pending_sync_count` dan lencana dinamis pada bilah atas antarmuka kasir.
- **Sinkronisasi Otomatis saat Jaringan Pulih (*Network Online Listener*):** Penambahan pendengar kejadian jaringan yang secara otomatis memicu sinkronisasi latar belakang saat internet kembali tersambung.
- **Aksesibilitas Keyboard Modal:** Seluruh jendela dialog/modal dapat ditutup dengan tombol keyboard `Escape`.
- **Rincian Riwayat Cicilan Tagihan Bebas:** Menampilkan riwayat pembayaran bertahap (cicilan) pada pos tagihan bebas di tabel kasir desktop.
- **Dukungan Ikon Baki Sistem (*System Tray*) & Mode Latar Belakang:** Menambahkan baki sistem (*tray icon*) dengan menu klik-kanan ("Buka Partisipasi Sekolah", "Sinkronkan Sekarang", dan "Keluar").
- **Tutup-ke-Baki (*Minimize to System Tray*):** Tombol tutup jendela `[X]` otomatis menyembunyikan jendela ke baki sistem tanpa mematikan proses, memastikan mesin sinkronisasi terus berjalan.
- **Autostart saat Komputer Dinyalakan:** Integrasi peluncuran otomatis aplikasi saat kasir berhasil masuk.
- **Pembaruan Otomatis Hening di Latar Belakang (*Silent Auto-Updater*):** Memeriksa rilis baru di GitHub Releases, mengunduh serta memasang berkas instalasi di latar belakang tanpa mengganggu transaksi kasir.
- **Tanda Tangan Keamanan Pembaruan (Minisign Cryptographic Verification):** Menambahkan verifikasi kunci publik Minisign pada `tauri.conf.json`.

### Diubah (Changed)
- **Pembersihan Antarmuka Pengguna (Anti-Slop UI Hygiene):** Menghapus kolom isian *API Key* manual dari antarmuka kasir.
- **Standarisasi Bahasa Indonesia Baku (EYD V):** Penyesuaian peristilahan teknis pada antarmuka kasir dan kuitansi sesuai kaidah bahasa baku formal.

---

## [0.1.0] - 2026-08-05

### Dibuat (Added)
- **Mesin Enkripsi SQLCipher AES-256-CBC:** Mengganti standar driver SQLite polos dengan `bundled-sqlcipher` pada layer Rust (`rusqlite`) untuk melindungi seluruh data transaksi dan identitas siswa saat tersimpan di perangkat lokal.
- **Key Derivation System:** Mekanisme pembentukan kunci enkripsi otomatis berdasarkan *API Key Terminal* yang terdaftar di server admin web.
- **Onboarding Wizard 3 Langkah:** Wizard instalasi pertama kali interaktif dengan visual stepper, pengujian koneksi API server real-time, dan inisialisasi enkripsi basis data.
- **Offline Receipt Asset Downloader (`download_school_assets`):** Fitur pengunduhan logo sekolah dan stempel dari server yang dikonversi langsung menjadi *Base64 Data URL* lokal agar pencetakan kuitansi fisik berfungsi tanpa koneksi internet.
- **Desain UI/UX Berstandar Brand Application:** Pembaruan penuh gaya antarmuka mengikuti token desain resmi Partisipasi Sekolah (Deep Navy `#002b59`, Emerald `#008f5d`, Light Mode `#faf8ff`, dan icon vector SVG clean).
- **Deep Link Browser SSO Protocol:** Integrasi alur masuk pengguna kasir melalui peramban bawaan sistem secara aman.
- **Automated Test Suite (Pest PHP & Cargo Test):** Penambahan unit test Rust in-memory database dan unit & feature test Pest pada backend server.
- **Dokumentasi Keamanan & Kepatuhan Hukum (`SECURITY.md`):** Pembuatan pedoman keamanan teknis serta pemenuhan UU RI No. 27/2022 (UU PDP), UU ITE No. 19/2016, ISO 27001, OWASP DASVS, dan NIST SP 800-111.

---

[0.2.0]: https://github.com/ardianryan/aplikasi-spp-desktop/releases/tag/v0.2.0
[0.1.1]: https://github.com/ardianryan/aplikasi-spp-desktop/releases/tag/v0.1.1
[0.1.0]: https://github.com/ardianryan/aplikasi-spp-desktop/releases/tag/v0.1.0
