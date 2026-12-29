<div align="center">

<img src="assets/icon.png" alt="RustyTerm Logo" width="92" height="92" />

# RustyTerm

**Klien SSH & SFTP native yang ringan, cepat, dan modern untuk Windows — dibangun dengan Rust & egui (tanpa Electron).**

[![Rust](https://img.shields.io/badge/Rust-Stable-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20(x64)-0078D6?logo=windows&logoColor=white)](https://github.com/gertoy837/RustyTerm/releases/latest)
[![License: Non-Commercial](https://img.shields.io/badge/License-Non--Commercial-F59E0B.svg)](LICENSE)
[![GitHub Release](https://img.shields.io/github/v/release/gertoy837/RustyTerm?include_prereleases&label=Release&color=6366F1)](https://github.com/gertoy837/RustyTerm/releases/latest)
[![Support on Trakteer](https://img.shields.io/badge/Trakteer-Support-be1e2d)](https://trakteer.id/gertoy837/tip)
[![Support on Ko-fi](https://img.shields.io/badge/Ko--fi-Support-ff5e5b?logo=ko-fi&logoColor=white)](https://ko-fi.com/gertoy837)

<br />

![RustyTerm Preview](assets/preview.png)

</div>

---

## Fitur Utama

- **Native & Super Cepat:** Dibangun dengan Rust & `eframe`/`egui` tanpa beban Electron atau WebView, konsumsi RAM sangat hemat (~20–30 MB), dan UI berjalan mulus dengan akselerasi GPU.
- **Split Pane & Multi-Tab:** Susun hingga 4 terminal dalam 1 layar (grid 1–4 pane) sekaligus mendukung beberapa grup Split Pane independen lewat *drag-and-drop* & *live dock preview*.
- **Dual-Pane SFTP Bawaan:** Kelola file lokal Windows dan remote server berdampingan dari satu aplikasi, lengkap dengan transfer non-blocking, progress bar + tombol **Cancel**, serta konfirmasi overwrite.
- **Workspace & Manajemen Host:** Kelompokkan server ke dalam Workspace, urutkan dengan *drag-and-drop*, *multi-select* (marquee / `Ctrl+Click` / `Shift+Click`), duplikasi host, dukungan **SSH Jump Host (ProxyJump)**, **Tailscale SSH / passwordless**, dan pencarian instan.
- **Keamanan Kredensial & Host Key:** Password dan passphrase disimpan aman di **Windows Credential Manager** (`keyring`), memori kredensial di-wipe otomatis (`zeroize`), serta verifikasi fingerprint SHA-256 lengkap dengan halaman **Known Hosts Manager**.
- **7 Tema Bawaan (Dark & Light):** Soft Dark, Midnight, Nord, Dracula, One Dark, Paper Light, dan Warm Light — plus pilihan warna aksen kustom.
- **Pengalaman Terminal Cerdas:** Scrollback 10.000 baris, seleksi teks dengan mouse drag & double-click, font zoom (`Ctrl +` / `-` / `0`), serta smart `Ctrl+C` (copy jika ada teks diseleksi, kirim SIGINT jika kosong) & `Ctrl+V` untuk paste.
- **Local Shell:** Dukungan PowerShell, CMD, dan WSL secara native di Windows via ConPTY (`portable-pty`).

---

## Unduh & Instalasi

Unduh versi rilis terbaru langsung dari halaman **[GitHub Releases](https://github.com/gertoy837/RustyTerm/releases/latest)**:

- **Windows Installer (`.exe`)** — untuk instalasi standar dengan shortcut Start Menu / Desktop.
- **Portable (`.exe`)** — langsung jalankan tanpa instalasi.

**Kebutuhan Sistem:**
- Windows 10 / 11 (64-bit / x64)

---

## Cara Build dari Source (Developer)

### Prasyarat
- **Rust toolchain** (`rustup` / `cargo` stable)
- **Visual Studio Build Tools** (dengan workload *Desktop development with C++* di Windows)

### Langkah Build

1. Clone repositori:
   ```powershell
   git clone https://github.com/gertoy837/RustyTerm.git
   ```
2. Masuk ke direktori proyek:
   ```powershell
   cd RustyTerm
   ```
3. Jalankan langsung atau build binary release:
   ```powershell
   # Menjalankan dalam mode release
   cargo run --release

   # Atau build executable saja (output: target/release/rustyterm.exe)
   cargo build --release
   ```

---

## Tech Stack

| Library / Crate | Peran |
| --- | --- |
| `eframe` / `egui` | Framework GUI native ringan berbasis GPU |
| `tokio` | Shared async runtime untuk seluruh sesi SSH & SFTP |
| `russh` & `russh-sftp` | Implementasi protokol SSH2, ProxyJump, dan SFTP murni Rust |
| `vt100` | Terminal emulator parser (`xterm-256color` & scrollback) |
| `portable-pty` | Local shell Windows via ConPTY (PowerShell / CMD / WSL) |
| `keyring` & `zeroize` | Penyimpanan kredensial Windows Credential Manager & wiping memori |
| `serde` / `toml` | Serialisasi konfigurasi `hosts.toml` dan `settings.toml` |
| `egui-phosphor` | Ikon vektor tajam di seluruh antarmuka |

---

## Shortcut Keyboard Utama

| Shortcut / Aksi | Fungsi |
| --- | --- |
| `Ctrl + C` | **Smart Copy / SIGINT** — copy teks jika ada seleksi, kirim `^C` (SIGINT) jika tidak ada seleksi |
| `Ctrl + V` | Paste teks dari clipboard ke terminal aktif |
| `Ctrl + Shift + C` | Copy paksa teks yang diseleksi |
| `Ctrl + Shift + V` | Paste teks ke terminal aktif |
| `Ctrl + +` / `Ctrl + -` / `Ctrl + 0` | Perbesar, perkecil, atau reset ukuran font terminal |
| Drag Tab / Header Pane | Buat, tukar (*swap*), atau atur tata letak **Split Pane** (1–4 pane) |
| Scroll Mouse di Terminal | Telusuri riwayat output (*scrollback* hingga 10.000 baris) |
| Double-Click di Terminal | Pilih satu kata secara instan |

---

## Dukung Pengembangan

Jika **RustyTerm** membantu alur kerja harian Anda dan ingin mendukung pengembangan fitur-fitur berikutnya, Anda bisa mentraktir kopi melalui tautan berikut:

[![Support on Trakteer](https://img.shields.io/badge/Trakteer-Indonesia-be1e2d?style=for-the-badge)](https://trakteer.id/gertoy837/tip)
[![Support on Ko-fi](https://img.shields.io/badge/Ko--fi-International-ff5e5b?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/gertoy837)

---

## Kontribusi & Lisensi

Menemukan bug, punya ide fitur baru, atau ingin ikut berkontribusi? Silakan buka **[GitHub Issues](https://github.com/gertoy837/RustyTerm/issues)** atau kirim **Pull Request** di repositori [RustyTerm](https://github.com/gertoy837/RustyTerm).

---

<p align="center">
  Non-Commercial License © 2026 Mochammad Mahardika (Kovara Studio)
</p>
