# ⚡ Windows All-in-One Utility

<p align="center">
  <img src="assets/banner.png" alt="Windows All-in-One Utility Banner" width="100%">
</p>

<h1 align="center">Windows All-in-One Utility</h1>

<p align="center">
  <strong>A fully vibe-coded, Rust-based Windows 10 & 11 desktop toolkit.</strong>
  <br>
  Optimize, customize, debloat, manage, and maintain your Windows experience — all from one beautifully designed application.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Windows">
  <img src="https://img.shields.io/badge/Language-Rust-orange?style=for-the-badge&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/100%25-Vibe%20Coded-ff69b4?style=for-the-badge" alt="100% Vibe Coded">
  <img src="https://img.shields.io/badge/Status-Active%20Development-brightgreen?style=for-the-badge" alt="Development">
  <img src="https://img.shields.io/badge/Open%20Source-Yes-success?style=for-the-badge&logo=github" alt="Open Source">
</p>

<p align="center">
  <a href="#-features">Features</a> •
  <a href="#-screenshots">Screenshots</a> •
  <a href="#-installation">Installation</a> •
  <a href="#-automatic-updates">Auto Updates</a> •
  <a href="#-credits--license">Credits</a>
</p>

---

## 🚀 Overview

**Windows All-in-One Utility** is a fully vibe-coded, open-source desktop application built with **Rust**, designed to bring essential Windows management, optimization, customization, and debloating tools together in one convenient place.

Instead of installing multiple utilities and navigating through countless Windows settings, get everything in one centralized application.

Whether you want to remove unnecessary preinstalled applications, improve system performance, manage Windows components, customize your desktop, or maintain your PC, this project aims to make it easier.

**One application. Multiple possibilities. Complete control over your Windows experience.**

## ✨ Features

The application is designed around multiple feature categories, with more functionality planned through regular updates.

### 🧹 Windows Debloating
- Remove unnecessary preinstalled Windows applications.
- Disable selected unwanted Windows components.
- Manage background applications and services.
- Clean up unnecessary system components.
- Customize debloating options with individual controls.
- Choose exactly what you want to remove or disable.

### ⚡ System Optimization
- Performance optimization tools.
- Startup application management.
- Temporary file cleanup.
- System resource management.
- Windows configuration adjustments.
- Optional optimization presets.

### 🎨 Windows Customization
- Centralized Windows customization options.
- Desktop and interface adjustments.
- System appearance configurations.
- Convenient access to hidden Windows settings.

### 🛠️ System Management
- Essential Windows utilities in one place.
- System information and monitoring tools.
- Quick access to administrative features.
- Simplified Windows maintenance.

### 🔄 Automatic Updates
- Built-in update checking.
- Download new application versions.
- Automatic update installation after download.
- Access to the latest features and improvements.
- Regular releases and bug fixes.

### 🛡️ Safety & Control
- User-controlled debloating operations.
- Clear descriptions of available modifications.
- Optional confirmation before sensitive operations.
- Restore-oriented design where supported.
- No unnecessary background activity.

*Feature availability may vary between releases. Some features are planned and may not yet be implemented.*

---

## 🖥️ Screenshots

<p align="center">
  <strong>Experience the interface</strong>
  <br>
  A preview of the application's desktop interface will be added here.
</p>

<!--
=========================================================
                 SCREENSHOT GALLERY
=========================================================

To enable a screenshot, remove the HTML comment markers
around the corresponding image.

Recommended image dimensions: 1920 x 1080
Recommended folder: assets/screenshots/

-->

<!-- SCREENSHOT 01 - MAIN DASHBOARD -->
<!--
<p align="center">
  <img src="assets/screenshots/dashboard.png"
       alt="Main Dashboard"
       width="90%">
  <br>
  <em>Main Dashboard</em>
</p>
-->

<!-- SCREENSHOT 02 - WINDOWS DEBLOAT -->
<!--
<p align="center">
  <img src="assets/screenshots/debloat.png"
       alt="Windows Debloat Interface"
       width="90%">
  <br>
  <em>Windows Debloating</em>
</p>
-->

<!-- SCREENSHOT 03 - SYSTEM OPTIMIZATION -->
<!--
<p align="center">
  <img src="assets/screenshots/optimization.png"
       alt="System Optimization"
       width="90%">
  <br>
  <em>System Optimization</em>
</p>
-->

<!-- SCREENSHOT 04 - WINDOWS CUSTOMIZATION -->
<!--
<p align="center">
  <img src="assets/screenshots/customization.png"
       alt="Windows Customization"
       width="90%">
  <br>
  <em>Windows Customization</em>
</p>
-->

<!-- SCREENSHOT 05 - APPLICATION MANAGER -->
<!--
<p align="center">
  <img src="assets/screenshots/app-manager.png"
       alt="Application Manager"
       width="90%">
  <br>
  <em>Application Manager</em>
</p>
-->

<!-- SCREENSHOT 06 - SYSTEM INFORMATION -->
<!--
<p align="center">
  <img src="assets/screenshots/system-info.png"
       alt="System Information"
       width="90%">
  <br>
  <em>System Information</em>
</p>
-->

<!-- SCREENSHOT 07 - SETTINGS -->
<!--
<p align="center">
  <img src="assets/screenshots/settings.png"
       alt="Application Settings"
       width="90%">
  <br>
  <em>Application Settings</em>
</p>
-->

<!-- SCREENSHOT 08 - UPDATER -->
<!--
<p align="center">
  <img src="assets/screenshots/updater.png"
       alt="Automatic Updater"
       width="90%">
  <br>
  <em>Automatic Updates</em>
</p>
-->

<!--
=========================================================
             END OF SCREENSHOT GALLERY
=========================================================
-->

---

## 📥 Installation

### Option 1 — Download the Latest Release

1. Visit the project's **GitHub Releases** page.
2. Download the latest Windows installer or executable.
3. Run the downloaded application.
4. Follow the installation instructions if an installer is provided.
5. Launch the application and explore its features.

**Releases:** `https://github.com/rafatahmed210907/desktopsoftware-claude/releases`

### Option 2 — Build from Source

Requirements:

- Windows 10 or Windows 11.
- **Microsoft Edge WebView2 Runtime** (preinstalled on Windows 11 and most updated Windows 10 systems; otherwise install the Evergreen runtime).
- Rust toolchain (stable, `x86_64-pc-windows-msvc`).
- Node.js 20+ and npm (to build the frontend).
- Cargo package manager.
- Git.

Clone the repository:

```bash
git clone https://github.com/rafatahmed210907/desktopsoftware-claude.git
```

Navigate to the project directory:

```bash
cd desktopsoftware-claude
```

Install frontend dependencies and build the UI:

```bash
npm --prefix frontend install
npm --prefix frontend run build
```

Build the application:

```bash
cargo build --release
```

Run the application:

```bash
cargo run --release
```

The compiled executable will generally be located at:

```text
target/release/
```

---

## 🔄 Automatic Updates

Keeping the application up to date should be effortless.

The built-in updater is designed to provide a convenient update experience:

1. Check for available releases.
2. Notify users when a new version is available.
3. Download the update.
4. Verify the downloaded package.
5. Install the downloaded update automatically.
6. Relaunch or restart the application when necessary.

The goal is to keep users on the latest stable version without requiring them to manually download every release.

---

## 🦀 Built With

| Technology | Purpose |
|---|---|
| Rust | Core application and system operations |
| Cargo | Dependency and build management |
| Windows APIs | Windows system integration |
| GitHub Releases | Release distribution |
| GitHub | Source code and collaboration |

---

## 🗺️ Development Roadmap

- [ ] Core desktop application.
- [ ] Modern and responsive user interface.
- [ ] Windows 10 and Windows 11 compatibility.
- [ ] Windows debloating module.
- [ ] System optimization module.
- [ ] Application and startup manager.
- [ ] Windows customization tools.
- [ ] System information dashboard.
- [ ] Built-in automatic updater.
- [ ] Secure update verification.
- [ ] More advanced Windows utilities.
- [ ] Regular feature updates and improvements.

---

## 📜 Credits & License

This project is intended to be open source.

**Original creator / credit:** [phenomenal911](https://github.com/phenomenal911)

All appropriate credits and acknowledgments must be preserved. If this project incorporates code, assets, or ideas from other projects, their original licenses and attribution requirements must also be respected.

**License:** See the repository's `LICENSE` file for licensing and usage permissions.

---

## ⭐ Support the Project

If you find this project useful:

- ⭐ Star the repository.
- 🐛 Report bugs and issues.
- 💡 Suggest new features.
- 📢 Share the project with others.

Every bit of support helps the project grow.

---

<p align="center">
  <strong>100% Vibe Coded with 🦀 Rust</strong>
  <br>
  <sub>One toolkit. Countless possibilities. Better Windows.</sub>
  <br><br>
  <a href="https://github.com/rafatahmed210907/desktopsoftware-claude">GitHub Repository</a>
  &nbsp;•&nbsp;
  <a href="https://github.com/rafatahmed210907/desktopsoftware-claude/issues">Report an Issue</a>
  &nbsp;•&nbsp;
  <a href="https://github.com/phenomenal911">Original Credit</a>
</p>