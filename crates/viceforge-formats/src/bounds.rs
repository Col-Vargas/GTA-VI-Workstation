//! RAGE 9 physics bounds. Layout reference: SixNG bounds.rs (GPL-3.0).
//! This reader consumes the resource's system block and emits preview geometry.

use crate::model::{Drawable, Geometry};
use anyhow::{ensure, Context, Result};
use glam::{Mat4, Vec3};

const MAX_TRIANGLES: usize = 1_000_000;

pub fn is_bounds(data: &[u8]) -> bool {
    has_header(data, data.len() as u64)
}

pub fn has_header(data: &[u8], virtual_size: u64) -> bool {
    let reader = Reader(data);
    let kind = data.get(0x10).copied();
    let offset = if kind == Some(6) { 0x70 } else { 0x88 };
    let pointer = data.get(offset..offset + 8)
        .and_then(|b| b.try_into().ok()).map(u64::from_le_bytes);
    matches!(kind, Some(5 | 6))
        && reader.u32(0x3c).is_some_and(|count| count > 0)
        && (0.0..0.5).contains(&reader.float(0x2c).unwrap_or(-1.0))
        && pointer.is_some_and(|p| p >> 28 == 5 && (p & 0x0fff_ffff) < virtual_size)
}

pub fn decode(bytes: &[u8], virtual_size: usize) -> Result<Drawable> {
    let data = bytes.get(..virtual_size).context("short bounds resource")?;
    ensure!(is_bounds(data), "unrecognized RAGE 9 collision header");
    let mut geometry = Geometry {
        positions: Vec::new(),
        indices: Vec::new(),
        uvs: None,
        shader: 0,
    };
    Reader(data).append(0, Mat4::IDENTITY, &mut Vec::new(), &mut geometry)?;
    ensure!(
        !geometry.indices.is_empty(),
        "no supported collision polygons"
    );
    Ok(Drawable {
        geometries: vec![geometry],
        diffuse: Vec::new(),
    })
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn u16(&self, at: usize) -> Option<u16> {
        Some(u16::from_le_bytes(self.0.get(at..at + 2)?.try_into().ok()?))
    }

    fn u32(&self, at: usize) -> Option<u32> {
        Some(u32::from_le_bytes(self.0.get(at..at + 4)?.try_into().ok()?))
    }

    fn float(&self, at: usize) -> Option<f32> {
        let v = f32::from_bits(self.u32(at)?);
        v.is_finite().then_some(v)
    }

    fn vec3(&self, at: usize) -> Option<Vec3> {
        Some(Vec3::new(
            self.float(at)?,
            self.float(at + 4)?,
            self.float(at + 8)?,
        ))
    }

    fn ptr(&self, at: usize) -> Option<usize> {
        let word = u64::from_le_bytes(self.0.get(at..at + 8)?.try_into().ok()?);
        let offset = (word & 0x0fff_ffff) as usize;
        (word >> 28 == 5 && offset < self.0.len()).then_some(offset)
    }

    fn append(
        &self,
        at: usize,
        transform: Mat4,
        parents: &mut Vec<usize>,
        out: &mut Geometry,
    ) -> Result<()> {
        ensure!(
            parents.len() < 12 && !parents.contains(&at),
            "circular or deeply nested collision"
        );
        match self.0.get(at + 0x10).copied() {
            Some(6) => {
                let count = self
                    .u16(at + 0x98)
                    .context("missing collision child count")? as usize;
                if count == 0 {
                    return Ok(());
                }
                let children = self.ptr(at + 0x70).context("missing collision children")?;
                let transforms = self.ptr(at + 0x78);
                parents.push(at);
                for i in 0..count {
                    let Some(child) = self.ptr(children + i * 8) else {
                        continue;
                    };
                    let local = if let Some(base) = transforms {
                        let base = base + i * 64;
                        let v = |offset| {
                            self.vec3(base + offset)
                                .context("invalid collision transform")
                        };
                        Mat4::from_cols(
                            v(0)?.extend(0.0),
                            v(16)?.extend(0.0),
                            v(32)?.extend(0.0),
                            v(48)?.extend(1.0),
                        )
                    } else {
                        Mat4::IDENTITY
                    };
                    self.append(child, transform * local, parents, out)?;
                }
                parents.pop();
            }
            Some(5) => self.polygons(at, transform, out)?,
            Some(0) => {
                if let (Some(center), Some(radius)) = (self.vec3(at + 0x40), self.float(at + 0x14))
                {
                    append_round(out, transform, center, center, radius, true)?;
                }
            }
            Some(3) => {
                if let (Some(lo), Some(hi)) = (self.vec3(at + 0x30), self.vec3(at + 0x20)) {
                    let b = box_geometry(lo, hi);
                    for t in b.indices.chunks_exact(3) {
                        triangle(
                            out,
                            transform,
                            [t[0], t[1], t[2]].map(|i| Vec3::from_array(b.positions[i as usize])),
                        )?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn polygons(&self, at: usize, xf: Mat4, out: &mut Geometry) -> Result<()> {
        let vertices = self
            .u32(at + 0xd0)
            .context("missing collision vertex count")? as usize;
        let polygons = self
            .u32(at + 0xd4)
            .context("missing collision polygon count")? as usize;
        if vertices == 0 || polygons == 0 {
            return Ok(());
        }
        ensure!(
            polygons <= MAX_TRIANGLES,
            "collision polygon limit exceeded"
        );
        let v = self.ptr(at + 0xb0).context("missing collision vertices")?;
        let p = self.ptr(at + 0x88).context("missing collision polygons")?;
        ensure!(
            v + 6 * vertices <= self.0.len() && p + 16 * polygons <= self.0.len(),
            "truncated collision arrays"
        );
        let scale = self
            .vec3(at + 0x90)
            .context("invalid collision quantization")?;
        let center = self.vec3(at + 0xa0).context("invalid collision origin")?;
        let point = |index: u16| {
            let i = usize::from(index & 0x7fff);
            (i < vertices).then(|| {
                let s = |j| self.u16(v + i * 6 + j).unwrap() as i16 as f32;
                Vec3::new(s(0), s(2), s(4)) * scale + center
            })
        };
        for poly in self.0[p..p + 16 * polygons].chunks_exact(16) {
            let pt = |i| point(u16::from_le_bytes([poly[i], poly[i + 1]]));
            match poly[3] {
                0 => {
                    if let (Some(a), Some(b), Some(c)) = (pt(4), pt(6), pt(8)) {
                        triangle(out, xf, [a, b, c])?;
                    }
                }
                1 | 2 | 4 => {
                    let r = f32::from_le_bytes(poly[4..8].try_into()?);
                    if let Some(a) = pt(0) {
                        if let Some(b) = if poly[3] == 1 { Some(a) } else { pt(8) } {
                            append_round(out, xf, a, b, r, poly[3] != 4)?;
                        }
                    }
                }
                3 => {
                    if let (Some(a), Some(b), Some(c), Some(d)) = (pt(4), pt(6), pt(8), pt(10)) {
                        let corners = [a, b, c, d];
                        let center = (a + b + c + d) / 4.0;
                        let opposite = corners.map(|v| 2.0 * center - v);
                        for (i, j, k, l) in [
                            (0, 1, 2, 3),
                            (0, 2, 1, 3),
                            (0, 3, 1, 2),
                            (1, 2, 0, 3),
                            (1, 3, 0, 2),
                            (2, 3, 0, 1),
                        ] {
                            for mut face in [
                                [corners[i], opposite[k], corners[j]],
                                [corners[i], corners[j], opposite[l]],
                            ] {
                                if (face[1] - face[0])
                                    .cross(face[2] - face[0])
                                    .dot(face[0] - center)
                                    < 0.0
                                {
                                    face.swap(1, 2);
                                }
                                triangle(out, xf, face)?;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

fn triangle(mesh: &mut Geometry, xf: Mat4, points: [Vec3; 3]) -> Result<()> {
    ensure!(
        mesh.positions.len() < MAX_TRIANGLES * 3,
        "collision triangle limit exceeded"
    );
    let points = points.map(|p| xf.transform_point3(p));
    if points.iter().all(|p| p.is_finite()) {
        let start = mesh.positions.len() as u32;
        mesh.positions.extend(points.map(|p| p.to_array()));
        mesh.indices.extend([start, start + 1, start + 2]);
    }
    Ok(())
}

fn append_round(out: &mut Geometry, xf: Mat4, a: Vec3, b: Vec3, r: f32, round: bool) -> Result<()> {
    if !r.is_finite() || r <= 0.0 {
        return Ok(());
    }
    let axis = (b - a).try_normalize().unwrap_or(Vec3::Z);
    let (u, v) = axis.any_orthonormal_pair();
    let mut rings = vec![(a - axis * r, 0.0), (a, r), (b, r), (b + axis * r, 0.0)];
    if round {
        for j in [3_u32, 2, 1] {
            let angle = j as f32 * std::f32::consts::FRAC_PI_8;
            rings.insert(1, (a - axis * (r * angle.sin()), r * angle.cos()));
            let end = rings.len() - 1;
            rings.insert(end, (b + axis * (r * angle.sin()), r * angle.cos()));
        }
        rings[1..4].reverse();
    } else {
        rings[0].0 = a;
        rings[3].0 = b;
    }
    for pair in rings.windows(2) {
        let [(ca, ra), (cb, rb)] = [pair[0], pair[1]];
        let offsets = |i: u32| {
            let angle = i as f32 * std::f32::consts::TAU / 12.0;
            u * angle.cos() + v * angle.sin()
        };
        for i in 0..12 {
            let p = offsets(i);
            let q = offsets(i + 1);
            if ra > 0.0 {
                triangle(out, xf, [ca + p * ra, ca + q * ra, cb + q * rb])?;
            }
            if rb > 0.0 {
                triangle(out, xf, [ca + p * ra, cb + q * rb, cb + p * rb])?;
            }
        }
    }
    Ok(())
}

pub fn box_geometry(lo: Vec3, hi: Vec3) -> Geometry {
    let positions = (0..8)
        .map(|i| {
            [
                if i & 1 == 0 { lo.x } else { hi.x },
                if i & 2 == 0 { lo.y } else { hi.y },
                if i & 4 == 0 { lo.z } else { hi.z },
            ]
        })
        .collect();
    let indices = vec![
        0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4, 6,
        1, 3, 5, 3, 7, 5,
    ];
    Geometry {
        positions,
        indices,
        uvs: None,
        shader: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantized_triangle_and_truncated_data() {
        let mut b = vec![0u8; 0x200];
        b[0x10] = 5;
        let u = |b: &mut [u8], at, value: u32| b[at..at + 4].copy_from_slice(&value.to_le_bytes());
        for (at, value) in [
            (0x3c, 1u32),
            (0x88, 0x50000150),
            (0xb0, 0x50000180),
            (0xd0, 3),
            (0xd4, 1),
        ] {
            u(&mut b, at, value);
        }
        for at in [0x90, 0x94, 0x98] {
            u(&mut b, at, 1.0f32.to_bits());
        }
        b[0x156] = 1;
        b[0x158] = 2;
        b[0x186] = 10;
        b[0x18e] = 20;
        let drawable = decode(&b, b.len()).unwrap();
        assert_eq!(
            drawable.geometries[0].positions,
            [[0., 0., 0.], [10., 0., 0.], [0., 20., 0.]]
        );
        assert!(decode(&b, 0x188).is_err());
    }
}
