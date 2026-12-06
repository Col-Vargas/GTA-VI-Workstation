<p align="center">
  <img src="docs/banner.png" alt="Vice Workstation — GTA VI / RAGE 9 Asset Studio & Modding Suite" width="100%" />
</p>

<h1 align="center">Vice Workstation</h1>

<p align="center">
  <strong>A fast, pure-Rust Asset Explorer, 3D Showroom Viewer, Media Player, Localization Patcher & Safe Modding Suite for GTA VI (RAGE 9).</strong>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Language-Rust-orange?style=for-the-badge&logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/Renderer-wgpu%20%2F%20egui-22D3EE?style=for-the-badge" alt="wgpu" />
  <img src="https://img.shields.io/badge/Engine-RAGE%209%20(GTA%20VI)-F43F8E?style=for-the-badge" alt="RAGE 9" />
  <img src="https://img.shields.io/badge/Platform-Windows%2064--bit-A855F7?style=for-the-badge" alt="Windows" />
  <img src="https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-34D399?style=for-the-badge" alt="License" />
</p>

---

## Overview

**Vice Workstation** is a standalone, single-executable desktop studio built from the ground up in **pure Rust** (`eframe/egui` + hardware-accelerated `wgpu`). Designed with a clean **Vice City Neon Night** interface and localized into **25 languages**, it lets researchers and modders inspect RPF9 archives, view 3D vehicles/characters/weapons in 360°, decode textures and audio/video, edit game languages, and build verified non-destructive mods.

> **Zero Copyrighted Assets or Keys:** Vice Workstation ships **no game files, executables, or cryptographic keys**. All RPF9 TOC keys are read locally at runtime from your own `game_scarlett_master.exe`.

---

## Key Features

### 3D Viewer (360° Interactive Showroom)
- Automatic asset categorization into **Vehicles** (`_hi` bodies + 20 tuning part groups), **Characters & Wardrobe**, **Animals**, **Weapons & Items**, and **All 3D Models**.
- Hardware-accelerated `wgpu` viewport with `Depth32Float`, real diffuse texture resolution (embedded, sibling `.ztd`, shared dictionaries, and loose `.ttpf` stores).
- Smooth 360° mouse orbit / pan / zoom, **Auto 360° Turntable**, 6 camera angle presets (`3/4`, `Front`, `Back`, `Left`, `Right`, `Top`), **Explode (Take It Apart)** slider, 7 Vice City **Paint Color** presets, per-part visibility toggles, and **Textured `.GLB` & `.OBJ` export**.

### Textures (`.ztd` & `.ttpf` / `RDS5`)
- Full Xbox Series **BCPack** (`BC1`, `BC3`, `BC4`, `BC5`, `BC7`), standard `BC2` / `BC6H`, and **Gfx10 4 KiB / 64 KiB detiling**.
- Auto-fit & centered transparency checkerboard preview, crisp `NEAREST` scaling for small UI sprites, automatic **Normal Map** detection, **RGBA / RGB / R / G / B / Alpha / Split Channels / Normal RG** modes, full mipmap selection, and lossless **PNG / DDS** export.

### Audio & Videos (`.awc` Opus & `.bk2` Bink 2)
- **Categorized Audio Browser**: Automatically separates game audio into **Music & Radio**, **Ambience**, **Dialogue & Speech**, **Sound Effects (SFX)**, and **All Audio**.
- Pure-Rust **true Stereo/Mono Opus** decoding (`rusty-opus`) with live waveform playhead, **Play Bar** (`MM:SS / MM:SS`, Play/Pause/Stop, Volume), and **WAV** export.
- **Real-Time 1.0x Bink 2 (`.bk2`) Video Player**: Multi-threaded integer BT.601 YUV→RGBA conversion, wall-clock frame pacing, in-place GPU texture updates, and embedded Bink Audio playback.

### Languages & UI Data
- **Language Patcher**: Groups all `GXT2` / `0DRP` text tables by game language, supports instant search, in-place editing, **JSON export/import**, and one-click staging to the Modding Workbench.
- **UI & Structured Data**: Visual **Scaleform / SWF** artwork, vector & font previews, **PSIN / PSO / RBF0** XML tree & source viewer, **SGD5** shader inspector, and **Scarlett** script headers.
- **Global Quick Search (`Ctrl+K`)**: Jump instantaneously to any vehicle, character, animal, weapon, texture, audio track, video, or text table across the entire catalog.

### Safe Non-Destructive Modding
- Original `.rpf` archives are **never modified**.
- Stage replacements (textures, XML/PSO, language patches, raw files) and repack into a separate `mods/` output directory with automatic RPF9 integrity verification.

### Interactive Onboarding & 25-Language UI
- Built-in **5-Step Visual Tutorial** (auto-opens once on first launch and remains accessible anytime from the top bar).
- Bottom-right **Live Gold Status Indicator** showing background catalog scanning, name matching, asset decoding, and playback state.
- Full interface localization across **25 languages** with embedded Inter, JetBrains Mono, Noto Sans Arabic, and CJK fonts.

---

## Installation

### Option 1 — Windows Setup Wizard (Recommended)
1. Download **`ViceWorkstation-Setup.exe`** from the [Releases](../../releases) page.
2. Run the Setup Wizard, choose your install folder, and create Desktop / Start Menu shortcuts.
3. Launch **Vice Workstation** and click **Select GTA VI Game Folder** (the directory containing `game_scarlett_master.exe` and `.rpf` archives).

### Option 2 — Portable Executable
Download **`ViceWorkstation.exe`** from [Releases](../../releases) and run it directly — no external DLLs or runtimes required.

### Option 3 — Build from Source
Requires Rust (MSVC toolchain on Windows):

```powershell
git clone https://github.com/Col-Vargas/GTA-VI-Workstation.git
cd GTA-VI-Workstation
cargo build --release
```

The compiled executable will be at `target\release\viceforge.exe`.

---

## Workspace Architecture

```text
GTA-VI-Workstation/
├── assets/                     # Application logo (PNG & Windows ICO)
├── docs/                       # Banner and documentation media
├── installer/                  # Windows Setup Wizard (ViceWorkstation-Setup.exe)
└── crates/
    ├── vicerpf-core/           # RPF9 TOC runtime decryption, reading, repacking & verification
    ├── bcpack/                 # Xbox Series BCPack MDU rANS & RDS5/TTPF store decoder
    ├── bink2/                  # Pure-Rust Bink 2 (.bk2) video & audio decoder
    ├── viceforge-formats/      # Unified format decoders (textures, 3D, maps, PSIN/PSO, GXT2, AWC, BK2)
    └── viceforge-app/          # Native GUI (eframe/egui 0.31 + wgpu 24)
```

---

## Acknowledgments & Licenses

This project is dual-licensed under **MIT / Apache-2.0** and builds upon the open-source RAGE 9 reverse-engineering community. See [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) for full attributions (`vicerpf`, `bcpack-rs`, `bink2-decoder`, `forge9`, `vice-lens`, `SixNG`, `Percy6Stars`, `ruffle/swf`, `tiny-skia`, `bcdec_rs`).

---

*This program was developed with AI assistance. / Bu program AI ile geliştirilmiştir.*
