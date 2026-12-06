//! Static UI artwork from Scaleform and standard SWF assets.

use crate::DecodedImage;
use anyhow::{bail, ensure, Context, Result};
use flate2::read::ZlibDecoder;
use std::{
    borrow::Cow,
    collections::BTreeMap,
    io::{Cursor, Read},
};
use swf::{BitmapFormat, ShapeRecord, SwfStr, Tag, Twips};

const GALLERY_BYTES: usize = 96 * 1024 * 1024;
const MAX_IMAGES: usize = 256;
const MAX_EDGE: u32 = 4096;

pub struct Movie {
    pub images: Vec<DecodedImage>,
    pub details: String,
}

pub fn is_movie(data: &[u8]) -> bool {
    matches!(
        data.get(..3),
        Some(b"GFX" | b"CFX" | b"FWS" | b"CWS" | b"ZWS")
    )
}

pub fn standalone(data: &[u8], name: &str) -> Result<DecodedImage> {
    if data.starts_with(b"DDS ") {
        return dds(data, name);
    }
    let mut reader = image::ImageReader::new(Cursor::new(data)).with_guessed_format()?;
    let mut lim = image::Limits::default();
    lim.max_image_width = Some(MAX_EDGE);
    lim.max_image_height = Some(MAX_EDGE);
    lim.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(lim);
    let kind = reader.format().context("unknown image format")?;
    let img = reader.decode()?.to_rgba8();
    Ok(pic(
        name.to_owned(),
        img.width(),
        img.height(),
        &format!("{kind:?}"),
        img.into_raw(),
    ))
}

fn pic(name: String, width: u32, height: u32, label: &str, rgba: Vec<u8>) -> DecodedImage {
    DecodedImage {
        name,
        width,
        height,
        format_label: label.into(),
        mips: 1,
        mip_level: 0,
        rgba,
    }
}

fn dds(data: &[u8], name: &str) -> Result<DecodedImage> {
    let n = |at| le32(data, at).context("short DDS header");
    ensure!(n(4)? == 124 && n(76)? == 32, "invalid DDS header");
    let (w, h) = (n(16)?, n(12)?);
    let count = area(w, h)?;
    let (fmt, start) = match data.get(84..88) {
        Some(b"DX10") => (n(128)?, 148),
        Some(b"DXT1") => (71, 128),
        Some(b"DXT3") => (74, 128),
        Some(b"DXT5") => (77, 128),
        Some(b"ATI1" | b"BC4U") => (80, 128),
        Some(b"ATI2" | b"BC5U") => (83, 128),
        _ if n(88)? == 32 => match (n(92)?, n(104)?) {
            (0x000000ff, 0xff000000) => (28, 128),
            (0x00ff0000, 0xff000000) => (87, 128),
            (0x00ff0000, 0) => (88, 128),
            _ => bail!("unsupported DDS channel masks"),
        },
        _ => bail!("unsupported DDS pixel format"),
    };
    let encoded = data.get(start..).context("truncated DDS data")?;
    let rgba = match fmt {
        27..=32 | 87..=93 => {
            let rgba = encoded.get(..count * 4).context("short DDS pixels")?;
            if fmt >= 87 {
                rgba.chunks_exact(4)
                    .flat_map(|p| {
                        [
                            p[2],
                            p[1],
                            p[0],
                            if matches!(fmt, 88 | 92 | 93) {
                                255
                            } else {
                                p[3]
                            },
                        ]
                    })
                    .collect()
            } else {
                rgba.to_vec()
            }
        }
        _ => bcpack::pixels::dxgi_to_rgba(
            fmt,
            encoded,
            w.div_ceil(4) as usize,
            h.div_ceil(4) as usize,
            w as usize,
            h as usize,
        )?,
    };
    let mut image = pic(name.to_owned(), w, h, "DDS", rgba);
    image.mips = n(28)?.max(1);
    Ok(image)
}

pub fn movie(data: &[u8]) -> Result<Movie> {
    let declared = le32(data, 4).context("truncated movie header")? as usize;
    ensure!(
        is_movie(data) && (9..=64 * 1024 * 1024).contains(&declared),
        "invalid movie size"
    );
    let normalized = match &data[..3] {
        b"GFX" | b"CFX" => {
            let mut bytes = data.to_vec();
            bytes[..3].copy_from_slice(if data[0] == b'G' { b"FWS" } else { b"CWS" });
            Cow::Owned(bytes)
        }
        _ => Cow::Borrowed(data),
    };
    let movie = swf::decompress_swf(normalized.as_ref())?;
    let header = &movie.header;
    let rect = header.stage_size();
    let mut details = format!(
        "{} · v{} · {:.0} × {:.0} · {} frames · {:.2} FPS\n",
        String::from_utf8_lossy(&data[..3]),
        header.version(),
        rect.width().to_pixels(),
        rect.height().to_pixels(),
        header.num_frames(),
        header.frame_rate().to_f64()
    );
    let mut out = Gallery::default();
    let mut inventory = BTreeMap::<u16, usize>::new();
    let mut labels = BTreeMap::new();
    let mut tag_stream = movie.data.as_slice();
    let mut jpeg_tables = None;
    while let Some((code, body, raw)) = next_tag(&mut tag_stream) {
        if code == 0 {
            break;
        }
        *inventory.entry(code).or_default() += 1;
        if !matches!(
            code,
            6 | 8 | 20 | 21 | 22 | 32 | 35 | 36 | 48 | 56 | 75 | 76 | 83 | 90
        ) {
            if code >= 1000 || code == 87 {
                embedded(body, &mut out);
            }
            continue;
        }
        let mut reader = swf::read::Reader::new(raw, header.version());
        match reader.read_tag() {
            Ok(Tag::DefineBitsLossless(bitmap)) => {
                if let Ok(img) = lossless(&bitmap) {
                    out.push(Some(bitmap.id), img);
                }
            }
            Ok(Tag::DefineBitsJpeg2 { id, jpeg_data }) => {
                if let Ok(img) = jpeg(jpeg_data, None, id) {
                    out.push(Some(id), img);
                }
            }
            Ok(Tag::DefineBitsJpeg3(bitmap)) => {
                if let Ok(img) = jpeg(bitmap.data, Some(bitmap.alpha_data), bitmap.id) {
                    out.push(Some(bitmap.id), img);
                }
            }
            Ok(Tag::JpegTables(tables)) => jpeg_tables = Some(tables),
            Ok(Tag::DefineBits { id, jpeg_data }) => {
                if let Some(tables) = jpeg_tables {
                    let bytes = [
                        tables.strip_suffix(&[0xff, 0xd9]).unwrap_or(tables),
                        jpeg_data.strip_prefix(&[0xff, 0xd8]).unwrap_or(jpeg_data),
                    ]
                    .concat();
                    if let Ok(img) = jpeg(&bytes, None, id) {
                        out.push(Some(id), img);
                    }
                }
            }
            Ok(Tag::DefineFont2(font)) => {
                if let Some(img) = font_sheet(&font, header.version()) {
                    out.push(None, img);
                }
            }
            Ok(Tag::DefineShape(shape)) => {
                if let Some(img) = solid_shape(&shape) {
                    out.push(Some(shape.id), img);
                }
            }
            Ok(Tag::ExportAssets(entries)) => {
                for entry in entries {
                    labels.insert(
                        entry.id,
                        entry
                            .name
                            .to_str_lossy(SwfStr::encoding_for_version(header.version()))
                            .into_owned(),
                    );
                }
            }
            Ok(Tag::SymbolClass(entries)) => {
                for entry in entries {
                    labels.entry(entry.id).or_insert_with(|| {
                        entry
                            .class_name
                            .to_str_lossy(SwfStr::encoding_for_version(header.version()))
                            .into_owned()
                    });
                }
            }
            _ => {}
        }
    }
    use std::fmt::Write as _;
    writeln!(
        details,
        "Character links: {} · Visuals: {}",
        labels.len(),
        out.images.len()
    )?;
    for (id, name) in labels.iter().take(500) {
        writeln!(details, "{id:5}   {name}")?;
    }
    details.push_str("\nTags\n");
    for (code, count) in inventory {
        let kind = swf::TagCode::from_u16(code)
            .map_or_else(|| format!("Scaleform tag {code}"), |tag| format!("{tag:?}"));
        writeln!(details, "{count:5}   {kind}")?;
    }
    let images = out
        .images
        .into_iter()
        .map(|(id, mut img)| {
            if let Some(name) = id.and_then(|id| labels.get(&id)) {
                img.name = name.clone();
            }
            img
        })
        .collect();
    Ok(Movie { images, details })
}

#[derive(Default)]
struct Gallery {
    images: Vec<(Option<u16>, DecodedImage)>,
    bytes: usize,
}

impl Gallery {
    fn push(&mut self, id: Option<u16>, img: DecodedImage) {
        if self.images.len() < MAX_IMAGES && self.bytes + img.rgba.len() <= GALLERY_BYTES {
            self.bytes += img.rgba.len();
            self.images.push((id, img));
        }
    }
}

fn next_tag<'a>(input: &mut &'a [u8]) -> Option<(u16, &'a [u8], &'a [u8])> {
    let header = u16::from_le_bytes(input.get(..2)?.try_into().ok()?);
    let (offset, len) = if header & 63 == 63 {
        (6, le32(input, 2)? as usize)
    } else {
        (2, (header & 63) as usize)
    };
    let end = offset + len;
    let raw = input.get(..end)?;
    *input = input.get(end..)?;
    Some((header >> 6, &raw[offset..], raw))
}

fn le32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn area(w: u32, h: u32) -> Result<usize> {
    ensure!(
        (1..=MAX_EDGE).contains(&w) && (1..=MAX_EDGE).contains(&h),
        "image dimensions outside preview limits"
    );
    Ok(w as usize * h as usize)
}

fn inflate(data: &[u8], len: usize) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    ZlibDecoder::new(data)
        .take(len as u64 + 1)
        .read_to_end(&mut out)?;
    ensure!(out.len() == len, "incorrect bitmap decompressed size");
    Ok(out)
}

fn lossless(b: &swf::DefineBitsLossless<'_>) -> Result<DecodedImage> {
    let (w, h) = (u32::from(b.width), u32::from(b.height));
    let count = area(w, h)?;
    let (w0, h0) = (w as usize, h as usize);
    let mut rgba = Vec::with_capacity(count * 4);
    let alpha = b.version >= 2;
    match b.format {
        BitmapFormat::Rgb32 => {
            let decoded = inflate(&b.data, count * 4)?;
            for p in decoded.chunks_exact(4) {
                rgba.extend(if alpha {
                    unpremultiply([p[1], p[2], p[3], p[0]])
                } else {
                    [p[1], p[2], p[3], 255]
                });
            }
        }
        BitmapFormat::Rgb15 => {
            let stride = (w0 * 2).next_multiple_of(4);
            let decoded = inflate(&b.data, stride * h0)?;
            for row in decoded.chunks_exact(stride) {
                for p in row[..w0 * 2].chunks_exact(2) {
                    let v = u16::from_le_bytes([p[0], p[1]]);
                    let channel = |shift: u32| (((v >> shift) & 31) * 255u16 / 31) as u8;
                    rgba.extend([channel(10), channel(5), channel(0), 255]);
                }
            }
        }
        BitmapFormat::ColorMap8 { num_colors } => {
            let channels = if alpha { 4 } else { 3 };
            let table = (usize::from(num_colors) + 1) * channels;
            let stride = w0.next_multiple_of(4);
            let decoded = inflate(&b.data, table + h0 * stride)?;
            for row in decoded[table..].chunks_exact(stride) {
                for &i in &row[..w0] {
                    let at = usize::from(i) * channels;
                    if let Some(p) = decoded[..table].get(at..at + channels) {
                        rgba.extend(if alpha {
                            unpremultiply([p[0], p[1], p[2], p[3]])
                        } else {
                            [p[0], p[1], p[2], 255]
                        });
                    } else {
                        rgba.extend([0; 4]);
                    }
                }
            }
        }
    }
    Ok(pic(
        format!("Bitmap {}", b.id),
        w,
        h,
        "Scaleform bitmap",
        rgba,
    ))
}

fn unpremultiply(mut p: [u8; 4]) -> [u8; 4] {
    if p[3] == 0 {
        return [0; 4];
    }
    let a = u32::from(p[3]);
    for c in &mut p[..3] {
        *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
    }
    p
}

fn jpeg(data: &[u8], alpha: Option<&[u8]>, id: u16) -> Result<DecodedImage> {
    let data = data.strip_prefix(&[0xff, 0xd9]).unwrap_or(data);
    let mut image = standalone(data, &format!("Bitmap {id}"))?;
    if let Some(alpha) = alpha.filter(|a| !a.is_empty()) {
        let a = inflate(alpha, area(image.width, image.height)?)?;
        for (pixel, a) in image.rgba.chunks_exact_mut(4).zip(a) {
            let [r, g, b, _] = *pixel.first_chunk::<4>().unwrap();
            pixel.copy_from_slice(&unpremultiply([r, g, b, a]));
        }
    }
    Ok(image)
}

fn embedded(data: &[u8], out: &mut Gallery) {
    for (i, start) in data
        .windows(4)
        .enumerate()
        .filter_map(|(i, b)| matches!(b, b"DDS " | b"\x89PNG").then_some(i))
        .take(8)
        .enumerate()
    {
        if let Ok(image) = standalone(
            &data[start..],
            &format!("Embedded image {}", out.images.len() + 1 + i),
        ) {
            out.push(None, image);
        }
    }
}

fn font_sheet(font: &swf::Font<'_>, version: u8) -> Option<DecodedImage> {
    use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};
    let mut glyphs: Vec<_> = font
        .glyphs
        .iter()
        .filter(|g| !g.shape_records.is_empty())
        .collect();
    glyphs.sort_by_key(|g| {
        let s = char::from_u32(u32::from(g.code)).unwrap_or_default();
        (!s.is_ascii_alphanumeric(), g.code)
    });
    let count = glyphs.len().min(96);
    if count == 0 {
        return None;
    }
    let mut sheet = Pixmap::new(480, (count.div_ceil(12) * 42) as u32)?;
    let mut paint = Paint::default();
    paint.set_color_rgba8(229, 241, 252, 255);
    let mut rendered = 0;
    for glyph in glyphs.into_iter().take(count) {
        let mut builder = PathBuilder::new();
        let mut pos = [0.0, 0.0];
        let mut started = false;
        for record in &glyph.shape_records {
            match record {
                ShapeRecord::StyleChange(style) => {
                    if let Some(p) = style.move_to {
                        if started {
                            builder.close();
                        }
                        pos = [px(p.x), px(p.y)];
                        builder.move_to(pos[0], pos[1]);
                        started = true;
                    }
                }
                ShapeRecord::StraightEdge { delta } => {
                    if !started {
                        builder.move_to(pos[0], pos[1]);
                        started = true;
                    }
                    pos = add(pos, [px(delta.dx), px(delta.dy)]);
                    builder.line_to(pos[0], pos[1]);
                }
                ShapeRecord::CurvedEdge {
                    control_delta,
                    anchor_delta,
                } => {
                    if !started {
                        builder.move_to(pos[0], pos[1]);
                        started = true;
                    }
                    let c = add(pos, [px(control_delta.dx), px(control_delta.dy)]);
                    pos = add(c, [px(anchor_delta.dx), px(anchor_delta.dy)]);
                    builder.quad_to(c[0], c[1], pos[0], pos[1]);
                }
            }
        }
        builder.close();
        let Some(path) = builder.finish() else {
            continue;
        };
        let b = path.bounds();
        let scale = 30.0 / b.width().max(b.height()).max(0.01);
        let x = (rendered % 12) as f32 * 40.0 + (40.0 - b.width() * scale) / 2.0;
        let y = (rendered / 12) as f32 * 42.0 + (42.0 - b.height() * scale) / 2.0;
        let t = Transform::from_row(
            scale,
            0.0,
            0.0,
            scale,
            x - b.left() * scale,
            y - b.top() * scale,
        );
        sheet.fill_path(&path, &paint, FillRule::Winding, t, None);
        rendered += 1;
    }
    let name = font
        .name
        .to_str_lossy(SwfStr::encoding_for_version(version));
    (rendered > 0).then(|| {
        pixmap(
            format!("{} · {} glyphs", name, font.glyphs.len()),
            "Scaleform font",
            sheet,
        )
    })
}

fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}
fn px(t: Twips) -> f32 {
    t.to_pixels() as f32
}

fn pixmap(name: String, label: &str, image: tiny_skia::Pixmap) -> DecodedImage {
    let (w, h) = (image.width(), image.height());
    let mut rgba = image.take();
    for p in rgba.chunks_exact_mut(4) {
        p.copy_from_slice(&unpremultiply([p[0], p[1], p[2], p[3]]));
    }
    pic(name, w, h, label, rgba)
}

type Point = [i32; 2];
#[derive(Clone, Copy)]
struct Edge {
    start: Point,
    end: Point,
    control: Option<Point>,
}

fn solid_shape(shape: &swf::Shape) -> Option<DecodedImage> {
    use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};
    if shape.shape.len() > 40_000 {
        return None;
    }
    let mut fills = shape.styles.fill_styles.clone();
    let mut edges = BTreeMap::<usize, Vec<Edge>>::new();
    let mut offset = 0;
    let mut styles = [None, None];
    let mut pen = [0i32; 2];
    let add_delta = |p: Point, delta: swf::PointDelta<Twips>| {
        [
            p[0].saturating_add(delta.dx.get()),
            p[1].saturating_add(delta.dy.get()),
        ]
    };
    for record in &shape.shape {
        let edge = match record {
            ShapeRecord::StyleChange(s) => {
                if let Some(p) = s.move_to {
                    pen = [p.x.get(), p.y.get()];
                }
                for (id, style) in styles.iter_mut().zip([s.fill_style_0, s.fill_style_1]) {
                    if let Some(style) = style {
                        *id = style.checked_sub(1).map(|id| offset + id as usize);
                    }
                }
                if let Some(s) = &s.new_styles {
                    offset = fills.len();
                    fills.extend_from_slice(&s.fill_styles);
                }
                continue;
            }
            ShapeRecord::StraightEdge { delta } => Edge {
                start: pen,
                end: add_delta(pen, *delta),
                control: None,
            },
            ShapeRecord::CurvedEdge {
                control_delta,
                anchor_delta,
            } => {
                let control = add_delta(pen, *control_delta);
                Edge {
                    start: pen,
                    end: add_delta(control, *anchor_delta),
                    control: Some(control),
                }
            }
        };
        if let Some(id) = styles[0] {
            edges.entry(id).or_default().push(edge);
        }
        if let Some(id) = styles[1] {
            edges.entry(id).or_default().push(Edge {
                start: edge.end,
                end: edge.start,
                control: edge.control,
            });
        }
        pen = edge.end;
    }
    let b = &shape.shape_bounds;
    let (w, h) = (
        b.width().get().max(1) as f32,
        b.height().get().max(1) as f32,
    );
    let scale = (248.0 / w.max(h)).min(1.0);
    let mut canvas = Pixmap::new((w * scale).ceil() as u32 + 8, (h * scale).ceil() as u32 + 8)?;
    let tf = Transform::from_row(
        scale,
        0.0,
        0.0,
        scale,
        4.0 - b.x_min.get() as f32 * scale,
        4.0 - b.y_min.get() as f32 * scale,
    );
    let mut rendered = false;
    for (id, edges) in edges {
        let Some(swf::FillStyle::Color(color)) = fills.get(id) else {
            continue;
        };
        let mut paths = BTreeMap::<Point, Vec<Edge>>::new();
        for edge in edges {
            paths.entry(edge.start).or_default().push(edge);
        }
        let mut out = PathBuilder::new();
        while let Some((&start, _)) = paths.first_key_value() {
            out.move_to(start[0] as f32, start[1] as f32);
            let mut next = start;
            while let Some(choices) = paths.get_mut(&next) {
                let edge = choices.pop().unwrap();
                if choices.is_empty() {
                    paths.remove(&next);
                }
                let [x, y] = edge.end.map(|v| v as f32);
                if let Some([a, b]) = edge.control.map(|p| p.map(|v| v as f32)) {
                    out.quad_to(a, b, x, y);
                } else {
                    out.line_to(x, y);
                }
                next = edge.end;
                if next == start {
                    break;
                }
            }
            out.close();
        }
        if let Some(path) = out.finish() {
            let mut paint = Paint::default();
            paint.set_color_rgba8(color.r, color.g, color.b, color.a);
            canvas.fill_path(&path, &paint, FillRule::EvenOdd, tf, None);
            rendered = true;
        }
    }
    rendered.then(|| pixmap(format!("Shape {}", shape.id), "Scaleform vector", canvas))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swf_lossless_argb_becomes_straight_rgba() {
        use std::io::Write;
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        enc.write_all(&[128, 64, 32, 0]).unwrap();
        let bitmap = swf::DefineBitsLossless {
            version: 2,
            id: 1,
            format: BitmapFormat::Rgb32,
            width: 1,
            height: 1,
            data: Cow::Owned(enc.finish().unwrap()),
        };
        assert_eq!(lossless(&bitmap).unwrap().rgba, [128, 64, 0, 128]);
    }
}
