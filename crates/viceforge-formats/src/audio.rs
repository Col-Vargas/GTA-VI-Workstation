//! Pure-Rust Opus decoding for AWC/ADAT audio streams (`rusty-opus`) + WAV export + waveform data.

use crate::awc::Stream;
use anyhow::{bail, Result};
use rusty_opus::OpusDecoder;

pub const SAMPLE_RATE: u32 = 48_000;

#[derive(Clone, Debug)]
pub struct DecodedAudio {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
    pub duration_secs: f32,
    pub waveform: Vec<f32>,
}

/// Decode an AWC Opus stream into true-channel (mono or stereo) 48 kHz f32 PCM samples using pure-Rust `rusty-opus`.
pub fn decode_awc_stream(stream: &Stream) -> Result<DecodedAudio> {
    if stream.packets.is_empty() {
        bail!("AWC stream contains no Opus packets");
    }
    // Opus TOC byte (packet[0]) bit 2 (0x04) indicates stereo (2 channels) vs mono (1 channel).
    let channels: u16 = if stream
        .packets
        .iter()
        .find(|p| !p.is_empty())
        .is_some_and(|p| (p[0] & 0x04) != 0)
    {
        2
    } else {
        1
    };
    let ch = channels as usize;

    let mut decoder = OpusDecoder::new(SAMPLE_RATE as i32, ch)
        .map_err(|e| anyhow::anyhow!("failed to initialize Opus decoder: {e:?}"))?;

    let mut samples = Vec::with_capacity(stream.packets.len() * 960 * ch);
    let mut frame_buf = vec![0.0f32; 5760 * ch]; // max 120ms @ 48kHz per channel

    for pkt in &stream.packets {
        if pkt.is_empty() {
            continue;
        }
        match decoder.decode(pkt, 5760, &mut frame_buf) {
            Ok(n) => {
                let total = (n * ch).min(frame_buf.len());
                samples.extend_from_slice(&frame_buf[..total]);
            }
            Err(_) => {
                // Skip corrupted/padding packet gracefully
            }
        }
    }

    if samples.is_empty() {
        bail!("Opus decoder produced 0 samples");
    }

    // Trim libopus standard 312-sample pre-skip and honor header sample length if present
    let pre_skip = 312 * ch;
    if samples.len() > pre_skip {
        samples.drain(..pre_skip);
    }
    if let Some(expected) = stream.samples {
        let max_len = (expected as usize).saturating_mul(ch);
        if max_len > 0 && samples.len() > max_len {
            samples.truncate(max_len);
        }
    }

    let frames = samples.len() / ch;
    let duration_secs = frames as f32 / SAMPLE_RATE as f32;
    let waveform = build_waveform(&samples, 256);

    Ok(DecodedAudio {
        sample_rate: SAMPLE_RATE,
        channels,
        samples,
        duration_secs,
        waveform,
    })
}

/// Downsample PCM audio into `buckets` peak amplitudes (0.0..=1.0) for crisp UI waveform rendering.
pub fn build_waveform(samples: &[f32], buckets: usize) -> Vec<f32> {
    if samples.is_empty() || buckets == 0 {
        return Vec::new();
    }
    let step = (samples.len() / buckets).max(1);
    let mut out = Vec::with_capacity(buckets);
    for chunk in samples.chunks(step).take(buckets) {
        let peak = chunk.iter().fold(0.0f32, |acc, &s| acc.max(s.abs()));
        out.push(peak.min(1.0));
    }
    out
}

/// Encode decoded mono f32 PCM into a standard 16-bit PCM WAV file in memory.
pub fn encode_wav_pcm16(audio: &DecodedAudio) -> Vec<u8> {
    let data_bytes = (audio.samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    let byte_rate = audio.sample_rate * audio.channels as u32 * 2;
    let block_align = audio.channels * 2;

    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&audio.channels.to_le_bytes());
    out.extend_from_slice(&audio.sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());

    for &s in &audio.samples {
        let clamped = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&clamped.to_le_bytes());
    }
    out
}
