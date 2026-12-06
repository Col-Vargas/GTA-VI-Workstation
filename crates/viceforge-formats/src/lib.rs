//! ViceForge Formats — Unified GTA VI / RAGE 9 asset decoding and modding engine.

pub mod audio;
pub mod awc;
pub mod bounds;
pub mod mapdata;
pub mod modding;
pub mod model;
pub mod psin;
pub mod pso;
pub mod script;
pub mod shader;
pub mod texttable;
pub mod texture;
pub mod ui_assets;
pub mod ui_flow;
pub mod video;

pub use bcpack;
pub use vicerpf_core;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AssetKind {
    Archive,
    Texture,
    UiAsset,
    Model3D,
    MapData,
    Archetype,
    Collision,
    MetadataXml,
    TextTable,
    Audio,
    Video,
    Shader,
    Script,
    Unknown,
}

impl AssetKind {
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_ascii_lowercase().as_str() {
            "rpf" => Self::Archive,
            "ztd" | "ttpf" | "ytd" | "dds" | "png" | "jpg" | "jpeg" | "gif" => Self::Texture,
            "gfx" | "swf" | "gfxfont" => Self::UiAsset,
            "uiflow" | "rbf" => Self::MetadataXml,
            "zdr" | "zdd" | "zft" | "zvert" | "ydr" | "ydd" | "yft" => Self::Model3D,
            "zmap" | "ymap" => Self::MapData,
            "ztyp" | "ytyp" => Self::Archetype,
            "zbn" | "ybn" | "zbd" | "ynv" | "znv" => Self::Collision,
            "xml" | "meta" | "pso" | "psin" | "zmt" | "ymt" | "dat" | "json" | "txt" | "cfg" => {
                Self::MetadataXml
            }
            "gxt2" | "ztx" | "lang" => Self::TextTable,
            "awc" | "adat" | "rel" => Self::Audio,
            "bk2" | "bik" => Self::Video,
            "sgd5" | "fxc" | "cso" => Self::Shader,
            "zsc" | "ysc" => Self::Script,
            _ => Self::Unknown,
        }
    }

    pub fn from_name_and_magic(name: &str, data: Option<&[u8]>) -> Self {
        if let Some(b) = data {
            if ui_assets::is_movie(b) { return Self::UiAsset; }
            if b.starts_with(b"RBF0") || b.starts_with(b"PSIN") { return Self::MetadataXml; }
            if b.starts_with(b"DDS ") || b.starts_with(b"\x89PNG") { return Self::Texture; }
        }
        if let Some((_, ext)) = name.rsplit_once('.') {
            let by_ext = Self::from_extension(ext);
            if by_ext != Self::Unknown {
                return by_ext;
            }
        }
        if let Some(b) = data {
            if b.starts_with(b"9FPR") {
                return Self::Archive;
            }
            if b.starts_with(b"RDS5") || b.starts_with(b"ETPF") {
                return Self::Texture;
            }
            if b.starts_with(b"ADAT") {
                return Self::Audio;
            }
            if b.starts_with(b"KB2") || b.starts_with(b"BIK") {
                return Self::Video;
            }
            if b.starts_with(b"PSIN") || b.starts_with(b"<?xml") || b.starts_with(b"<") {
                return Self::MetadataXml;
            }
            if texttable::is_table(b) {
                if mapdata::parse_map_resource(b, name)
                    .map_or(false, |m| !m.entities.is_empty() || m.has_map_root)
                {
                    return Self::MapData;
                }
                return Self::TextTable;
            }
            if b.starts_with(b"SGD5") {
                return Self::Shader;
            }
        }
        Self::Unknown
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Archive => "RPF9",
            Self::Texture => "Texture",
            Self::UiAsset => "UI / HUD",
            Self::Model3D => "3D Model",
            Self::MapData => "Map (.zmap)",
            Self::Archetype => "Archetype",
            Self::Collision => "Bounds/Nav",
            Self::MetadataXml => "XML/PSIN",
            Self::TextTable => "Text/GXT",
            Self::Audio => "Audio",
            Self::Video => "Video",
            Self::Shader => "Shader",
            Self::Script => "Script",
            Self::Unknown => "Binary",
        }
    }
}

/// Quick decoded RGBA image ready to upload as an egui texture.
#[derive(Clone, Debug)]
pub struct DecodedImage {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub format_label: String,
    pub mips: u32,
    pub mip_level: u32,
    pub rgba: Vec<u8>,
}

/// Convert a stored mip of a decoded `.ztd` texture into RGBA8.
pub fn decode_ztd_texture_rgba(tex: &texture::Texture, level: u32) -> anyhow::Result<DecodedImage> {
    anyhow::ensure!(level < tex.levels && level < 32, "mip {level} is not present");
    let w = (tex.width >> level).max(1);
    let h = (tex.height >> level).max(1);
    anyhow::ensure!(w <= 8192 && h <= 8192, "texture dimensions outside preview limits");
    let (bytes, width, height) = texture::level(tex, level)?;
    let img = texture::level_pixels(tex.dxgi, width, height, &bytes)?;
    let rgba = if img.grey16 {
        let mut out = Vec::with_capacity((img.width * img.height * 4) as usize);
        for c in img.px.chunks_exact(2) {
            let v = c[1]; // high byte of 16-bit grayscale
            out.extend_from_slice(&[v, v, v, 255]);
        }
        out
    } else {
        img.px
    };
    Ok(DecodedImage {
        name: tex.name.clone(),
        width: img.width,
        height: img.height,
        format_label: format!("DXGI {} (tile {})", tex.dxgi, tex.tile_mode),
        mips: tex.levels,
        mip_level: level,
        rgba,
    })
}

/// Export a `Drawable` list directly to Wavefront OBJ text.
pub fn drawables_to_obj(drawables: &[model::Drawable]) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let _ = writeln!(out, "# Exported by ViceForge Studio (GTA VI / RAGE 9)");
    let mut v_offset = 1usize;
    let mut vt_offset = 1usize;
    for (di, d) in drawables.iter().enumerate() {
        for (gi, g) in d.geometries.iter().enumerate() {
            let _ = writeln!(out, "o drawable_{di}_geom_{gi}");
            for p in &g.positions {
                let _ = writeln!(out, "v {:.6} {:.6} {:.6}", p[0], p[1], p[2]);
            }
            let has_uv = g.uvs.as_ref().map_or(false, |u| u.len() == g.positions.len());
            if let Some(uvs) = &g.uvs {
                if has_uv {
                    for uv in uvs {
                        let _ = writeln!(out, "vt {:.6} {:.6}", uv[0], 1.0 - uv[1]);
                    }
                }
            }
            for tri in g.indices.chunks_exact(3) {
                let (a, b, c) = (
                    tri[0] as usize + v_offset,
                    tri[1] as usize + v_offset,
                    tri[2] as usize + v_offset,
                );
                if has_uv {
                    let (ta, tb, tc) = (
                        tri[0] as usize + vt_offset,
                        tri[1] as usize + vt_offset,
                        tri[2] as usize + vt_offset,
                    );
                    let _ = writeln!(out, "f {a}/{ta} {b}/{tb} {c}/{tc}");
                } else {
                    let _ = writeln!(out, "f {a} {b} {c}");
                }
            }
            v_offset += g.positions.len();
            if has_uv {
                vt_offset += g.positions.len();
            }
        }
    }
    out
}
