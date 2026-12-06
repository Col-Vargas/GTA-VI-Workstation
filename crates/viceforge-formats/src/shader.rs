//! Read-only SGD5 shader catalogue and DXBC chunk directory.
//! Record layout reference: forge9 (MIT), src/formats/sgd5.rs.

use anyhow::{ensure, Context, Result};
use std::{io::Read, ops::Range};

pub struct Shader {
    pub name: String,
    pub stage: &'static str,
    pub packed: Range<usize>,
    pub unpacked: u32,
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

pub fn records(data: &[u8]) -> Result<Vec<Shader>> {
    ensure!(data.starts_with(b"SGD5"), "missing SGD5 header");
    let mut shaders = Vec::new();
    for (marker, pattern) in data.windows(4).enumerate() {
        if pattern == 0x000d_dce7u32.to_le_bytes() {
            if let Some(shader) = record(data, marker) {
                shaders.push(shader);
            }
        }
        if shaders.len() == 100_000 {
            break;
        }
    }
    ensure!(!shaders.is_empty(), "no recognized SGD5 shader records");
    Ok(shaders)
}

fn record(data: &[u8], at: usize) -> Option<Shader> {
    let end_name = at.checked_sub(6)?;
    let len = word(data, at - 4)?;
    if data[end_name] != 0 || len == 0 || word(data, at + 4)? != len {
        return None;
    }
    let unpacked = word(data, at + 8)?;
    let packed = at + 12..at.checked_add(12 + len as usize)?;
    data.get(packed.clone())?;
    let mut start = None;
    for i in (end_name.saturating_sub(255)..end_name).rev() {
        if usize::from(data[i]) == end_name - i && end_name - i > 2 {
            start = Some(i + 1);
        }
        if !data[i].is_ascii_graphic() && data[i] != b' ' {
            break;
        }
    }
    let name = std::str::from_utf8(data.get(start?..end_name)?)
        .ok()?
        .to_owned();
    let upper = name.to_ascii_uppercase();
    let stage = upper
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find_map(|part| {
            ["VS", "PS", "CS", "HS", "DS", "GS", "MS", "AS"]
                .into_iter()
                .find(|&stage| part == stage)
        })
        .unwrap_or("?");
    Some(Shader {
        name,
        stage,
        packed,
        unpacked,
    })
}

pub fn parts(data: &[u8], shader: &Shader) -> Result<Vec<(String, u32)>> {
    ensure!(
        shader.unpacked <= 8 * 1024 * 1024,
        "DXBC payload exceeds preview limit"
    );
    let bytes = data
        .get(shader.packed.clone())
        .context("missing shader payload")?;
    let mut dxbc = Vec::new();
    flate2::read::DeflateDecoder::new(bytes)
        .take(u64::from(shader.unpacked) + 1)
        .read_to_end(&mut dxbc)?;
    ensure!(
        dxbc.len() == shader.unpacked as usize && dxbc.starts_with(b"DXBC"),
        "invalid shader container"
    );
    let n = word(&dxbc, 28).context("truncated DXBC header")? as usize;
    ensure!(n <= 1024, "invalid DXBC part count");
    (0..n)
        .map(|i| {
            let offset = word(&dxbc, 32 + 4 * i).context("truncated DXBC directory")? as usize;
            let size = word(&dxbc, offset + 4).context("truncated DXBC part")?;
            let tag = dxbc.get(offset..offset + 4).context("truncated DXBC tag")?;
            ensure!(
                offset + 8 + size as usize <= dxbc.len(),
                "DXBC part outside payload"
            );
            Ok((String::from_utf8_lossy(tag).into_owned(), size))
        })
        .collect()
}
