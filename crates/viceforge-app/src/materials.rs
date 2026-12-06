use crate::catalog::Catalog;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};
use viceforge_formats::{
    model::{Drawable, Stores},
    texture, DecodedImage,
};
use vicerpf_core::{
    exe::Exe,
    hash,
    rpf::{Archive, Entry},
};

/// Owned by a game session and accessed only by preview workers.
#[derive(Default)]
pub struct Materials {
    stores: Option<Arc<Stores>>,
    packs: HashMap<PathBuf, HashMap<u64, Arc<DecodedImage>>>,
    cached_bytes: usize,
}

impl Materials {
    pub fn resolve(
        &mut self,
        game: &Path,
        exe: &Exe,
        archive: &Archive,
        model: &Entry,
        drawables: &[Drawable],
        catalog: Option<&Catalog>,
    ) -> HashMap<u64, Arc<DecodedImage>> {
        let hashes: HashSet<_> = drawables
            .iter()
            .flat_map(|d| {
                d.geometries.iter().filter_map(|g| {
                    g.uvs.as_ref()?;
                    d.diffuse.get(g.shader).copied().flatten()
                })
            })
            .collect();
        if hashes.is_empty() {
            return HashMap::new();
        }
        let pack = pack_dir(game, &archive.path);
        let mut found = HashMap::new();

        // 1) A model's own dictionary takes priority over identically named diffuse maps in other packs.
        for entry in archive.entries.iter().filter(|e| e.name == model.name) {
            if entry.offset != model.offset {
                resolve_entry(exe, archive, entry, &hashes, &mut found);
            }
        }
        // 2) Sibling texture dictionaries in the same RPF archive (e.g. `banshee_hi.zdr` -> `banshee.ztd`,
        //    weapon/prop/ped shared `.ztd` inside the same sub-archive).
        if found.len() < hashes.len() {
            let mut scanned = 0usize;
            for entry in &archive.entries {
                if entry.offset == model.offset || entry.name == model.name {
                    continue;
                }
                let is_tex_dict = entry
                    .ty
                    .and_then(|t| exe.ext(t))
                    .is_some_and(|e| e.eq_ignore_ascii_case("ztd") || e.eq_ignore_ascii_case("ttpf"));
                if is_tex_dict {
                    resolve_entry(exe, archive, entry, &hashes, &mut found);
                    scanned += 1;
                    if found.len() == hashes.len() || scanned >= 48 {
                        break;
                    }
                }
            }
        }
        let stores = catalog.map(|cat| &cat.stores).unwrap_or_else(|| {
            self.stores
                .get_or_insert_with(|| Arc::new(Stores::open(game)))
        });
        let mut by_pack = Vec::new();
        for &hash in &hashes {
            if found.contains_key(&hash) {
                continue;
            }
            if let Some(texture) = self
                .packs
                .get(pack)
                .and_then(|textures| textures.get(&hash))
            {
                found.insert(hash, texture.clone());
            } else if let Ok(Some(texture)) = stores.image_preferred(hash, Some(pack)) {
                let texture = Arc::new(texture);
                by_pack.push((hash, texture.clone()));
                found.insert(hash, texture);
            }
        }
        for (hash, texture) in by_pack {
            const BUDGET: usize = 128 * 1024 * 1024;
            if texture.rgba.len() > BUDGET {
                continue;
            }
            if self.cached_bytes + texture.rgba.len() > BUDGET {
                self.packs.clear();
                self.cached_bytes = 0;
            }
            self.cached_bytes += texture.rgba.len();
            self.packs
                .entry(pack.into())
                .or_default()
                .insert(hash, texture);
        }

        if found.len() < hashes.len() {
            if let Some(catalog) = catalog {
                let shared_dicts = [
                    "vehshare",
                    "vehshare_truck",
                    "vehshare_army",
                    "vehshare_boat",
                    "vehshare_plane",
                    "vehshare_heli",
                    "pedshare",
                    "weapons",
                    "weapon_shared",
                ];
                let mut candidates: Vec<_> = std::iter::once(model.name)
                    .chain(hashes.iter().copied())
                    .chain(shared_dicts.into_iter().map(hash::name64))
                    .flat_map(|h| catalog.dictionaries(h))
                    .collect();
                candidates.sort_by_key(|(source, i)| {
                    (
                        source.path != archive.path,
                        !source.path.starts_with(pack),
                        source.base != archive.base,
                        *i,
                    )
                });
                for (source, i) in candidates {
                    resolve_entry(exe, &source, &source.entries[i], &hashes, &mut found);
                    if found.len() == hashes.len() {
                        break;
                    }
                }
            }
        }
        found
    }
}

fn pack_dir<'a>(game: &'a Path, asset: &'a Path) -> &'a Path {
    let path = asset.ancestors().find(|p| {
        p.parent().is_some_and(|parent| {
            parent
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("pack"))
                && parent.parent() == Some(game)
        })
    });
    path.unwrap_or(game)
}

fn resolve_entry(
    exe: &Exe,
    archive: &Archive,
    entry: &Entry,
    hashes: &HashSet<u64>,
    found: &mut HashMap<u64, Arc<DecodedImage>>,
) {
    if entry.size > 64 * 1024 * 1024 {
        return;
    }
    let Ok(bytes) = archive.read(exe, entry) else {
        return;
    };
    if matches!(bytes.get(..4), Some(b"ETPF" | b"RDS5")) {
        if let Ok(store) = viceforge_formats::bcpack::ttpf::Store::from_bytes(bytes) {
            if let Ok(records) = store.textures() {
                for tex in records.iter().filter(|t| hashes.contains(&t.hash)) {
                    if let std::collections::hash_map::Entry::Vacant(slot) = found.entry(tex.hash) {
                        if let Ok(img) = texture::store_rgba(&store, tex) {
                            slot.insert(Arc::new(img));
                        }
                    }
                }
            }
        }
    } else if entry.virt != 0 {
        if let Ok(dictionary) = texture::dictionary(&bytes, entry.virt as usize) {
            for tex in dictionary {
                let mut matches = Vec::new();
                if let Some(hex) = tex.name.strip_prefix("0x").or_else(|| tex.name.strip_prefix("0X")) {
                    if let Ok(h) = u64::from_str_radix(hex, 16) {
                        if hashes.contains(&h) && !found.contains_key(&h) {
                            matches.push(h);
                        }
                    }
                }
                vicerpf_core::names::variants(&tex.name, |name| {
                    let h = hash::name64(name);
                    if hashes.contains(&h) && !found.contains_key(&h) && !matches.contains(&h) {
                        matches.push(h);
                    }
                });
                if !matches.is_empty() {
                    if let Ok(img) = viceforge_formats::decode_ztd_texture_rgba(&tex, 0) {
                        let img = Arc::new(img);
                        for hash in matches {
                            found.insert(hash, img.clone());
                        }
                    }
                }
            }
        }
    }
}
