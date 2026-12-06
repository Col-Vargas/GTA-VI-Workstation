use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::Arc,
};
use viceforge_formats::{mapdata, model::Stores, AssetKind};
use vicerpf_core::{exe::Exe, hash, names::Names, rpf::Archive};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    World,
    Texture,
    Data,
    Media,
}

impl Group {
    pub fn accepts(self, kind: AssetKind) -> bool {
        match self {
            Self::World => matches!(
                kind,
                AssetKind::Model3D
                    | AssetKind::MapData
                    | AssetKind::Archetype
                    | AssetKind::Collision
            ),
            Self::Texture => kind == AssetKind::Texture,
            Self::Data => matches!(
                kind,
                AssetKind::UiAsset
                    | AssetKind::MetadataXml
                    | AssetKind::TextTable
                    | AssetKind::Shader
                    | AssetKind::Script
            ),
            Self::Media => matches!(kind, AssetKind::Audio | AssetKind::Video),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Location(pub usize, pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Archive(Location, AssetKind),
    Texture(usize, usize),
}

#[derive(Clone)]
pub struct Catalog {
    pub archives: Vec<Arc<Archive>>,
    pub stores: Arc<Stores>,
    pub groups: HashMap<Group, Vec<Item>>,
    models: HashMap<u32, Vec<Location>>,
    dictionaries: HashMap<u64, Vec<Location>>,
    pub failures: usize,
}

#[derive(Default, Deserialize, Serialize)]
pub(super) struct ScanCache {
    roots: HashMap<PathBuf, RootCache>,
}

#[derive(Default, Deserialize, Serialize)]
struct RootCache {
    length: u64,
    modified: u64,
    types: HashMap<u64, Vec<u8>>,
}

impl ScanCache {
    fn path(game: &Path) -> Option<PathBuf> {
        Some(crate::name_index::cache_path(game)?.with_extension("catalog-v1.gz"))
    }

    pub(super) fn load(game: &Path) -> Self {
        Self::path(game)
            .and_then(|path| std::fs::File::open(path).ok())
            .and_then(|file| serde_json::from_reader(flate2::read::GzDecoder::new(file)).ok())
            .unwrap_or_default()
    }

    pub(super) fn cached_kind(&self, path: &Path, base: u64, index: usize) -> Option<AssetKind> {
        let types = self.roots.get(path)?.types.get(&base)?;
        FILE_TYPES.get(usize::from(*types.get(index)?)).copied()
    }

    pub(super) fn validate_root(&mut self, path: &Path) {
        let _ = self.root(path);
    }

    fn root(&mut self, path: &Path) -> Option<&mut RootCache> {
        use std::time::UNIX_EPOCH;
        let meta = path.metadata().ok()?;
        let modified = meta
            .modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_nanos()
            .try_into()
            .ok()?;
        let slot = self.roots.entry(path.to_owned()).or_default();
        if (slot.length, slot.modified) != (meta.len(), modified) {
            *slot = RootCache {
                length: meta.len(),
                modified,
                types: HashMap::new(),
            };
        }
        Some(slot)
    }

    fn save(&self, game: &Path) -> std::io::Result<()> {
        let Some(path) = Self::path(game) else {
            return Ok(());
        };
        std::fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut writer = flate2::write::GzEncoder::new(
            std::fs::File::create(&tmp)?,
            flate2::Compression::fast(),
        );
        serde_json::to_writer(&mut writer, self)?;
        writer.finish()?;
        std::fs::rename(tmp, path)
    }
}

const FILE_TYPES: &[AssetKind] = &[
    AssetKind::Unknown,
    AssetKind::Model3D,
    AssetKind::Collision,
    AssetKind::MapData,
    AssetKind::Archetype,
    AssetKind::Texture,
    AssetKind::UiAsset,
    AssetKind::MetadataXml,
    AssetKind::TextTable,
    AssetKind::Shader,
    AssetKind::Script,
    AssetKind::Audio,
    AssetKind::Video,
];

impl Catalog {
    #[cfg(test)]
    pub fn for_test(
        archives: Vec<Arc<Archive>>,
        stores: Arc<Stores>,
        groups: HashMap<Group, Vec<Item>>,
    ) -> Self {
        Self {
            archives,
            stores,
            groups,
            models: HashMap::new(),
            dictionaries: HashMap::new(),
            failures: 0,
        }
    }

    pub fn scan(
        game: &Path,
        exe: &Exe,
        paths: &[PathBuf],
        names: &Names,
        mut publish: impl FnMut(&Catalog),
    ) -> Self {
        let stores = Arc::new(Stores::open(game));
        let mut cat = Self {
            archives: Vec::new(),
            stores,
            groups: HashMap::new(),
            models: HashMap::new(),
            dictionaries: HashMap::new(),
            failures: 0,
        };
        let textures = cat.groups.entry(Group::Texture).or_default();
        textures.extend(
            cat.stores
                .records()
                .map(|(store, slot, _)| Item::Texture(store, slot)),
        );
        publish(&cat);
        let mut sorted_paths = paths.to_vec();
        sorted_paths.sort_by_key(|p| {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            match name.as_str() {
                "data.rpf" => 0,
                "common.rpf" => 1,
                "levels.rpf" => 2,
                "movies.rpf" => 3,
                "audio.rpf" => 4,
                "textures.rpf" => 5,
                _ => 10,
            }
        });
        let mut queue: VecDeque<_> = sorted_paths
            .iter()
            .filter_map(|path| match Archive::open(exe, path) {
                Ok(arc) => Some(arc),
                Err(_) => {
                    cat.failures += 1;
                    None
                }
            })
            .collect();
        let mut cache = ScanCache::load(game);
        for path in paths {
            cache.validate_root(path);
        }
        let mut visited = HashSet::new();
        let mut pending = Vec::new();
        let mut last_publish = std::time::Instant::now();

        while let Some(arc) = queue.pop_front() {
            if !visited.insert((arc.path.clone(), arc.base)) {
                continue;
            }
            if let Some(root) = cache.roots.get_mut(&arc.path) {
                let types = root.types.entry(arc.base).or_default();
                if types.len() != arc.entries.len() {
                    *types = vec![255; arc.entries.len()];
                }
            }
            let archive_id = cat.archives.len();
            for (index, entry) in arc.entries.iter().enumerate() {
                let name = names.get(entry.name).unwrap_or_default();
                if entry.ty == Some(0)
                    || entry.ty.is_none() && entry.virt == 0 && arc.is_archive(entry)
                {
                    let display = if name.is_empty() {
                        format!("{:016x}.rpf", entry.name)
                    } else {
                        name.to_owned()
                    };
                    match arc.nested(exe, entry, &display) {
                        Ok(child) if child.base > arc.base => queue.push_back(child),
                        _ => cat.failures += 1,
                    }
                    continue;
                }

                let ext = entry.ty.and_then(|t| exe.ext(t)).unwrap_or_default();
                let mut kind = AssetKind::from_extension(ext);
                if kind == AssetKind::Unknown {
                    kind = AssetKind::from_name_and_magic(name, None);
                }
                let location = Location(archive_id, index);
                if (kind == AssetKind::Unknown || ext == "zmt") && entry.size > 0 {
                    if let Some(known) = cache.cached_kind(&arc.path, arc.base, index) {
                        if known != AssetKind::Unknown {
                            kind = known;
                        }
                    } else {
                        pending.push((location, kind));
                        continue;
                    }
                }
                cat.add(location, entry, kind, name, ext);
            }
            cat.archives.push(Arc::new(arc));
            if matches!(cat.archives.len(), 4 | 12 | 40)
                || last_publish.elapsed() >= std::time::Duration::from_millis(350)
            {
                publish(&cat);
                last_publish = std::time::Instant::now();
            }
        }
        publish(&cat);

        // Visit payloads in physical file order. Each earlier snapshot already exposes TOC-known assets.
        pending.sort_unstable_by(|(a, _), (b, _)| {
            let from = &cat.archives[a.0];
            let to = &cat.archives[b.0];
            from.path.cmp(&to.path).then_with(|| {
                (from.base + from.entries[a.1].offset).cmp(&(to.base + to.entries[b.1].offset))
            })
        });
        for (i, (location, fallback)) in pending.into_iter().enumerate() {
            let arc = cat.archives[location.0].clone();
            let entry = &arc.entries[location.1];
            let detected = probe(&arc, exe, entry);
            if let Some(types) = cache
                .roots
                .get_mut(&arc.path)
                .and_then(|root| root.types.get_mut(&arc.base))
            {
                types[location.1] =
                    FILE_TYPES.iter().position(|k| *k == detected).unwrap_or(0) as u8;
            }
            let kind = if detected == AssetKind::Unknown {
                fallback
            } else {
                detected
            };
            cat.add(
                location,
                entry,
                kind,
                names.get(entry.name).unwrap_or_default(),
                entry.ty.and_then(|t| exe.ext(t)).unwrap_or_default(),
            );
            if (i + 1) % 40_000 == 0 {
                publish(&cat);
            }
        }
        let _ = cache.save(game);
        cat
    }

    fn add(
        &mut self,
        location: Location,
        entry: &vicerpf_core::rpf::Entry,
        kind: AssetKind,
        name: &str,
        ext: &str,
    ) {
        const GROUPS: [Group; 4] = [Group::World, Group::Texture, Group::Data, Group::Media];
        for group in GROUPS {
            if group.accepts(kind) {
                self.groups
                    .entry(group)
                    .or_default()
                    .push(Item::Archive(location, kind));
            }
        }
        if kind == AssetKind::Model3D && ext != "zvert" {
            let stem = name.rsplit('/').next().unwrap_or(name);
            let stem = stem.rsplit_once('.').map_or(stem, |(stem, _)| stem);
            let aliases = [name, stem]
                .into_iter()
                .filter(|s| !s.is_empty())
                .map(hash::joaat);
            for h in entry.hash32.into_iter().chain(aliases) {
                let hits = self.models.entry(h).or_default();
                if hits.last() != Some(&location) {
                    hits.push(location);
                }
            }
        }
        if kind == AssetKind::Texture {
            self.dictionaries
                .entry(entry.name)
                .or_default()
                .push(location);
        }
    }

    pub fn model(&self, hash: u32, preferred: Option<&Path>) -> Option<Location> {
        let hits = self.models.get(&hash)?;
        if let Some(preferred) = preferred {
            let from_root = hits
                .iter()
                .copied()
                .filter(|location| self.archives[location.0].path == preferred);
            if let Some(hit) = unique_model(from_root, &self.archives) {
                return Some(hit);
            }
        }
        unique_model(hits.iter().copied(), &self.archives)
    }

    pub fn dictionaries(&self, hash: u64) -> impl Iterator<Item = (Arc<Archive>, usize)> + '_ {
        self.dictionaries
            .get(&hash)
            .into_iter()
            .flatten()
            .map(|l| (self.archives[l.0].clone(), l.1))
    }
}

fn unique_model(
    mut matches: impl Iterator<Item = Location>,
    archives: &[Arc<Archive>],
) -> Option<Location> {
    let candidate = matches.next()?;
    let name = archives[candidate.0].entries[candidate.1].name;
    matches
        .all(|m| archives[m.0].entries[m.1].name == name)
        .then_some(candidate)
}

fn probe(arc: &Archive, exe: &Exe, entry: &vicerpf_core::rpf::Entry) -> AssetKind {
    let Ok(prefix) = arc.read_prefix(exe, entry, 0x160) else {
        return AssetKind::Unknown;
    };
    let Some(end) = mapdata::region_table_len(&prefix) else {
        return classify_prefix(&prefix, entry.virt);
    };
    if end <= prefix.len() {
        mapdata::resource_kind(&prefix)
    } else if end <= 256 * 1024 && end as u64 <= entry.virt {
        arc.read_prefix(exe, entry, end)
            .ok()
            .and_then(|bytes| mapdata::resource_kind(&bytes))
    } else {
        None
    }
    .unwrap_or(AssetKind::MetadataXml)
}

fn classify_prefix(bytes: &[u8], virt: u64) -> AssetKind {
    if virt > 0 {
        if viceforge_formats::bounds::has_header(bytes, virt) {
            return AssetKind::Collision;
        }
        if viceforge_formats::script::is_scarlett(bytes, virt as usize) {
            return AssetKind::Script;
        }
    }
    AssetKind::from_name_and_magic("", Some(bytes))
}

/// Stock installations have both root archives and RPFs under individual packs.
pub fn archive_paths(game: &Path) -> Vec<PathBuf> {
    let mut result = Vec::new();
    let mut pending = vec![game.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("rpf"))
            {
                result.push(path);
            } else if kind.is_dir() && (dir != game || entry.file_name() == "pack") {
                pending.push(path);
            }
        }
    }
    result.sort_unstable_by_key(|path| (path.parent() != Some(game), path.clone()));
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{materials::Materials, name_index, state::DEFAULT_GAME_DIR};

    #[test]
    #[ignore = "requires the local GTA VI installation"]
    fn installation_catalog_and_map_material() {
        let game = Path::new(DEFAULT_GAME_DIR);
        let exe = Exe::load(&game.join("game_scarlett_master.exe")).unwrap();
        let names = Names::load(name_index::cache_path(game)).unwrap();
        let paths = archive_paths(game);
        let cat = Catalog::scan(game, &exe, &paths, &names, |_| {});
        for (group, title) in [
            (Group::World, "World"),
            (Group::Texture, "Textures"),
            (Group::Data, "UI & Data"),
            (Group::Media, "Media"),
        ] {
            println!("{title}: {}", cat.groups[&group].len());
            assert!(!cat.groups[&group].is_empty());
        }
        let unique: HashSet<_> = cat
            .archives
            .iter()
            .flat_map(|archive| archive.entries.iter().map(|e| e.name))
            .collect();
        let verified = unique.iter().filter(|&&id| names.get(id).is_some()).count();
        println!(
            "{} archive files, {} TOCs, {} unreadable; {verified}/{} verified names",
            paths.len(),
            cat.archives.len(),
            cat.failures,
            unique.len()
        );
        let image = cat
            .stores
            .records()
            .take(400)
            .find_map(|(store, slot, _)| cat.stores.image_at(store, slot).ok());
        assert!(image.is_some(), "no texture loaded by its catalog position");

        let mut materials = Materials::default();
        for (archive, entry) in cat.groups[&Group::World]
            .iter()
            .filter_map(|&item| {
                let Item::Archive(Location(a, e), AssetKind::MapData) = item else {
                    return None;
                };
                Some((&cat.archives[a], &cat.archives[a].entries[e]))
            })
            .filter(|(_, entry)| entry.size < 1024 * 1024)
            .take(1000)
        {
            let Ok(bytes) = archive.read(&exe, entry) else {
                continue;
            };
            let Some(map) = mapdata::parse_map_resource(&bytes, "test") else {
                continue;
            };
            for placement in map.entities.iter().take(60) {
                let Some(Location(archive_id, entry_id)) =
                    cat.model(placement.archetype_hash, Some(&archive.path))
                else {
                    continue;
                };
                let source = &cat.archives[archive_id];
                let model = &source.entries[entry_id];
                if model.size > 16 * 1024 * 1024 {
                    continue;
                }
                let Ok(bytes) = source.read(&exe, model) else {
                    continue;
                };
                let Ok(drawable) = viceforge_formats::model::drawables(&bytes, model.virt as usize)
                else {
                    continue;
                };
                let textures = materials.resolve(game, &exe, source, model, &drawable, Some(&cat));
                if !textures.is_empty() {
                    let references: HashSet<_> = drawable
                        .iter()
                        .flat_map(|d| d.diffuse.iter().flatten().copied())
                        .collect();
                    assert!(textures.keys().all(|h| references.contains(h)));
                    println!(
                        "Map selection resolved one model with {} referenced diffuse textures",
                        textures.len()
                    );
                    return;
                }
            }
        }
        panic!("no catalog map placement resolved to a textured model");
    }
}
