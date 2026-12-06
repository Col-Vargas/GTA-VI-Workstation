use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs::{self, File},
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};
use vicerpf_core::{
    exe::Exe,
    hash::{murmur3_lo, name64},
    names::{self, Names},
    rpf::Archive,
};

pub fn cache_path(game: &Path) -> Option<PathBuf> {
    let dir = std::env::var_os("LOCALAPPDATA")?;
    let info = game.join("game_scarlett_master.exe").metadata().ok()?;
    let stamp = info
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs();
    let fingerprint = name64(&format!("{}:{}:{stamp}", game.display(), info.len()));
    Some(
        PathBuf::from(dir)
            .join("ViceForge Studio")
            .join(format!("names-{fingerprint:016x}.txt")),
    )
}

fn fingerprint(paths: &[PathBuf]) -> Option<u64> {
    use std::fmt::Write as _;
    let mut keys = String::new();
    for path in paths {
        let metadata = path.metadata().ok()?;
        let modified = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        writeln!(
            keys,
            "{}:{}:{}",
            path.display(),
            metadata.len(),
            modified.as_nanos()
        )
        .ok()?;
    }
    Some(murmur3_lo(keys.as_bytes()))
}

pub fn cached_stats(game: &Path, paths: &[PathBuf], names: &Names) -> Option<(usize, usize)> {
    let path = cache_path(game)?;
    let data = fs::read_to_string(path.with_extension("coverage")).ok()?;
    let mut fields = data.split_whitespace();
    let stamp = fields.next()?.parse::<u64>().ok()?;
    let matched = fields.next()?.parse::<usize>().ok()?;
    let total = fields.next()?.parse::<usize>().ok()?;
    (stamp == fingerprint(paths)? && matched > 0 && matched <= names.len() && matched <= total)
        .then_some((matched, total))
}

pub fn initial(game: &Path) -> Names {
    let mut names = Names::load(cache_path(game)).unwrap_or_default();
    for path in [
        Names::default_path(),
        Some(game.join("names.txt")),
        Some(PathBuf::from("names.txt")),
        cache_path(game)
            .and_then(|path| fs::read_to_string(path.with_extension("dictionary")).ok())
            .map(PathBuf::from),
    ]
    .into_iter()
    .flatten()
    {
        let _ = import(&mut names, &path);
    }
    names
}

pub fn import(names: &mut Names, path: &Path) -> std::io::Result<usize> {
    let file = File::open(path)?;
    let reader: Box<dyn Read> = if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("gz"))
    {
        Box::new(flate2::read::GzDecoder::new(file))
    } else {
        Box::new(file)
    };
    let mut bytes = Vec::new();
    reader.take(64 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > 64 * 1024 * 1024 {
        return Err(std::io::Error::other("name dictionary exceeds 64 MiB"));
    }
    let text = std::str::from_utf8(&bytes).map_err(std::io::Error::other)?;
    let start = names.len();
    for line in text.lines() {
        dictionary_candidates(line, |candidate| {
            names.add(candidate);
        });
    }
    Ok(names.len() - start)
}

fn dictionary_candidates(line: &str, mut emit: impl FnMut(&str)) {
    let line = line.trim().trim_start_matches('\u{feff}');
    if line.starts_with('#')
        || line.starts_with("//")
        || line.is_empty()
        || line.starts_with("hash\tnames\t")
    {
        return;
    }
    let is_hash = |s: &str| {
        let s = s.trim().trim_start_matches("0x");
        u64::from_str_radix(s, 16).is_ok() || s.parse::<u64>().is_ok()
    };
    let value = if let Some((hash, rest)) = line.split_once('\t').filter(|(hash, _)| is_hash(hash))
    {
        let _ = hash;
        rest.split('\t').next().unwrap_or_default()
    } else {
        line.split_once([',', '='])
            .filter(|(hash, _)| is_hash(hash))
            .map_or(line, |(_, value)| value.trim())
    };
    for name in value.split(" | ") {
        names::variants(name.trim_matches('"'), &mut emit);
    }
}

pub struct Harvest {
    pub names: Names,
    pub matched: usize,
    pub total: usize,
    pub cache_error: Option<String>,
}

pub fn harvest(game: &Path, exe: &Exe, paths: &[PathBuf], mut names: Names) -> Harvest {
    let mut targets = HashSet::new();
    let mut queue: VecDeque<_> = paths
        .iter()
        .filter_map(|path| Archive::open(exe, path).ok().map(|a| (a, 0)))
        .collect();
    let mut budget = 128 * 1024 * 1024;
    let mut harvested = Names::default();
    let mut sources = Vec::new();
    let mut visited = 0;
    while let Some((archive, depth)) = queue.pop_front() {
        visited += 1;
        for entry in &archive.entries {
            targets.insert(entry.name);
            if depth < 16
                && visited + queue.len() < 16384
                && (entry.ty == Some(0)
                    || entry.ty.is_none() && entry.virt == 0 && archive.is_archive(entry))
            {
                if let Ok(child) = archive.nested(exe, entry, "rpf") {
                    queue.push_back((child, depth + 1));
                }
            } else if budget >= entry.size && (1..=512 * 1024).contains(&entry.size) {
                let ext = entry.ty.and_then(|t| exe.ext(t));
                let metadata = matches!(
                    ext,
                    Some("meta" | "xml" | "pso" | "psin" | "zmt" | "gxt2" | "dat" | "txt")
                );
                let primary = depth <= 2
                    && archive
                        .path
                        .file_name()
                        .is_some_and(|p| p == "common.rpf" || p == "data.rpf");
                if metadata || (primary && ext.is_none() && entry.virt == 0) {
                    if let Ok(bytes) = archive.read(exe, entry) {
                        budget -= entry.size;
                        sources.push(bytes);
                    }
                }
            }
        }
    }

    let mut formats = HashSet::new();
    let mut scan = |data: &[u8]| {
        names::tokens(data, |token| {
            names::variants(token, |s| {
                if targets.contains(&murmur3_lo(s.as_bytes())) {
                    harvested.add(s);
                }
                if formats.len() < 512 && s.contains('%') && s.len() <= 120 {
                    formats.insert(s.to_owned());
                }
            });
        });
    };
    if let Ok(file) = File::open(game.join("game_scarlett_master.exe")) {
        // Keep overlap larger than the longest token and preserve UTF-16 alignment.
        let mut reader = BufReader::new(file);
        let mut chunk = vec![0; 1024 * 1024 + 512];
        let mut carry = 0;
        loop {
            let mut used = carry;
            while used < chunk.len() {
                match reader.read(&mut chunk[used..]) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => used += count,
                }
            }
            if used == carry {
                break;
            }
            scan(&chunk[..used]);
            if used < chunk.len() {
                break;
            }
            carry = 512;
            chunk.copy_within(used - carry..used, 0);
        }
    }
    for bytes in sources {
        scan(&bytes);
    }
    let mut accept = |s: &str| {
        if targets.contains(&murmur3_lo(s.as_bytes())) {
            harvested.add(s);
        }
    };
    for path in paths {
        if let Some(name) = path.file_name().and_then(|p| p.to_str()) {
            names::variants(name, &mut accept);
        }
    }
    for pattern in names::PATTERNS {
        names::format_names(pattern, &mut accept);
    }
    for pattern in formats.into_iter().filter(|s| s.matches('%').count() == 1) {
        names::format_names(&pattern, &mut accept);
    }
    for name in harvested.all() {
        names.add(name);
    }
    if let Some(folder) = std::env::var_os("VICEFORGE_COMMUNITY_NAMES") {
        let mut files: Vec<_> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("tsv"))
            })
            .collect();
        files.sort();
        for path in files {
            if let Ok(file) = File::open(path) {
                for line in BufReader::new(file).lines().map_while(Result::ok) {
                    dictionary_candidates(&line, |name| {
                        if targets.contains(&murmur3_lo(name.as_bytes())) {
                            names.add(name);
                        }
                    });
                }
            }
        }
    }
    extend_numbered_names(&mut names, &targets);

    let matched = targets
        .iter()
        .filter(|&&hash| names.get(hash).is_some())
        .count();
    let cache_error = cache_path(game).and_then(|path| {
        // Preserve previously verified names even if a diagnostic opens a narrower set of roots.
        let mut previous = Names::load(Some(path.clone())).unwrap_or_default();
        for name in names
            .all()
            .filter(|s| targets.contains(&murmur3_lo(s.as_bytes())))
        {
            previous.add(name);
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        previous
            .save(&tmp)
            .and_then(|_| fs::rename(&tmp, &path).map_err(Into::into))
            .and_then(|_| {
                if let Some(stamp) = fingerprint(paths) {
                    fs::write(
                        path.with_extension("coverage"),
                        format!("{stamp} {matched} {}", targets.len()),
                    )?;
                }
                Ok(())
            })
            .err()
            .map(|error| error.to_string())
    });
    Harvest {
        names,
        matched,
        total: targets.len(),
        cache_error,
    }
}

/// Expand numbering conventions already confirmed by TOCs, with a bounded candidate budget.
fn extend_numbered_names(names: &mut Names, targets: &HashSet<u64>) {
    let mut patterns: HashMap<String, (usize, &str, usize)> = HashMap::new();
    for name in names
        .all()
        .filter(|s| s.len() <= 128 && targets.contains(&murmur3_lo(s.as_bytes())))
    {
        let runs = names::digit_runs(name);
        for k in 0..runs.len().min(4) {
            let item = patterns
                .entry(names::template(name, &runs, &[k]))
                .or_insert((0, name, k));
            item.0 += 1;
        }
    }
    let mut patterns: Vec<_> = patterns.into_values().filter(|part| part.0 >= 4).collect();
    patterns.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    let mut hits = HashSet::new();
    let mut tried = 0;
    for (count, sample, pos) in patterns {
        if tried >= 20_000_000 {
            break;
        }
        let runs = names::digit_runs(sample);
        let mut accept = |s: &str| {
            tried += 1;
            let hash = murmur3_lo(s.as_bytes());
            if targets.contains(&hash) && names.get(hash).is_none() {
                hits.insert(s.to_owned());
            }
        };
        if count >= 512 {
            names::expand_series(sample, &runs, pos, &mut accept);
        } else {
            names::expand(sample, &runs, &[pos], &mut accept);
        }
    }
    for name in hits {
        names.add(&name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolves_imported_name_variants() {
        let mut names = Names::default();
        for token in ["platform:/data/ui/hud.gfx", "data/world/road.zdr"] {
            names::variants(token, |name| {
                names.add(name);
            });
        }
        assert_eq!(names.get(name64("hud")), Some("hud"));
        assert_eq!(
            names.get32(vicerpf_core::hash::joaat("data/world/road")),
            Some("data/world/road")
        );
    }
    #[test]
    #[ignore = "requires the local GTA VI installation"]
    fn measure_local_archive_name_coverage() {
        let game = Path::new(crate::state::DEFAULT_GAME_DIR);
        let exe = Exe::load(&game.join("game_scarlett_master.exe")).unwrap();
        let paths = if std::env::var_os("VICEFORGE_MEASURE_ALL_PACKS").is_some() {
            crate::catalog::archive_paths(game)
        } else {
            crate::catalog::archive_paths(game)
                .into_iter()
                .filter(|p| p.parent() == Some(game))
                .collect()
        };
        let names = harvest(game, &exe, &paths, initial(game));
        assert!(names.matched > 0 && names.total >= names.matched);
        assert!(
            names.cache_error.is_none(),
            "cache error {:?}",
            names.cache_error
        );
        println!(
            "Resolved {} / {} unique archive hashes ({:.2}%)",
            names.matched,
            names.total,
            names.matched as f64 * 100.0 / names.total as f64
        );
    }
}
