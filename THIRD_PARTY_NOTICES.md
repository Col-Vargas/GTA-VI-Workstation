# Third-Party Notices & Attributions

ViceForge Studio combines and builds upon the work of the open-source GTA VI / RAGE 9 reverse-engineering community indexed in [`Ahmet-Dedeler/awesome-gta6-reverse-engineering`](https://github.com/Ahmet-Dedeler/awesome-gta6-reverse-engineering):

1. **vicerpf / vicerpf-core** — Copyright (c) 0x000NULL — MIT License (`https://github.com/0x000NULL/vicerpf`)
   - RPF9 archive TOC decryption (runtime key extraction from user-owned executable), name resolution, archive rebuilding, verification, and format parsers (`texture.rs`, `model.rs`, `psin.rs`, `pso.rs`, `texttable.rs`, `awc.rs`).
2. **bcpack-rs** — Copyright (c) Ahmet Dedeler — MIT OR Apache-2.0 (`https://github.com/Ahmet-Dedeler/bcpack-rs`)
   - Xbox Series BCPack MDU rANS decoder (BC1, BC3, BC4, BC5, BC7) and RDS5 `.ttpf` texture store support.
3. **bink2-decoder (`bink2`)** — Copyright (c) codingkoala — Apache-2.0 (`https://github.com/codingkoala/bink2-decoder`)
   - Clean-room Bink 2 (`.bk2`) video and Bink Audio decoder.
4. **forge9** — Copyright (c) 2026 nineforge0 — MIT License (`https://github.com/nineforge0/forge9`)
   - PSIN binary-XML DOM and SGD5 record layout.
5. **SixNG & Percy6Stars** — Format layout credit for `0DRPz` (`0x7A`) map entity placements and RAGE 9 resource structures (`https://github.com/holdmysocks/SixNG`, `https://github.com/Ahmet-Dedeler/Percy6Stars`).

6. **swf** — Ruffle, MIT OR Apache-2.0. SWF tags, vector records and font outlines. [Ruffle](https://github.com/ruffle-rs/ruffle)
7. **tiny-skia** — BSD-3-Clause. CPU rasterization of vector and font previews. [tiny-skia](https://github.com/linebender/tiny-skia)
8. **Inter, JetBrains Mono, Noto Sans Arabic, Noto Sans CJK** — SIL Open Font License 1.1. The application embeds unmodified Inter, JetBrains Mono and Noto Sans Arabic, plus the ViceForge CJK subsets. The original notices and license texts are in the font directory. [Inter](https://github.com/rsms/inter) [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) [Noto Arabic](https://github.com/notofonts/arabic) [Noto CJK](https://github.com/notofonts/noto-cjk)
9. **ViceViewerVI** — Optional public name dictionary, MIT. The application can import the compressed name list and saves matching identifiers in a local per-installation cache. [ViceViewerVI](https://github.com/rpfexplorer/ViceViewerVI)

10. **bcdec_rs** — MIT. Standard BC2 and BC6H pixel decode. [bcdec_rs](https://github.com/ScanMountGoat/image_dds)
11. **GTA VI Hash Database (NotHGM)** — MIT, community TSV name candidates. The local coverage run used the community tables at commit ea9a3accf57b6d0ca52a8f68f98d449fc2be8635. Only identifiers verified against the user's RPF9 table of contents were added to the per-installation cache. [GTA VI Hash Database](https://github.com/NotHGM/gta6-hash-database)
12. **vice-lens** — Copyright (c) Librett0 — MIT License (`https://github.com/Librett0/vice-lens`).
    - Asset categorization heuristics for Vehicles (`_hi` bodies & tuning parts), Characters/Wardrobe, Animals (`cr*` classes), and Weapons/Items, plus 360° Showroom Viewer workflows (Explode / Take It Apart, Paint Color Tint, Per-Part Visibility, `.zdd` `pgDictionary` lookup, and `Ctrl+K` Global Quick Search).

No copyrighted game files, executables, or cryptographic keys are shipped with this project.
