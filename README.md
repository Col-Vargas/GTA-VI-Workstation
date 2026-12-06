<p align="center">
  <img src="docs/banner.png" alt="Vice Workstation — GTA VI / RAGE 9 Asset Studio & Modding Suite" width="100%" />
</p>

<p align="center">
  <img src="assets/logo.png" alt="Vice Workstation Logo" width="84" />
</p>

<h1 align="center">Vice Workstation</h1>

<p align="center">
  <strong>A fast, pure-Rust Asset Explorer, 3D Showroom Viewer, Audio/Video Player, Localization Patcher &amp; Safe Modding Suite for GTA VI (RAGE 9).</strong>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Language-Rust-orange?style=for-the-badge&logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/Renderer-wgpu%20%2F%20egui-22D3EE?style=for-the-badge" alt="wgpu" />
  <img src="https://img.shields.io/badge/Engine-RAGE%209%20(GTA%20VI)-F43F8E?style=for-the-badge" alt="RAGE 9" />
  <img src="https://img.shields.io/badge/Languages-25%20Locales-A855F7?style=for-the-badge" alt="25 Languages" />
  <img src="https://img.shields.io/badge/Platform-Windows%2064--bit-34D399?style=for-the-badge" alt="Windows" />
  <img src="https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-FACC15?style=for-the-badge" alt="License" />
</p>

---

## Screenshots Gallery (Click to Expand)

<details>
  <summary><strong>1. Interactive 5-Step Tutorial &amp; RPF9 Explorer</strong></summary>
  <br />
  <p><strong>First-Launch Visual Onboarding Tutorial</strong></p>
  <img src="docs/shot_tutorial.png" alt="Vice Workstation — Interactive Tutorial" width="100%" />
  <br /><br />
  <p><strong>RPF9 Archive Explorer &amp; Runtime Name Resolution</strong></p>
  <img src="docs/shot_explorer.png" alt="Vice Workstation — Explorer" width="100%" />
</details>

<details>
  <summary><strong>2. 3D Viewer — 360° Showroom (Vehicles, Characters/Skins, Animals, Weapons &amp; Items)</strong></summary>
  <br />
  <p><strong>Characters / Skins &amp; Outfits (Textured 3D Viewport, Explode, Paint Color, GLB/OBJ Export)</strong></p>
  <img src="docs/shot_3d_character.png" alt="Vice Workstation — 3D Viewer Characters" width="100%" />
  <br /><br />
  <p><strong>Weapons &amp; Items (Textured 3D Viewport &amp; Inspector)</strong></p>
  <img src="docs/shot_3d_weapon.png" alt="Vice Workstation — 3D Viewer Weapons & Items" width="100%" />
</details>

<details>
  <summary><strong>3. Textures &amp; Normal Maps (.ztd / .ttpf / BCPack / Gfx10 Detiling)</strong></summary>
  <br />
  <p><strong>High-Resolution Texture Viewer (RGBA / Channels / Normal RG / Fit &amp; 1:1 / PNG &amp; DDS Export)</strong></p>
  <img src="docs/shot_textures.png" alt="Vice Workstation — Textures" width="100%" />
</details>

<details>
  <summary><strong>4. Audio Studio (Stereo Opus + Live Play Bar) &amp; Bink 2 Video Player</strong></summary>
  <br />
  <p><strong>Categorized Audio Browser (Music &amp; Radio, Ambience, Dialogue, SFX) with Stereo Waveform &amp; Play Bar</strong></p>
  <img src="docs/shot_audio.png" alt="Vice Workstation — Audio Studio" width="100%" />
  <br /><br />
  <p><strong>Real-Time 1.0x Bink 2 (.bk2) Video Player</strong></p>
  <img src="docs/shot_videos.png" alt="Vice Workstation — Bink 2 Video Player" width="100%" />
</details>

<details>
  <summary><strong>5. Languages Patcher (GXT2 / 0DRP) &amp; Safe Modding Workbench</strong></summary>
  <br />
  <p><strong>Multi-Language GXT2 / 0DRP Localization Editor &amp; JSON Export/Import</strong></p>
  <img src="docs/shot_languages.png" alt="Vice Workstation — Languages Patcher" width="100%" />
  <br /><br />
  <p><strong>Non-Destructive Modding Workbench (Separate <code>mods/</code> Repack &amp; Integrity Verify)</strong></p>
  <img src="docs/shot_modding.png" alt="Vice Workstation — Modding Workbench" width="100%" />
</details>

---

## Overview

**Vice Workstation** is a standalone, single-executable desktop studio built from the ground up in **pure Rust** (`eframe/egui` + hardware-accelerated `wgpu`). Designed with a clean **Vice City Neon Night** interface and localized into **25 languages**, it lets researchers and modders inspect RPF9 archives, view 3D vehicles/characters/animals/weapons in 360°, decode textures and audio/video, edit game languages, and build verified non-destructive mods.

> **Zero Copyrighted Assets or Keys:** Vice Workstation ships **no game files, executables, or cryptographic keys**. All RPF9 TOC keys are read locally at runtime from your own `game_scarlett_master.exe`.

---

## Feature Matrix

| Workspace | Capabilities | Export / Modding |
| :--- | :--- | :--- |
| **Explorer** | Full RPF9 & nested `.rpf` browser, runtime key decryption, hash & dictionary name matching, instant live preview | Raw Extract, Stage Replacement |
| **Textures** | `.ztd` (`pgDictionary`) & `.ttpf` (`RDS5`), BCPack (`BC1–BC7`), `BC2`/`BC6H`, Gfx10 4 KiB / 64 KiB detiling, Auto-Fit checkerboard, RGBA / RGB / R / G / B / Alpha / Split Channels / Normal RG, Mipmap selector | Lossless `.PNG`, Native `.DDS`, In-place PNG Replace |
| **3D Viewer** | Auto-categorized **Vehicles** (with tuning parts), **Characters**, **Animals**, **Weapons & Items**, **All 3D**; `wgpu` `Depth32Float`, real diffuse texture resolution, 360° Orbit / Auto-Spin, 6 Camera Presets, **Explode (Take It Apart)**, 7 **Paint Color** presets, per-part visibility | Textured `.GLB`, `.OBJ` |
| **3D & World** | `.zmap` (`0DRPz`) map placements, `.ztyp` archetypes, `.zbn` collision bounds, 2D top-down radar & 3D scene | `.OBJ`, Jump to Model |
| **UI & Data** | Scaleform / SWF visual artwork, vector & font previews, PSIN / PSO / RBF0 XML tree & source, SGD5 shaders, Scarlett script headers | Stage PSO / XML Edits |
| **Languages** | Auto-groups all `GXT2 / 0DRP` text tables by game language, instant hash/text search, inline editing | `.JSON` Export/Import, One-Click Language Patch |
| **Audio** | Auto-categorized **Music & Radio**, **Ambience**, **Dialogue & Speech**, **Sound Effects (SFX)**, **All Audio**; pure-Rust **Stereo/Mono Opus** decoding, live waveform playhead, **Play Bar** (`MM:SS / MM:SS`, Play/Pause/Stop, Volume) | `.WAV` (16-bit PCM) |
| **Videos** | Pure-Rust **Bink 2 (`.bk2`)** real-time 1.0x player with multi-threaded integer BT.601 YUV→RGBA, wall-clock pacing, in-place GPU texture updates & embedded Bink Audio | Frame Step, Play/Pause |
| **Modding** | Non-destructive staging queue, builds repacked `.rpf` archives into a separate `mods/` folder with automatic RPF9 integrity verification | Verified `mods/*.rpf` |

---

## Highlights & Shortcuts

- **`Ctrl + K`** — Global Quick Search across every vehicle, character, animal, weapon, texture, audio track, video, and text table.
- **Interactive 5-Step Tutorial** — Automatically shown once on first launch and accessible anytime from the top bar's gold **Tutorial** button.
- **Bottom-Right Live Gold Status** — Real-time gold status indicator showing catalog scanning, archive name matching, asset loading, and media playback.
- **25 UI Languages** — Built-in translations with embedded Inter, JetBrains Mono, Noto Sans Arabic, and CJK fonts.

---

## Installation

### Option 1 — Windows Setup Wizard (Recommended)
1. Download **`ViceWorkstation-Setup.exe`** from the [Releases](https://github.com/Col-Vargas/GTA-VI-Workstation/releases) page.
2. Run the dark-themed Setup Wizard, choose your install folder, and create Desktop / Start Menu shortcuts.
3. Launch **Vice Workstation** and click **Select GTA VI Game Folder** (the directory containing `game_scarlett_master.exe` and `.rpf` archives).

### Option 2 — Portable Executable
Download **`ViceWorkstation.exe`** from [Releases](https://github.com/Col-Vargas/GTA-VI-Workstation/releases) and run it directly — zero external DLLs or runtimes required.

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
├── docs/                       # Banner and real application screenshots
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
