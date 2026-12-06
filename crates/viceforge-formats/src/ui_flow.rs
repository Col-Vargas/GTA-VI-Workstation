//! RBF0 native UI screen and navigation definitions. Format reference: SixNG uiflow.rs.

use anyhow::{bail, ensure, Context, Result};
use std::fmt::Write;

pub fn xml(data: &[u8]) -> Result<String> {
    let mut r = Reader {
        input: data.strip_prefix(b"RBF0").context("not RBF0")?,
        names: Vec::new(),
        wide: false,
    };
    let mut out = String::new();
    let mut stack: Vec<(String, bool)> = Vec::new();
    while !r.input.is_empty() {
        let token = r.u16()?;
        match token {
            0xfffb => r.wide = r.u16()? >= 1,
            0xfffd => {
                let size = u32::from_le_bytes(r.take(4)?.try_into()?) as usize;
                let b = r.take(size)?;
                open(&mut stack, &mut out);
                escape(
                    &mut out,
                    &String::from_utf8_lossy(b.strip_suffix(&[0]).unwrap_or(b)),
                );
            }
            0xffff => {
                let (name, opened) = stack.pop().context("unexpected RBF0 close")?;
                if opened {
                    write!(out, "</{name}>")?;
                } else {
                    out.push_str("/>");
                }
                if stack.is_empty() {
                    return Ok(out);
                }
            }
            t if t < 0xfff0 => {
                open(&mut stack, &mut out);
                let name = r.name(t & 0x0fff)?;
                write!(out, "<{name}")?;
                let kind = t >> 12;
                if kind == 0 {
                    r.take(4)?;
                    let attrs = r.u16()?;
                    for _ in 0..attrs {
                        let t = r.u16()?;
                        let attr = r.name(t & 0x0fff)?;
                        write!(out, " {attr}=\"")?;
                        escape(&mut out, &r.value(t >> 12)?);
                        out.push('"');
                    }
                    ensure!(stack.len() < 128, "RBF0 nesting limit");
                    stack.push((name, false));
                } else {
                    out.push('>');
                    escape(&mut out, &r.value(kind)?);
                    write!(out, "</{name}>")?;
                    if stack.is_empty() {
                        return Ok(out);
                    }
                }
            }
            t => bail!("unsupported RBF0 token {t:#06x}"),
        }
        ensure!(out.len() < 8 * 1024 * 1024, "RBF0 preview size limit");
    }
    bail!("incomplete RBF0 document")
}

fn open(stack: &mut [(String, bool)], out: &mut String) {
    if let Some((_, opened)) = stack.last_mut() {
        if !*opened {
            out.push('>');
            *opened = true;
        }
    }
}

fn escape(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' | '\r' | '\t' => out.push(ch),
            ch if !ch.is_control() => out.push(ch),
            _ => {}
        }
    }
}

struct Reader<'a> {
    input: &'a [u8],
    names: Vec<String>,
    wide: bool,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (head, rest) = self
            .input
            .split_at_checked(n)
            .context("truncated RBF0 field")?;
        self.input = rest;
        Ok(head)
    }

    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into()?))
    }

    fn name(&mut self, id: u16) -> Result<String> {
        let id = usize::from(id);
        if id == self.names.len() {
            let n = usize::from(self.u16()?);
            ensure!((1..=512).contains(&n), "invalid RBF0 name size");
            let name = String::from_utf8_lossy(self.take(n)?);
            let name: String = name
                .chars()
                .enumerate()
                .map(|(i, c)| {
                    if c.is_ascii_alphabetic()
                        || c == '_'
                        || (i > 0 && (c.is_ascii_digit() || c == '-' || c == '.'))
                    {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            self.names.push(name);
        }
        self.names.get(id).cloned().context("unknown RBF0 name ID")
    }

    fn value(&mut self, kind: u16) -> Result<String> {
        Ok(match kind {
            1 if self.wide => i64::from_le_bytes(self.take(8)?.try_into()?).to_string(),
            1 => i32::from_le_bytes(self.take(4)?.try_into()?).to_string(),
            2 => "false".into(),
            3 => "true".into(),
            4 if self.wide => f64::from_le_bytes(self.take(8)?.try_into()?).to_string(),
            4 => f32::from_le_bytes(self.take(4)?.try_into()?).to_string(),
            5 => {
                let v = [0; 3].map(|_| {
                    self.take(4)
                        .map(|p| f32::from_le_bytes(p.try_into().unwrap()))
                });
                let [x, y, z] = v;
                format!("{} {} {}", x?, y?, z?)
            }
            6 => {
                let n = usize::from(self.u16()?);
                String::from_utf8_lossy(self.take(n)?).into_owned()
            }
            _ => bail!("unknown RBF0 value type {kind}"),
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn text_node_is_escaped() {
        let b =
            b"RBF0\x00\x00\x04\x00Flow\x00\x00\x00\x00\x00\x00\xfd\xff\x03\x00\x00\x00A&B\xff\xff";
        assert_eq!(super::xml(b).unwrap(), "<Flow>A&amp;B</Flow>");
    }
}
