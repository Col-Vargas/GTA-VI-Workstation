//! Safe RPF9 Modding & Repacking Workbench built on `vicerpf-core::write` and `vicerpf-core::verify`.

use anyhow::{ensure, Context, Result};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use vicerpf_core::exe::Exe;
use vicerpf_core::names::Names;
use vicerpf_core::rpf::Archive;
use vicerpf_core::verify;
use vicerpf_core::write::{self, Change};

#[derive(Clone, Debug)]
pub struct StagedModEntry {
    pub archive_path: PathBuf,
    pub archive_label: String,
    pub entry_name_display: String,
    pub name_hash: u64,
    pub hash32: Option<u32>,
    pub ty: Option<u8>,
    pub bytes: Vec<u8>,
    pub raw: bool,
    pub description: String,
}

#[derive(Clone, Debug)]
pub struct RepackReport {
    pub output_path: PathBuf,
    pub replaced_count: usize,
    pub verify_issues: Vec<String>,
}

/// Safely rebuild a target RPF9 archive with staged changes into `output_dir` (never overwriting
/// the original game archive directly), then verify the rebuilt archive.
pub fn repack_archive(
    exe: &Exe,
    names: &Names,
    archive: &Archive,
    staged: &[StagedModEntry],
    output_dir: &Path,
) -> Result<RepackReport> {
    std::fs::create_dir_all(output_dir)
        .with_context(|| format!("creating mod output dir {}", output_dir.display()))?;

    ensure!(!staged.is_empty(), "no changes staged");
    ensure!(
        staged
            .iter()
            .all(|s| s.archive_path == archive.path && s.archive_label == archive.label),
        "staged entries must belong to the archive being rebuilt"
    );
    let output_path = protected_destination(&archive.path, output_dir)?;

    let changes: Vec<Change> = staged
        .iter()
        .map(|s| Change {
            name: s.name_hash,
            hash32: s.hash32,
            ty: s.ty,
            bytes: s.bytes.clone(),
            raw: s.raw,
        })
        .collect();

    let replaced_count = changes.len();
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    let temp_path = output_path.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    let out_file = File::options()
        .write(true)
        .create_new(true)
        .open(&temp_path)
        .with_context(|| format!("creating temporary archive {}", temp_path.display()))?;

    let result = (|| {
        let mut writer = BufWriter::new(out_file);
        write::rebuild(exe, archive, changes, &mut writer)
            .with_context(|| format!("rebuilding {}", archive.label))?;
        writer.flush()?;
        writer.get_ref().sync_all()?;
        drop(writer);
        let rebuilt = write::read_back(exe, &temp_path)
            .with_context(|| format!("reading back {}", archive.label))?;
        let verify_issues = verify::archive(exe, names, &rebuilt, true);
        drop(rebuilt);
        std::fs::rename(&temp_path, &output_path)
            .with_context(|| format!("publishing rebuilt archive {}", output_path.display()))?;
        Ok(RepackReport {
            output_path,
            replaced_count,
            verify_issues,
        })
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temp_path);
    }
    result
}

fn protected_destination(source: &Path, output_dir: &Path) -> Result<PathBuf> {
    let source = source.canonicalize().context("resolving source archive")?;
    let directory = output_dir
        .canonicalize()
        .context("resolving output directory")?;
    let file = source
        .file_name()
        .context("source archive has no file name")?;
    ensure!(
        directory
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("mods")),
        "choose a separate mods directory"
    );
    ensure!(
        source.parent() != Some(directory.as_path()),
        "output would overwrite the source archive"
    );
    let destination = directory.join(file);
    if let Ok(existing) = destination.canonicalize() {
        ensure!(existing != source, "output redirects to the source archive");
    }
    Ok(destination)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_archive_directory_is_rejected() {
        let folder =
            std::env::temp_dir().join(format!("viceforge-destination-{}", std::process::id()));
        let mods = folder.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let data = folder.join("asset.rpf");
        std::fs::write(&data, b"example").unwrap();
        assert!(protected_destination(&data, &folder).is_err());
        assert_eq!(
            protected_destination(&data, &mods).unwrap(),
            mods.canonicalize().unwrap().join("asset.rpf")
        );
        std::fs::remove_file(data).unwrap();
        std::fs::remove_dir(mods).unwrap();
        std::fs::remove_dir(folder).unwrap();
    }
}
