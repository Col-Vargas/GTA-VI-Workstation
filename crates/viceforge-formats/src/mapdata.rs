//! GTA VI / RAGE 9 Map Data (`.zmap` / 0DRPz), Archetypes (`.ztyp`), and Bounds (`.zbn`) parser.
//!
//! Layout for 0DRPz (0x7A) map placement resources credited to SixNG (`meta7a.rs`) and Percy6Stars (`mapdata.rs`).

use serde::{Deserialize, Serialize};

pub const ENTITY_STRUCT_HASH: u32 = 0xce50_1483;
pub const MAPDATA_STRUCT_HASH: u32 = 0xd359_3fa6;
pub const ARCHETYPE_DEF_HASH: u32 = 0x82d6_fc83;
pub const MLO_ARCHETYPE_HASH: u32 = 0x7410_1a95;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EntityPlacement {
    pub archetype_hash: u32,
    pub pos: [f32; 3],
    pub rot: [f32; 4], // world-space quaternion (x, y, z, w)
    pub scale_xy: f32,
    pub scale_z: f32,
    pub source_map: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ArchetypeInfo {
    pub name_hash: u32,
    pub bb_min: [f32; 3],
    pub bb_max: [f32; 3],
    pub bs_center: [f32; 3],
    pub bs_radius: f32,
    pub lod_dist: f32,
}

#[derive(Clone, Debug, Default)]
pub struct MapPreviewSummary {
    pub is_map_resource: bool,
    pub has_map_root: bool,
    pub block_count: usize,
    pub entities: Vec<EntityPlacement>,
    pub archetypes: Vec<ArchetypeInfo>,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub block_hashes: Vec<(u32, usize)>,
}

#[inline]
fn ru16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
#[inline]
fn ru32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
#[inline]
fn ru64(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes([
        b[o],
        b[o + 1],
        b[o + 2],
        b[o + 3],
        b[o + 4],
        b[o + 5],
        b[o + 6],
        b[o + 7],
    ])
}
#[inline]
fn rf32(b: &[u8], o: usize) -> f32 {
    f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
#[inline]
fn vptr(p: u64) -> Option<usize> {
    ((p >> 28) == 5).then_some((p & 0x0FFF_FFFF) as usize)
}

/// Checks if a resource virtual buffer starts with a `0DRP` / `0DRPz` PSO resource header.
pub fn is_0drp_resource(sys: &[u8]) -> bool {
    sys.len() >= 0x50 && sys.get(0x10..0x14) == Some(b"0DRP")
}

/// Region descriptors identify maps, archetypes and localization resources without loading their payloads.
pub fn region_table_len(header: &[u8]) -> Option<usize> {
    if !is_0drp_resource(header) {
        return None;
    }
    let count = ru16(header, 0x4c) as usize;
    (count <= 4096).then_some(())?;
    vptr(ru64(header, 0x38))?.checked_add(count * 16)
}

pub fn resource_kind(bytes: &[u8]) -> Option<crate::AssetKind> {
    use crate::AssetKind;
    let end = region_table_len(bytes)?;
    let start = vptr(ru64(bytes, 0x38))?;
    let regions = bytes.get(start..end)?;
    let has = |needle| {
        regions
            .chunks_exact(16)
            .any(|record| ru32(record, 0) == needle)
    };
    if has(MAPDATA_STRUCT_HASH) || has(ENTITY_STRUCT_HASH) {
        Some(AssetKind::MapData)
    } else if has(ARCHETYPE_DEF_HASH) || has(MLO_ARCHETYPE_HASH) {
        Some(AssetKind::Archetype)
    } else if has(0xa847_8889) && has(0x0101) {
        Some(AssetKind::TextTable)
    } else {
        Some(AssetKind::MetadataXml)
    }
}

/// Parse a `.zmap` / `.ztyp` (`0DRPz`) resource buffer into entity placements, archetype defs, and bounds.
pub fn parse_map_resource(sys: &[u8], source_name: &str) -> Option<MapPreviewSummary> {
    if !is_0drp_resource(sys) {
        return None;
    }
    let nbl = ru16(sys, 0x4C) as usize;
    let it = vptr(ru64(sys, 0x38))?;
    if nbl > 4096 || it + nbl * 16 > sys.len() {
        return None;
    }

    let mut summary = MapPreviewSummary {
        is_map_resource: true,
        block_count: nbl,
        bounds_min: [f32::INFINITY; 3],
        bounds_max: [f32::NEG_INFINITY; 3],
        ..Default::default()
    };

    for i in 0..nbl {
        let o = it + i * 16;
        let hash = ru32(sys, o);
        let sz = ru32(sys, o + 4) as usize;
        summary.block_hashes.push((hash, sz));

        if hash == MAPDATA_STRUCT_HASH {
            summary.has_map_root = true;
        }

        let Some(base) = vptr(ru64(sys, o + 8)) else {
            continue;
        };
        let end = base.saturating_add(sz).min(sys.len());

        if hash == ENTITY_STRUCT_HASH && sz >= 0x90 {
            let mut cur = base;
            while cur + 0x90 <= end {
                let arch = ru32(sys, cur + 0x44);
                let pos = [
                    rf32(sys, cur + 0x38),
                    rf32(sys, cur + 0x3C),
                    rf32(sys, cur + 0x40),
                ];
                let rot = [
                    -rf32(sys, cur + 0x10),
                    -rf32(sys, cur + 0x14),
                    -rf32(sys, cur + 0x18),
                    rf32(sys, cur + 0x1C),
                ];
                let sxy = rf32(sys, cur + 0x54);
                let sz_s = rf32(sys, cur + 0x58);
                let rot_len2: f32 = rot.iter().map(|v| v * v).sum();
                if pos.iter().all(|v| v.is_finite() && v.abs() < 40_000.0)
                    && rot_len2.is_finite()
                    && rot_len2 > 1e-6
                {
                    for axis in 0..3 {
                        summary.bounds_min[axis] = summary.bounds_min[axis].min(pos[axis]);
                        summary.bounds_max[axis] = summary.bounds_max[axis].max(pos[axis]);
                    }
                    summary.entities.push(EntityPlacement {
                        archetype_hash: arch,
                        pos,
                        rot,
                        scale_xy: if sxy.is_finite() && sxy > 0.01 && sxy < 100.0 {
                            sxy
                        } else {
                            1.0
                        },
                        scale_z: if sz_s.is_finite() && sz_s > 0.01 && sz_s < 100.0 {
                            sz_s
                        } else {
                            1.0
                        },
                        source_map: source_name.to_string(),
                    });
                }
                cur += 0x90;
            }
        } else if (hash == ARCHETYPE_DEF_HASH || hash == MLO_ARCHETYPE_HASH) && sz >= 0x60 {
            let mut cur = base;
            let stride = 0x60;
            while cur + stride <= end {
                let bb_min = [
                    rf32(sys, cur + 0x10),
                    rf32(sys, cur + 0x14),
                    rf32(sys, cur + 0x18),
                ];
                let bb_max = [
                    rf32(sys, cur + 0x20),
                    rf32(sys, cur + 0x24),
                    rf32(sys, cur + 0x28),
                ];
                let bs_center = [
                    rf32(sys, cur + 0x30),
                    rf32(sys, cur + 0x34),
                    rf32(sys, cur + 0x38),
                ];
                let bs_radius = rf32(sys, cur + 0x3C);
                let lod_dist = rf32(sys, cur + 0x40);
                let name_hash = ru32(sys, cur + 0x44);
                if name_hash != 0
                    && bb_min.iter().all(|v| v.is_finite() && v.abs() < 10_000.0)
                    && bb_max.iter().all(|v| v.is_finite() && v.abs() < 10_000.0)
                    && bs_radius.is_finite()
                    && bs_radius >= 0.0
                    && bs_radius < 10_000.0
                {
                    summary.archetypes.push(ArchetypeInfo {
                        name_hash,
                        bb_min,
                        bb_max,
                        bs_center,
                        bs_radius,
                        lod_dist: if lod_dist.is_finite() { lod_dist } else { 0.0 },
                    });
                }
                cur += stride;
            }
        }
    }

    if !summary.bounds_min[0].is_finite() {
        summary.bounds_min = [0.0; 3];
        summary.bounds_max = [0.0; 3];
    }

    Some(summary)
}
