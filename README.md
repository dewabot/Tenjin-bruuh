<div align="center">

<img src=".github/media/TenjinBanner.png" alt="TENJIN CLIENT Banner" width="680" />

<br />

<img src=".github/media/TenjinIcon.png" alt="TENJIN CLIENT Icon" width="96" />

# TENJIN CLIENT

**By kato nishio**

Minecraft: Java Edition client & launcher featuring **Offline Mode**, **Custom Offline Skins**, **Custom App Logo**, and **Discord Rich Presence** — built on an open-source foundation.

[![Latest Release](https://img.shields.io/github/v/release/dewabot/Tenjin-bruuh?style=for-the-badge&label=Download%20Release)](https://github.com/dewabot/Tenjin-bruuh/releases/latest)
[![All Releases](https://img.shields.io/badge/GitHub-Releases-blue?style=for-the-badge)](https://github.com/dewabot/Tenjin-bruuh/releases)

</div>

---

## Download & Install

Download the latest Windows installer (`.exe`) directly from GitHub Releases:

- **Latest Release:** [https://github.com/dewabot/Tenjin-bruuh/releases/latest](https://github.com/dewabot/Tenjin-bruuh/releases/latest)
- **All Releases:** [https://github.com/dewabot/Tenjin-bruuh/releases](https://github.com/dewabot/Tenjin-bruuh/releases)

> Run `tenjinclient_app_2.16.1_x64-setup.exe` to install TENJIN CLIENT on Windows (x64).

---

## Key Features

- **Offline Mode Without Microsoft Account** — Add and play with offline accounts directly during onboarding or in **Settings → Accounts**.
- **Custom Skins for Offline Accounts** — Change your skin via `.png` upload (or drag & drop), image URL, or fetch any Minecraft player's skin in **Wardrobe**. Skins appear in the launcher's 3D preview and are automatically applied in-game via a generated resource pack.
- **Custom Branding & App Logo** — Features the **TENJIN CLIENT** branding across the taskbar, window, system tray, navbar, and Minecraft window title. Customize the app logo anytime in **Settings → Launcher Settings → App Logo**.
- **Discord Rich Presence** — Integrated with **TENJIN CLIENT** Discord Rich Presence (with support for overriding the Application ID in **Settings → Launcher Settings**).
- **Safe Update Notifier** — Checks for new releases on `dewabot/Tenjin-bruuh` and displays a prompt to open the release page without overwriting your installation automatically.

---

## Building from Source

### Requirements

- **Rust** `1.97` or later ([rustup](https://rustup.rs/))
- **Visual Studio Build Tools** (Desktop development with C++) on Windows
- **cargo-packager** (`cargo install cargo-packager --locked`) to bundle the NSIS installer

### Build & Package

```sh
# Check workspace
cargo check -p tenjinclient_app

# Build binary release
cargo build -p tenjinclient_app --release

# Package Windows NSIS installer
cargo packager --release -p tenjinclient_app --formats nsis
```

---

<div align="center">

**TENJIN CLIENT — By kato nishio**

</div>
