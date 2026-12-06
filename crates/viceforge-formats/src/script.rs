use anyhow::{ensure, Context, Result};
use std::fmt::Write;

fn word(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn range(data: &[u8], pointer: usize, size: usize, virt: usize) -> Option<std::ops::Range<usize>> {
    if size == 0 {
        return Some(0..0);
    }
    let raw = u64::from_le_bytes(data.get(pointer..pointer + 8)?.try_into().ok()?);
    let at = usize::try_from(raw.checked_sub(0x5000_0000)?).ok()?;
    let end = at.checked_add(size)?;
    (end <= virt).then_some(at..end)
}

pub fn is_scarlett(data: &[u8], virt: usize) -> bool {
    word(data, 0x18).is_some_and(|version| version as u16 == 0x006f)
        && word(data, 0xf8)
            .is_some_and(|size| size > 0 && range(data, 0xe8, size as usize, virt).is_some())
}

fn scarlett_summary(data: &[u8]) -> Result<String> {
    let val = |at| word(data, at).context("truncated Scarlett script header");
    let code =
        range(data, 0xe8, val(0xf8)? as usize, data.len()).context("invalid script code span")?;
    let constants =
        range(data, 0xf0, val(0xfc)? as usize, data.len()).context("invalid script data span")?;
    let count = val(0x140)? as usize;
    ensure!(
        count <= 4096,
        "script module count exceeds the preview limit"
    );
    let modules =
        range(data, 0x148, count * 24, data.len()).context("invalid script module table")?;
    let mut out = format!("RAGE 9 Scarlett · {:08X}\n\n", val(0x114)?);
    for (key, value) in [
        ("Script ID", val(0x10)?),
        ("Types", val(0x28)?),
        ("Native references", val(0xb8)?),
        ("Static bytes", val(0x118)?),
        ("Global bytes", val(0x128)?),
        ("Global alignment", val(0x12c)?),
    ] {
        writeln!(out, "{key:18} {value}")?;
    }
    writeln!(
        out,
        "Code              {} B @ 0x{:X}\nData              {} B @ 0x{:X}\n",
        code.len(),
        code.start,
        constants.len(),
        constants.start
    )?;
    if count > 0 {
        out.push_str("Module    Name hash   Script ID\n");
        for (i, record) in data[modules].chunks_exact(24).enumerate() {
            let (name, id) = if i == 0 {
                (val(0x114)?, val(0x10)?)
            } else {
                (word(record, 0).unwrap(), word(record, 8).unwrap())
            };
            writeln!(out, "{i:<9} {name:08X}    {id}")?;
        }
    }
    Ok(out)
}

/// Read a paged RAGE script resource header and its code page directory.
pub fn summary(bytes: &[u8], virtual_size: usize) -> Result<String> {
    let v = bytes.get(..virtual_size).context("short script resource")?;
    if is_scarlett(v, v.len()) {
        return scarlett_summary(v);
    }
    let q = |at: usize| -> Option<u64> {
        Some(u64::from_le_bytes(v.get(at..at + 8)?.try_into().ok()?))
    };
    let w = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(v.get(at..at + 4)?.try_into().ok()?))
    };
    let ptr = |at| {
        let p = q(at)?;
        let offset = (p & 0x0fff_ffff) as usize;
        (p >> 28 == 5 && offset < v.len()).then_some(offset)
    };
    let directory = ptr(0x10).context("unrecognized script code directory")?;
    let size = w(0x1c).context("truncated script header")? as usize;
    ensure!(size > 0 && size <= v.len(), "invalid script code size");
    let pages = size.div_ceil(0x4000);
    ensure!(
        directory + pages * 8 <= v.len(),
        "truncated script page directory"
    );
    let name = ptr(0x68)
        .and_then(|at| {
            let part = v.get(at..at + (v.len() - at).min(256))?;
            let end = part.iter().position(|&b| b == 0)?;
            std::str::from_utf8(&part[..end]).ok()
        })
        .unwrap_or("—");
    let mut out =
        format!("Script resource · {name}\n\nCode bytes   {size}\nCode pages   {pages}\n");
    for (offset, label) in [
        (0x20, "Parameters"),
        (0x24, "Statics"),
        (0x28, "Globals"),
        (0x2c, "Natives"),
    ] {
        writeln!(
            out,
            "{label:12} {}",
            w(offset).context("truncated script resource counts")?
        )?;
    }
    out.push_str("\nPage     Bytes   Offset\n");
    for page in 0..pages {
        let at = ptr(directory + page * 8).context("invalid script code page")?;
        let len = (size - page * 0x4000).min(0x4000);
        ensure!(at + len <= v.len(), "truncated script code page");
        writeln!(out, "{page:4}   {len:7}   0x{at:08X}")?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn scarlett_module_table_and_invalid_code_pointer() {
        let mut bytes = vec![0u8; 0x210];
        for (offset, value) in [
            (0x18, 0x6fu32),
            (0xe8, 0x5000_0200),
            (0xf8, 16),
            (0x114, 0x1234),
            (0x140, 1),
            (0x148, 0x5000_0180),
        ] {
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        let summary = super::summary(&bytes, bytes.len()).unwrap();
        assert!(summary.contains("Scarlett") && summary.contains("00001234"));
        assert!(!super::is_scarlett(&bytes, 0x1ff));
    }
}
