//! Bink 2 (`.bk2`) video decoder wrapper producing RGBA8 frames for real-time GUI preview.

use anyhow::Result;

#[derive(Clone, Debug)]
pub struct BinkInfo {
    pub width: usize,
    pub height: usize,
    pub num_frames: usize,
    pub fps: f32,
    pub audio_tracks: usize,
}

pub struct BinkPlayer {
    data: Vec<u8>,
    pub info: BinkInfo,
    decoder: bink2::Decoder,
    current_frame: usize,
}

impl BinkPlayer {
    pub fn open(data: Vec<u8>) -> Result<Self> {
        let container = bink2::Container::parse(&data)
            .map_err(|e| anyhow::anyhow!("Bink2 container parse error: {e:?}"))?;
        let header = container.header.clone();
        let fps = if header.fps_den > 0 {
            header.fps_num as f32 / header.fps_den as f32
        } else {
            30.0
        };
        let info = BinkInfo {
            width: header.width as usize,
            height: header.height as usize,
            num_frames: container.num_frames(),
            fps,
            audio_tracks: header.audio_tracks.len(),
        };
        let decoder = bink2::Decoder::new(&header)
            .map_err(|e| anyhow::anyhow!("Bink2 decoder init error: {e:?}"))?;
        Ok(Self {
            data,
            info,
            decoder,
            current_frame: 0,
        })
    }

    pub fn current_frame(&self) -> usize {
        self.current_frame
    }

    /// Decode the next frame (wrapping around at the end) into RGBA8 pixels.
    pub fn next_frame_rgba(&mut self) -> Result<(usize, usize, Vec<u8>)> {
        let next = if self.current_frame >= self.info.num_frames {
            0
        } else {
            self.current_frame
        };
        self.advance_to_rgba(next)
    }

    /// Decode forward up to `target_frame` (inclusive) in a single container pass,
    /// skipping YUV->RGBA conversion on intermediate catch-up frames for true 1.0x real-time playback.
    pub fn advance_to_rgba(&mut self, target_frame: usize) -> Result<(usize, usize, Vec<u8>)> {
        if self.info.num_frames == 0 {
            anyhow::bail!("Bink2 video has 0 frames");
        }
        let target = target_frame.min(self.info.num_frames - 1);
        if target < self.current_frame {
            self.reset()?;
        }
        let container = bink2::Container::parse(&self.data)
            .map_err(|e| anyhow::anyhow!("Bink2 reparse error: {e:?}"))?;

        let mut last_frame = None;
        while self.current_frame <= target {
            let pkt = container
                .frame(self.current_frame)
                .map_err(|e| anyhow::anyhow!("Bink2 frame {} read error: {e:?}", self.current_frame))?;
            let frame = self
                .decoder
                .decode(pkt.video, pkt.keyframe)
                .map_err(|e| anyhow::anyhow!("Bink2 frame {} decode error: {e:?}", self.current_frame))?;
            self.current_frame += 1;
            if self.current_frame > target {
                last_frame = Some(frame);
            }
        }
        let frame = last_frame.ok_or_else(|| anyhow::anyhow!("Bink2 no frame decoded"))?;
        Ok((frame.width, frame.height, yuv420_to_rgba(&frame)))
    }

    pub fn reset(&mut self) -> Result<()> {
        let container = bink2::Container::parse(&self.data)
            .map_err(|e| anyhow::anyhow!("Bink2 container error: {e:?}"))?;
        self.decoder = bink2::Decoder::new(&container.header)
            .map_err(|e| anyhow::anyhow!("Bink2 decoder reset error: {e:?}"))?;
        self.current_frame = 0;
        Ok(())
    }

    /// Decode the first decodable embedded Bink Audio track (DCT codec) into interleaved 16-bit PCM `(samples, sample_rate, channels)`.
    pub fn decode_audio_track(&self, preferred: usize) -> Option<(Vec<i16>, u32, u16)> {
        if self.info.audio_tracks == 0 {
            return None;
        }
        let container = bink2::Container::parse(&self.data).ok()?;
        let order = std::iter::once(preferred)
            .chain(0..self.info.audio_tracks)
            .filter(|&t| t < self.info.audio_tracks);
        for track in order {
            if let Ok(pcm) = bink2::decode_track(&container, track) {
                if !pcm.0.is_empty() {
                    return Some(pcm);
                }
            }
            // Fallback: decode frame-by-frame skipping any malformed packet
            if let Some(info) = container.header.audio_tracks.get(track) {
                if let Ok(mut dec) = bink2::AudioDecoder::new(info, container.header.revision) {
                    let mut out = Vec::new();
                    for i in 0..container.num_frames() {
                        if let Ok(pkt) = container.frame(i) {
                            if let Some(payload) = pkt.audio.get(track) {
                                let _ = dec.decode(payload, &mut out);
                            }
                        }
                    }
                    if !out.is_empty() {
                        return Some((out, dec.sample_rate(), dec.channels()));
                    }
                }
            }
        }
        None
    }
}

/// Fast multi-threaded integer BT.601 YUV 4:2:0 (+ optional alpha) -> RGBA8 conversion.
pub fn yuv420_to_rgba(frame: &bink2::VideoFrame) -> Vec<u8> {
    use rayon::prelude::*;

    let w = frame.width;
    let h = frame.height;
    let cw = frame.chroma_width();
    let mut rgba = vec![255u8; w * h * 4];
    let y_plane = &frame.y;
    let u_plane = &frame.u;
    let v_plane = &frame.v;
    let alpha_plane = frame.alpha.as_deref();

    rgba.par_chunks_exact_mut(w * 4)
        .enumerate()
        .for_each(|(y, dst_row)| {
            let y_row = &y_plane[y * w..(y + 1) * w];
            let c_row_off = (y >> 1) * cw;
            let u_row = &u_plane[c_row_off..c_row_off + cw];
            let v_row = &v_plane[c_row_off..c_row_off + cw];
            let a_row = alpha_plane.map(|a| &a[y * w..(y + 1) * w]);

            for x in 0..w {
                let yv = y_row[x] as i32;
                let cx = x >> 1;
                let u = u_row[cx] as i32 - 128;
                let v = v_row[cx] as i32 - 128;

                // Fixed-point BT.601 (scaled by 256):
                // R = Y + 1.402*V        -> (359 * V) >> 8
                // G = Y - 0.344*U - 0.714*V -> (-88 * U - 183 * V) >> 8
                // B = Y + 1.772*U        -> (454 * U) >> 8
                let r = (yv + ((359 * v) >> 8)).clamp(0, 255) as u8;
                let g = (yv - ((88 * u + 183 * v) >> 8)).clamp(0, 255) as u8;
                let b = (yv + ((454 * u) >> 8)).clamp(0, 255) as u8;
                let a = a_row.map_or(255, |ar| ar[x]);

                let dst = x * 4;
                dst_row[dst] = r;
                dst_row[dst + 1] = g;
                dst_row[dst + 2] = b;
                dst_row[dst + 3] = a;
            }
        });
    rgba
}
