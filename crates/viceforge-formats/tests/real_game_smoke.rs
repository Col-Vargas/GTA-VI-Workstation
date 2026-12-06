//! Integration smoke test against the user's local GTA VI Xbox Series installation (read-only).
//! Automatically skips if the local game folder is not present.

use std::path::Path;
use vicerpf_core::exe::Exe;
use vicerpf_core::rpf::Archive;

#[test]
fn real_gta6_runtime_toc_and_decode() {
    let game_dir = Path::new(r"d:\Games\GTA6\GTA.6.Recomp-InsaneRamZes\Game");
    let exe_path = game_dir.join("game_scarlett_master.exe");
    if !exe_path.exists() {
        eprintln!("Skipping local GTA VI smoke test (game_scarlett_master.exe not found).");
        return;
    }

    let exe = Exe::load(&exe_path)
        .expect("Exe::load should extract cipher tables from game_scarlett_master.exe");

    for rpf_name in ["common.rpf", "data.rpf", "textures.rpf", "levels.rpf"] {
        let p = game_dir.join(rpf_name);
        if !p.exists() {
            continue;
        }
        let arc = Archive::open(&exe, &p)
            .unwrap_or_else(|e| panic!("Archive::open failed for {rpf_name}: {e:#}"));
        println!(
            "[OK] {} -> {} entries, {} columns",
            rpf_name,
            arc.entries.len(),
            arc.columns.len()
        );
        assert!(!arc.entries.is_empty(), "{rpf_name} should have entries");

        // Try reading the first non-archive entry to confirm payload decryption + decompression
        if let Some(first_file) = arc
            .entries
            .iter()
            .find(|e| e.ty != Some(0) && e.size > 0 && e.size < 8 * 1024 * 1024)
        {
            let bytes = arc
                .read(&exe, first_file)
                .unwrap_or_else(|e| panic!("Archive::read failed in {rpf_name}: {e:#}"));
            let prefix = arc.read_prefix(&exe, first_file, 352).unwrap();
            assert_eq!(prefix, bytes[..bytes.len().min(352)]);
            println!(
                "     decrypted sample entry 0x{:016X} -> {} bytes (ty={:?})",
                first_file.name,
                bytes.len(),
                first_file.ty.and_then(|t| exe.ext(t))
            );
        }
    }
}

#[test]
#[ignore = "requires local game assets"]
fn game_ui_artwork_samples() {
    use viceforge_formats::{ui_assets, ui_flow};
    let root = Path::new(r"d:\Games\GTA6\GTA.6.Recomp-InsaneRamZes\Game");
    let exe = Exe::load(&root.join("game_scarlett_master.exe")).unwrap();
    let mut movies = 0;
    let mut visuals = 0;
    let mut flows = 0;
    let mut errors = Vec::new();
    let mut queue: std::collections::VecDeque<_> = ["common.rpf", "data.rpf"]
        .into_iter()
        .map(|file| Archive::open(&exe, &root.join(file)).unwrap())
        .collect();
    let mut archives = 0;
    while let Some(arc) = queue.pop_front() {
        archives += 1;
        if archives > 256 {
            break;
        }
        for entry in &arc.entries {
            if entry.ty == Some(0) || entry.ty.is_none() && arc.is_archive(entry) {
                if let Ok(child) = arc.nested(&exe, entry, "rpf") {
                    queue.push_back(child);
                }
                continue;
            }
            if !(1..=16 * 1024 * 1024).contains(&entry.size) {
                continue;
            }
            let Ok(data) = arc.read(&exe, entry) else {
                continue;
            };
            if ui_assets::is_movie(&data) {
                movies += 1;
                match ui_assets::movie(&data) {
                    Ok(movie) => visuals += movie.images.len(),
                    Err(error) if errors.len() < 5 => errors.push(error.to_string()),
                    _ => {}
                }
            } else if data.starts_with(b"RBF0") {
                match ui_flow::xml(&data) {
                    Ok(_) => flows += 1,
                    Err(error) if errors.len() < 5 => errors.push(error.to_string()),
                    _ => {}
                }
            }
        }
    }
    println!("{archives} archives; {movies} Scaleform movies; {visuals} decoded images or fonts; {flows} RBF0 documents");
    assert!(visuals > 0, "No drawable Scaleform artifacts: {errors:?}");
    assert!(flows > 0, "No RBF0 documents decoded: {errors:?}");
}

#[test]
#[ignore = "requires local game assets"]
fn game_model_material_and_collision_samples() {
    use viceforge_formats::{bounds, model};
    let root = Path::new(r"d:\Games\GTA6\GTA.6.Recomp-InsaneRamZes\Game");
    let exe = Exe::load(&root.join("game_scarlett_master.exe")).unwrap();
    let mut scene =
        std::collections::VecDeque::from([Archive::open(&exe, &root.join("levels.rpf")).unwrap()]);
    let stores = model::Stores::open(root);
    let uncompressed = stores.image(0x003a_b1b4_158c_824d).unwrap().unwrap();
    assert!(uncompressed.format_label.contains("DXGI 28"));
    assert_eq!(
        uncompressed.rgba.len(),
        (uncompressed.width * uncompressed.height * 4) as usize
    );
    let mut covered = std::collections::HashSet::new();
    let mut material = None;
    let mut collision = None;
    let mut depth = 0;
    while let Some(arc) = scene.pop_front() {
        depth += 1;
        if depth > 80 {
            break;
        }
        for entry in &arc.entries {
            if entry.ty == Some(0) || entry.ty.is_none() && arc.is_archive(entry) {
                if scene.len() < 80 {
                    if let Ok(child) = arc.nested(&exe, entry, "scene") {
                        scene.push_back(child);
                    }
                }
                continue;
            }
            if entry.virt == 0 || !(1..=4 * 1024 * 1024).contains(&entry.size) {
                continue;
            }
            let ext = entry.ty.and_then(|t| exe.ext(t));
            if material.is_none() && matches!(ext, Some("zdr" | "zdd" | "zft")) {
                let Ok(bytes) = arc.read(&exe, entry) else {
                    continue;
                };
                if let Ok(drawables) = model::drawables(&bytes, entry.virt as usize) {
                    for d in &drawables {
                        for g in &d.geometries {
                            if g.indices.is_empty() || g.uvs.is_none() {
                                continue;
                            }
                            let Some(hash) = d.diffuse.get(g.shader).copied().flatten() else {
                                continue;
                            };
                            if !covered.insert(hash) {
                                continue;
                            }
                            if let Ok(Some(image)) = stores.image(hash) {
                                material = Some((image.width, image.height));
                                break;
                            }
                        }
                    }
                }
            } else if collision.is_none() && (ext == Some("zbn") || ext.is_none()) {
                let Ok(bytes) = arc.read(&exe, entry) else {
                    continue;
                };
                if bounds::is_bounds(&bytes) {
                    if let Ok(d) = bounds::decode(&bytes, entry.virt as usize) {
                        collision = Some(d.geometries[0].indices.len() / 3);
                    }
                }
            }
            if material.is_some() && collision.is_some() {
                break;
            }
        }
        if material.is_some() && collision.is_some() {
            break;
        }
    }
    println!("Candidate diffuse IDs: {}; decoded texture size: {material:?}; collision triangles: {collision:?}", covered.len());
    assert!(material.is_some(), "no textured model in sampled archives");
    assert!(
        collision.is_some(),
        "no decoded collision in sampled archives"
    );
}

#[test]
#[ignore = "requires local game assets"]
fn game_reported_bc1_channels_and_mips() {
    let root = Path::new(r"d:\Games\GTA6\GTA.6.Recomp-InsaneRamZes\Game");
    let stores = viceforge_formats::model::Stores::open(root);
    let (store, slot, texture) = stores
        .records()
        .find(|&(store, slot, t)| {
            t.hash == 0xAAC1_651C_9A98_FA20
                && stores.record(store, slot).unwrap().0.file_stem().unwrap() == "ttdb_maps_0_7"
        })
        .expect("reported texture");
    assert_eq!((texture.dxgi, texture.mips), (71, 6));
    for level in 0..texture.mips {
        let image = stores.image_mip_at(store, slot, level).unwrap();
        assert_eq!(
            (image.width, image.height, image.mip_level),
            (1024 >> level, 512 >> level, level)
        );
        assert_eq!(image.rgba.len(), (image.width * image.height * 4) as usize);
        if level == 0 {
            // Independent DDS decode of the local store reports these channel ranges.
            assert!(image.rgba.chunks_exact(4).all(|p| p[0] == 0 && p[3] == 255));
            let (g, b) = image.rgba.chunks_exact(4).fold((0u64, 0u64), |(g, b), p| {
                (g + u64::from(p[1]), b + u64::from(p[2]))
            });
            let pixels = u64::from(image.width * image.height);
            assert!((121..=123).contains(&(g / pixels)));
            assert!((125..=127).contains(&(b / pixels)));
        }
    }
    assert!(stores.image_mip_at(store, slot, texture.mips).is_err());
    let level = 2;
    let dds = stores.dds_at(store, slot, level).unwrap();
    assert_eq!(&dds[..4], b"DDS ");
    assert_eq!(u32::from_le_bytes(dds[128..132].try_into().unwrap()), 71);
    let reopened = viceforge_formats::ui_assets::standalone(&dds, "reported.dds").unwrap();
    let expected = stores.image_mip_at(store, slot, level).unwrap();
    assert_eq!(
        (reopened.width, reopened.height, reopened.mips),
        (256, 128, 1)
    );
    assert_eq!(reopened.rgba, expected.rgba);
}
