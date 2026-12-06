//! Showroom Asset Classifier adapted from Librett0/vice-lens (MIT).
//! Categorizes GTA VI 3D models into Vehicles, Characters/Wardrobe, Animals/Creatures,
//! Weapons & Items, and All Models using our resolved RPF9 catalog & name index.

use crate::catalog::{Catalog, Group, Item, Location};
use std::collections::{BTreeMap, HashMap};
use viceforge_formats::AssetKind;
use vicerpf_core::names::Names;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShowroomCategory {
    Vehicles,
    Characters,
    Animals,
    WeaponsItems,
    AllModels,
}

impl ShowroomCategory {
    pub const ALL: [ShowroomCategory; 5] = [
        ShowroomCategory::Vehicles,
        ShowroomCategory::Characters,
        ShowroomCategory::Animals,
        ShowroomCategory::WeaponsItems,
        ShowroomCategory::AllModels,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Vehicles => "Vehicles",
            Self::Characters => "Characters",
            Self::Animals => "Animals",
            Self::WeaponsItems => "Weapons & Items",
            Self::AllModels => "All 3D",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ShowroomEntry {
    pub name: String,
    pub display: String,
    pub sub_group: String,
    pub hash: u64,
    pub location: Location,
    pub related_parts: Vec<(String, Location)>,
}

/// Vehicle tuning part tokens (from vice-lens/vehicles.rs).
const VEH_PART_TOKENS: &[&str] = &[
    "bonnet", "bumf", "bumr", "spoiler", "skirt", "exhaust", "exh", "roof", "grille", "wing",
    "splitter", "diffuser", "canard", "lights", "towing", "int", "mirror", "scoop", "livery",
    "bullbar",
];

/// Wardrobe body prefixes (from vice-lens/wardrobe.rs).
const PED_BODIES: &[&str] = &[
    "_mr1_", "_fr1_", "_mb1_", "_fb1_", "_mo1_", "_fo1_", "_mk1_", "_mc1_", "_mi1_", "_fc1_",
];

/// Creature class prefixes (from vice-lens/creatures.rs).
const CREATURE_CLASSES: &[(&str, &str)] = &[
    ("crm_", "Mammal"),
    ("crb_", "Bird"),
    ("crr_", "Reptile"),
    ("crf_", "Fish"),
    ("cra_", "Amphibian"),
    ("crc_", "Crustacean"),
    ("cri_", "Insect"),
    ("crs_", "Creature"),
];

fn stem(name: &str) -> &str {
    let leaf = name.rsplit(['/', '\\']).next().unwrap_or(name);
    leaf.split('.').next().unwrap_or(leaf)
}

pub fn classify_showroom(
    catalog: &Catalog,
    names: &Names,
) -> HashMap<ShowroomCategory, Vec<ShowroomEntry>> {
    let mut out: HashMap<ShowroomCategory, Vec<ShowroomEntry>> = HashMap::new();
    for cat in ShowroomCategory::ALL {
        out.insert(cat, Vec::new());
    }

    let Some(world_items) = catalog.groups.get(&Group::World) else {
        return out;
    };

    // Pass 1: collect all named Model3D locations & group vehicle tuning parts
    let mut all_models: Vec<(String, String, u64, Location)> = Vec::new();
    let mut veh_tuning: BTreeMap<String, Vec<(String, Location)>> = BTreeMap::new();
    let mut veh_hi_bases: HashMap<String, (String, u64, Location)> = HashMap::new();

    for &item in world_items {
        let Item::Archive(loc, AssetKind::Model3D) = item else {
            continue;
        };
        let arc = &catalog.archives[loc.0];
        let entry = &arc.entries[loc.1];
        let raw_name = names.get(entry.name).unwrap_or_default();
        let leaf = if raw_name.is_empty() {
            format!("0x{:016X}", entry.name)
        } else {
            stem(raw_name).to_string()
        };
        let lower = leaf.to_ascii_lowercase();
        let arc_lower = arc.label.to_ascii_lowercase();

        // Track vehicle `_hi` bodies and tuning parts
        if !raw_name.is_empty() {
            let base = lower
                .strip_suffix("_hi")
                .or_else(|| lower.strip_suffix("_mid"))
                .unwrap_or(&lower);
            let part_at = VEH_PART_TOKENS
                .iter()
                .filter_map(|tok| base.find(&format!("_{tok}_")))
                .min();
            if let Some(i) = part_at.filter(|&i| i > 0) {
                veh_tuning
                    .entry(base[..i].to_string())
                    .or_default()
                    .push((leaf.clone(), loc));
            } else if lower.ends_with("_hi")
                && !lower.starts_with("rim_")
                && !lower.starts_with("tyre_")
                && (arc_lower.contains("vehicle") || arc_lower.contains("car") || arc_lower.contains("boat"))
            {
                veh_hi_bases
                    .entry(base.to_string())
                    .or_insert_with(|| (leaf.clone(), entry.name, loc));
            }
        }

        all_models.push((leaf, arc_lower, entry.name, loc));
    }

    // Also accept any `_hi` model that has matching vehicle tuning parts (even outside vehicles archive)
    for (leaf, _arc_lower, hash, loc) in &all_models {
        let lower = leaf.to_ascii_lowercase();
        if let Some(base) = lower.strip_suffix("_hi") {
            if veh_tuning.contains_key(base) && !base.starts_with("rim") && !base.starts_with("tyre")
            {
                veh_hi_bases
                    .entry(base.to_string())
                    .or_insert_with(|| (leaf.clone(), *hash, *loc));
            }
        }
    }

    // Build Vehicles list
    let vehicles = out.get_mut(&ShowroomCategory::Vehicles).unwrap();
    for (base, (leaf, hash, loc)) in veh_hi_bases {
        let mut parts = veh_tuning.remove(&base).unwrap_or_default();
        parts.sort_by(|a, b| a.0.cmp(&b.0));
        parts.dedup_by(|a, b| a.0 == b.0);
        let sub = if parts.is_empty() {
            "Vehicle".to_string()
        } else {
            format!("+{}", parts.len())
        };
        vehicles.push(ShowroomEntry {
            name: leaf,
            display: base,
            sub_group: sub,
            hash,
            location: loc,
            related_parts: parts,
        });
    }
    vehicles.sort_by(|a, b| a.display.cmp(&b.display));

    // Classify remaining models into Characters, Animals, Weapons & Items, and AllModels
    for (leaf, arc_lower, hash, loc) in all_models {
        let lower = leaf.to_ascii_lowercase();

        // All Models
        out.get_mut(&ShowroomCategory::AllModels)
            .unwrap()
            .push(ShowroomEntry {
                name: leaf.clone(),
                display: leaf.clone(),
                sub_group: String::new(),
                hash,
                location: loc,
                related_parts: Vec::new(),
            });

        // Skip distant LOD stand-ins for curated showrooms
        if lower.contains("slod") || lower.ends_with("_lod") {
            continue;
        }

        // Animals / Creatures (`crm_`, `crb_`, `crr_`, `crf_`, `cra_`, `crc_`, `cri_`, `crs_`)
        if let Some(&(_, cls_label)) = CREATURE_CLASSES
            .iter()
            .find(|&&(p, _)| lower.starts_with(p))
        {
            out.get_mut(&ShowroomCategory::Animals)
                .unwrap()
                .push(ShowroomEntry {
                    name: leaf.clone(),
                    display: leaf,
                    sub_group: cls_label.to_string(),
                    hash,
                    location: loc,
                    related_parts: Vec::new(),
                });
            continue;
        }

        // Characters & Wardrobe (`cs_`, `player_story`, `hc_`, `ig_`, `a_m_`, `a_f_`, or `_mr1_`/`_fr1_` clothing)
        let is_char = lower.starts_with("cs_")
            || lower.starts_with("player_story")
            || lower.starts_with("hc_")
            || lower.starts_with("head_")
            || lower.starts_with("ig_")
            || lower.starts_with("a_m_")
            || lower.starts_with("a_f_")
            || PED_BODIES.iter().any(|b| lower.contains(b))
            || arc_lower.contains("ped");
        if is_char && !lower.contains("_cull") && !lower.contains("_fp") {
            let sub = if lower.starts_with("player_story") {
                "Main Character"
            } else if lower.starts_with("cs_") {
                "Story / Cutscene"
            } else if lower.starts_with("head_") || lower.starts_with("hc_") {
                "Head / Face"
            } else {
                "Outfit / Ped"
            };
            out.get_mut(&ShowroomCategory::Characters)
                .unwrap()
                .push(ShowroomEntry {
                    name: leaf.clone(),
                    display: leaf,
                    sub_group: sub.to_string(),
                    hash,
                    location: loc,
                    related_parts: Vec::new(),
                });
            continue;
        }

        // Weapons & Items (`w_`, `wpn_`, `prop_`, tools, electronics, furniture, rim/tyre)
        let is_weapon = lower.starts_with("w_")
            || lower.starts_with("wpn_")
            || arc_lower.contains("weapon");
        let is_item = is_weapon
            || lower.starts_with("prop_")
            || lower.starts_with("rim_")
            || lower.starts_with("tyre_")
            || arc_lower.contains("props/tools")
            || arc_lower.contains("props/electronics")
            || arc_lower.contains("props/furniture");
        if is_item {
            let sub = if is_weapon {
                "Weapon"
            } else if lower.starts_with("rim_") || lower.starts_with("tyre_") {
                "Wheel / Tyre"
            } else {
                "Item / Prop"
            };
            out.get_mut(&ShowroomCategory::WeaponsItems)
                .unwrap()
                .push(ShowroomEntry {
                    name: leaf.clone(),
                    display: leaf,
                    sub_group: sub.to_string(),
                    hash,
                    location: loc,
                    related_parts: Vec::new(),
                });
        }
    }

    for cat in [
        ShowroomCategory::Characters,
        ShowroomCategory::Animals,
        ShowroomCategory::WeaponsItems,
    ] {
        if let Some(list) = out.get_mut(&cat) {
            list.sort_by(|a, b| a.display.cmp(&b.display));
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalog::{archive_paths, Catalog},
        materials::Materials,
        name_index,
        state::DEFAULT_GAME_DIR,
        viewport3d::SceneMesh,
    };
    use std::path::Path;
    use viceforge_formats::model;
    use vicerpf_core::exe::Exe;

    #[test]
    #[ignore = "requires the local GTA VI installation"]
    fn showroom_real_game_verification() {
        use std::collections::{HashMap, HashSet, VecDeque};
        use std::sync::Arc;
        use viceforge_formats::model::Stores;
        use vicerpf_core::rpf::Archive;

        let game = Path::new(DEFAULT_GAME_DIR);
        let exe = Exe::load(&game.join("game_scarlett_master.exe")).expect("load exe");
        let names = name_index::initial(game);
        let paths: Vec<_> = archive_paths(game)
            .into_iter()
            .filter(|p| {
                let n = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                !matches!(
                    n.as_str(),
                    "audio.rpf" | "movies.rpf" | "anim.rpf" | "navmeshes.rpf" | "shaders.rpf"
                )
            })
            .collect();

        let mut archives: Vec<Arc<Archive>> = Vec::new();
        let mut world_items: Vec<Item> = Vec::new();
        let mut queue: VecDeque<Archive> = paths
            .iter()
            .filter_map(|p| Archive::open(&exe, p).ok())
            .collect();
        let mut visited = HashSet::new();

        while let Some(arc) = queue.pop_front() {
            if !visited.insert((arc.path.clone(), arc.base)) {
                continue;
            }
            let arc_id = archives.len();
            for (idx, entry) in arc.entries.iter().enumerate() {
                let name = names.get(entry.name).unwrap_or_default();
                if entry.ty == Some(0)
                    || (entry.ty.is_none() && entry.virt == 0 && arc.is_archive(entry))
                {
                    let display = if name.is_empty() {
                        format!("{:016x}.rpf", entry.name)
                    } else {
                        name.to_owned()
                    };
                    if let Ok(child) = arc.nested(&exe, entry, &display) {
                        if child.base > arc.base {
                            queue.push_back(child);
                        }
                    }
                    continue;
                }
                let ext = entry.ty.and_then(|t| exe.ext(t)).unwrap_or_default();
                let mut kind = AssetKind::from_extension(ext);
                if kind == AssetKind::Unknown {
                    kind = AssetKind::from_name_and_magic(name, None);
                }
                if kind == AssetKind::Model3D && ext != "zvert" {
                    world_items.push(Item::Archive(Location(arc_id, idx), kind));
                }
            }
            archives.push(Arc::new(arc));
        }

        let mut groups = HashMap::new();
        groups.insert(Group::World, world_items);
        let cat = Catalog::for_test(archives, Arc::new(Stores::open(game)), groups);

        let showroom = classify_showroom(&cat, &names);
        for category in ShowroomCategory::ALL {
            let list = &showroom[&category];
            println!(
                "[Showroom] {}: {} items (first 5: {:?})",
                category.label(),
                list.len(),
                list.iter()
                    .take(5)
                    .map(|e| (&e.display, &e.sub_group, e.related_parts.len()))
                    .collect::<Vec<_>>()
            );
            assert!(
                !list.is_empty(),
                "Showroom category {:?} should not be empty on real GTA VI files",
                category
            );
        }

        let mut materials = Materials::default();
        let mut verified_categories = 0usize;

        for category in [
            ShowroomCategory::Vehicles,
            ShowroomCategory::Characters,
            ShowroomCategory::Animals,
            ShowroomCategory::WeaponsItems,
        ] {
            let list = &showroom[&category];
            let mut decoded_ok = 0usize;
            let mut textured_ok = 0usize;
            let mut glb_ok = 0usize;

            // Try up to 25 items per category and verify at least 3 decode cleanly end-to-end
            for item in list.iter().take(25) {
                let arc = &cat.archives[item.location.0];
                let entry = &arc.entries[item.location.1];
                let Ok(bytes) = arc.read(&exe, entry) else {
                    continue;
                };
                let Ok(drawables) = model::drawables(&bytes, entry.virt as usize) else {
                    continue;
                };
                if drawables.is_empty() {
                    continue;
                }

                let mesh_norm = SceneMesh::from_drawables_styled(
                    1,
                    &drawables,
                    0.0,
                    [1.0, 1.0, 1.0],
                    &[],
                );
                let mesh_exploded = SceneMesh::from_drawables_styled(
                    2,
                    &drawables,
                    0.7,
                    [1.0, 0.35, 0.68],
                    &[],
                );
                if mesh_norm.vertices.is_empty() || mesh_norm.indices.is_empty() {
                    continue;
                }
                assert_eq!(mesh_norm.vertices.len(), mesh_exploded.vertices.len());
                assert!(mesh_norm.radius > 0.0 && mesh_norm.radius.is_finite());

                let textures =
                    materials.resolve(game, &exe, arc, entry, &drawables, Some(&cat));
                if !textures.is_empty() {
                    textured_ok += 1;
                }

                // Export real GLB for the first decoded asset in each category
                if glb_ok == 0 {
                    let mut tex_fn = |hash: u64| {
                        let img = textures.get(&hash)?;
                        viceforge_formats::bcpack::ttpf::png_rgba(
                            &img.rgba,
                            img.width,
                            img.height,
                        )
                        .ok()
                    };
                    let glb_bytes =
                        model::glb(&item.display, &drawables, &mut tex_fn).expect("glb export");
                    assert!(
                        glb_bytes.starts_with(b"glTF"),
                        "GLB must start with glTF magic"
                    );
                    glb_ok += 1;
                    println!(
                        "  ✓ [{}] {} ({}) -> {} drawables, {} verts, {} tris, {} diffuse tex, GLB={} KB",
                        category.label(),
                        item.display,
                        item.sub_group,
                        drawables.len(),
                        mesh_norm.vertices.len(),
                        mesh_norm.indices.len() / 3,
                        textures.len(),
                        glb_bytes.len() / 1024
                    );
                }

                decoded_ok += 1;
                if decoded_ok >= 5 {
                    break;
                }
            }

            println!(
                "  => {} summary: {decoded_ok} decoded OK, {textured_ok} with real textures, {glb_ok} GLB verified",
                category.label()
            );
            assert!(
                decoded_ok >= 3,
                "Expected at least 3 decoded assets for {:?}, got {decoded_ok}",
                category
            );
            assert!(
                glb_ok >= 1,
                "Expected valid GLB export for {:?}",
                category
            );
            verified_categories += 1;
        }

        assert_eq!(verified_categories, 4);
    }
}
