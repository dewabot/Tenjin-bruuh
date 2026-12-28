<div align="center">

<img src=".github/media/TenjinBanner.png" alt="TENJIN CLIENT Banner" width="680" />

<br />

<img src=".github/media/TenjinIcon.png" alt="TENJIN CLIENT Icon" width="96" />

# TENJIN CLIENT

**By kato nishio**

Minecraft: Java Edition client & launcher dengan dukungan **Offline Account**, **Custom Offline Skin**, **Custom App Logo**, dan **Discord Rich Presence** — dibangun di atas base open-source.

[![Latest Release](https://img.shields.io/github/v/release/dewabot/Tenjin-bruuh?style=for-the-badge&label=Download%20Release)](https://github.com/dewabot/Tenjin-bruuh/releases/latest)
[![All Releases](https://img.shields.io/badge/GitHub-Releases-blue?style=for-the-badge)](https://github.com/dewabot/Tenjin-bruuh/releases)

</div>

---

## Download & Install

Unduh installer Windows (`.exe`) langsung dari halaman GitHub Releases:

- **Latest Release:** [https://github.com/dewabot/Tenjin-bruuh/releases/latest](https://github.com/dewabot/Tenjin-bruuh/releases/latest)
- **Semua Rilis:** [https://github.com/dewabot/Tenjin-bruuh/releases](https://github.com/dewabot/Tenjin-bruuh/releases)

> Jalankan `tenjinclient_app_2.16.1_x64-setup.exe` untuk menginstal TENJIN CLIENT di Windows (x64).

---

## Fitur Utama

- **Offline Mode Tanpa Syarat Akun Microsoft** — Tambah dan mainkan akun offline langsung saat onboarding maupun di **Settings → Accounts**.
- **Custom Skin untuk Akun Offline** — Ubah skin lewat file `.png` (upload atau drag & drop), URL gambar, atau salin skin dari username Minecraft di menu **Wardrobe**. Skin tampil di preview 3D launcher dan otomatis diterapkan in-game via resource pack.
- **Custom App Logo & Branding** — Menggunakan logo **TENJIN CLIENT** di taskbar, jendela, system tray, navbar, dan judul window Minecraft. Bisa dikustomisasi kapan saja di **Settings → Launcher Settings → App Logo**.
- **Discord Rich Presence** — Terhubung dengan Discord Rich Presence **TENJIN CLIENT** (dan dapat diganti Application ID-nya di **Settings → Launcher Settings**).
- **Update Notifier Aman** — Mengecek rilis terbaru di `dewabot/Tenjin-bruuh` dan menampilkan pop-up pemberitahuan tanpa menimpa instalasi secara paksa.

---

## Building from Source

### Requirements

- **Rust** `1.97` atau lebih baru ([rustup](https://rustup.rs/))
- **Visual Studio Build Tools** (Desktop development with C++) untuk Windows
- **cargo-packager** (`cargo install cargo-packager --locked`) untuk membuat installer NSIS

### Build & Package

```sh
# Check workspace
cargo check -p oneclient_app

# Build binary release
cargo build -p oneclient_app --release

# Package Windows NSIS installer
cargo packager --release -p oneclient_app --formats nsis
```

---

<div align="center">

**TENJIN CLIENT — By kato nishio**

</div>
