//! Recordings that phones and browsers cannot play as they are.

use crate::{bad, io::ReadAt, Result};
use lewton::{
    audio::{read_audio_packet_generic, PreviousWindowRight},
    header::{read_header_comment, read_header_ident, read_header_setup},
};
use ogg::PacketReader;
use oxideav_speex::{SpeexHeader, SpeexStreamDecoder};
use std::io::{Error as IoError, Read, Seek, SeekFrom};

/// An uncompressed `.wav`.
fn wav(samples: &[i16], rate: u32, channels: u16) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + size as usize);
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt \x10\0\0\0\x01\0");
    out.extend(channels.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * channels as u32 * 2).to_le_bytes());
    out.extend((channels * 2).to_le_bytes());
    out.extend(b"\x10\0data");
    out.extend(size.to_le_bytes());
    samples.iter().for_each(|s| out.extend(s.to_le_bytes()));
    out
}

/// Turns Ogg/Speex into `.wav`; None when the file is something else.
pub fn speex_to_wav(data: &[u8]) -> Option<Vec<u8>> {
    if !data.starts_with(b"OggS") || !data.get(..128)?.windows(8).any(|w| w == b"Speex   ") {
        return None;
    }
    let mut packets = PacketReader::new(std::io::Cursor::new(data));
    let head = SpeexHeader::parse(&packets.read_packet().ok()??.data).ok()?;
    let mut decoder = SpeexStreamDecoder::for_header(&head).ok()?;
    decoder.set_enhancer(true);
    for _ in 0..1 + head.extra_headers.min(16) {
        packets.read_packet().ok()?;
    }
    let mut samples = Vec::new();
    // A damaged end is no reason to be silent.
    while let Ok(Some(p)) = packets.read_packet() {
        let part = match head.nb_channels {
            2 => decoder.decode_packet_stereo_i16(&p.data),
            _ => decoder.decode_packet_pcm_i16(&p.data),
        };
        samples.extend(part.unwrap_or_default());
    }
    Some(wav(&samples, decoder.output_rate_hz(), if head.nb_channels == 2 { 2 } else { 1 }))
}

/// Turns ADPCM, which old dictionaries have under `.wav`, into plain samples; None when the file is something else.
pub fn adpcm_to_wav(data: &[u8]) -> Option<Vec<u8>> {
    const IMA: u16 = 17;
    const MS: u16 = 2;
    if !data.starts_with(b"RIFF") || data.get(8..12)? != b"WAVE" {
        return None;
    }
    let u16_at = |b: &[u8], p: usize| Some(u16::from_le_bytes(b.get(p..p + 2)?.try_into().ok()?));
    let u32_at = |b: &[u8], p: usize| Some(u32::from_le_bytes(b.get(p..p + 4)?.try_into().ok()?));
    let (mut format, mut frames, mut p) = (None, None, 12);
    let body = loop {
        let (name, size) = (data.get(p..p + 4)?, u32_at(data, p + 4)? as usize);
        // A damaged end is no reason to be silent.
        let rest = &data[p + 8..];
        let part = &rest[..size.min(rest.len())];
        match name {
            b"fmt " => format = Some(part),
            b"fact" => frames = u32_at(part, 0),
            b"data" => break part,
            _ => {}
        }
        p = p.checked_add(8 + size + size % 2)?;
    };
    let format = format?;
    let (tag, channels, rate) = (u16_at(format, 0)?, u16_at(format, 2)?, u32_at(format, 4)?);
    let (block, bits) = (u16_at(format, 12)? as usize, u16_at(format, 14)?);
    if !matches!(tag, IMA | MS) || !matches!(channels, 1 | 2) || bits != 4 || block <= 7 * channels as usize {
        return None;
    }
    let mut samples = Vec::with_capacity(body.len() * 2);
    for part in body.chunks(block) {
        // What is too short for the beginning of a block has no sound in it.
        let _ = match tag {
            IMA => ima_block(part, channels as usize, &mut samples),
            _ => ms_block(part, channels as usize, format, &mut samples),
        };
    }
    // The last block is filled up. Some programs write a zero here.
    if let Some(n) = frames.filter(|&n| n > 0) {
        samples.truncate((n as usize).saturating_mul(channels as usize));
    }
    (!samples.is_empty()).then(|| wav(&samples, rate, channels))
}

fn ima_block(block: &[u8], channels: usize, out: &mut Vec<i16>) -> Option<()> {
    const STEPS: [i32; 89] = [
        7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157,
        173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707,
        1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635,
        13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
    ];
    const MOVES: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
    let (head, body) = block.split_at_checked(4 * channels)?;
    let mut state = [(0, 0); 2];
    for (s, h) in state.iter_mut().zip(head.chunks(4)) {
        let first = i16::from_le_bytes([h[0], h[1]]);
        *s = (first as i32, (h[2] as i32).min(88));
        out.push(first);
    }
    // Four bytes, eight samples, of each channel in turn.
    for group in body.chunks_exact(4 * channels) {
        let from = out.len();
        out.resize(from + 8 * channels, 0);
        for (c, bytes) in group.chunks(4).enumerate() {
            let (value, index) = &mut state[c];
            for i in 0..8 {
                let code = (bytes[i / 2] >> (i % 2 * 4) & 15) as i32;
                let step = STEPS[*index as usize];
                let mut by = step >> 3;
                for (bit, part) in [(4, step), (2, step >> 1), (1, step >> 2)] {
                    by += if code & bit != 0 { part } else { 0 };
                }
                *value = (*value + if code & 8 != 0 { -by } else { by }).clamp(-32768, 32767);
                *index = (*index + MOVES[(code & 7) as usize]).clamp(0, 88);
                out[from + i * channels + c] = *value as i16;
            }
        }
    }
    Some(())
}

fn ms_block(block: &[u8], channels: usize, format: &[u8], out: &mut Vec<i16>) -> Option<()> {
    const SCALES: [i32; 16] = [230, 230, 230, 230, 307, 409, 512, 614, 768, 614, 512, 409, 307, 230, 230, 230];
    let (head, body) = block.split_at_checked(7 * channels)?;
    let word = |b: &[u8], p: usize| Some(i16::from_le_bytes([*b.get(p)?, *b.get(p + 1)?]) as i32);
    // Two coefficients, the step and the two samples before, the newer one first.
    let mut state = [(0, 0, 0, 0, 0); 2];
    for (c, s) in state[..channels].iter_mut().enumerate() {
        let pair = 22 + head[c] as usize * 4;
        let at = |i: usize| word(head, channels + 2 * (i * channels + c));
        *s = (word(format, pair)?, word(format, pair + 2)?, at(0)?, at(1)?, at(2)?);
    }
    state[..channels].iter().for_each(|s| out.push(s.4 as i16));
    state[..channels].iter().for_each(|s| out.push(s.3 as i16));
    for (i, code) in body.iter().flat_map(|b| [b >> 4, b & 15]).enumerate() {
        let (a, b, step, one, two) = &mut state[i % channels];
        let signed = if code > 7 { code as i32 - 16 } else { code as i32 };
        let value = ((*one * *a + *two * *b) / 256 + signed * *step).clamp(-32768, 32767);
        (*two, *one) = (*one, value);
        *step = (*step * SCALES[code as usize] / 256).clamp(16, i32::MAX / 768);
        out.push(value as i16);
    }
    Some(())
}

/// The rest of a file as a stream.
struct Tail<'a> {
    src: &'a dyn ReadAt,
    start: u64,
    pos: u64,
}
impl Read for Tail<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self.src.len().saturating_sub(self.start + self.pos);
        let n = left.min(buf.len() as u64) as usize;
        self.src.read_at(self.start + self.pos, &mut buf[..n])?;
        self.pos += n as u64;
        Ok(n)
    }
}
impl Seek for Tail<'_> {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let pos = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(n) => self.pos.checked_add_signed(n),
            SeekFrom::End(n) => (self.src.len() - self.start).checked_add_signed(n),
        };
        self.pos = pos.ok_or_else(|| IoError::from(std::io::ErrorKind::InvalidInput))?;
        Ok(self.pos)
    }
}

/// Cuts `count` samples out of the Ogg/Vorbis stream at `start` of a file.
pub fn vorbis_cut(src: &dyn ReadAt, start: u64, from: u64, count: u64) -> Result<Vec<u8>> {
    let mut packets = PacketReader::new(Tail { src, start, pos: 0 });
    let mut header = || match packets.read_packet() {
        Ok(Some(p)) => Ok(p.data),
        _ => bad("the sound has no header"),
    };
    let Ok(ident) = read_header_ident(&header()?) else { return bad("the sound is not Vorbis") };
    let comment = header()?;
    let sizes = (ident.blocksize_0, ident.blocksize_1);
    let (Ok(_), Ok(setup)) = (read_header_comment(&comment), read_header_setup(&header()?, ident.audio_channels, sizes)) else {
        return bad("the sound has a damaged header");
    };

    // Begin a little earlier: a packet needs the one before it, and the position
    // is only known at the end of a page.
    let near = from.saturating_sub(ident.audio_sample_rate as u64 * 2);
    let mut pos = Some(0);
    if near > 0 {
        match packets.seek_absgp(None, near) {
            Ok(true) => pos = None,
            _ => return bad("the sound is cut"),
        }
    }
    let channels = ident.audio_channels as u64;
    let mut state = PreviousWindowRight::new();
    let mut samples: Vec<i16> = Vec::new();
    while let Ok(Some(p)) = packets.read_packet() {
        let part: std::result::Result<lewton::samples::InterleavedSamples<i16>, _> =
            read_audio_packet_generic(&ident, &setup, &p.data, &mut state);
        if let Ok(part) = part {
            samples.extend(part.samples);
        }
        let have = samples.len() as u64 / channels;
        if pos.is_none() && p.last_in_page() {
            pos = p.absgp_page().checked_sub(have);
        }
        if pos.is_some_and(|pos| pos + have >= from + count) {
            break;
        }
    }
    let Some(skip) = pos.and_then(|pos| from.checked_sub(pos)) else { return bad("the sound is cut") };
    let part = samples.get((skip * channels) as usize..).unwrap_or(&[]);
    let part = &part[..part.len().min((count * channels) as usize)];
    if part.is_empty() {
        return bad("the sound is cut");
    }
    Ok(wav(part, ident.audio_sample_rate, channels as u16))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speex() {
        let data = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/sound/tone.spx")).unwrap();
        let wav = speex_to_wav(&data).unwrap();
        assert_eq!(wav[..4], *b"RIFF");
        assert_eq!(wav[24..28], 16000u32.to_le_bytes());
        // Half a second, rounded up to whole frames.
        assert!((16000..18000).contains(&wav.len()), "{}", wav.len());
        assert!(speex_to_wav(b"RIFF....").is_none());
    }

    /// Made by ffmpeg, and the sums are those of what it reads from them itself.
    #[test]
    fn adpcm() {
        let read = |name: &str| std::fs::read(format!("{}/tests/fixtures/sound/{name}.wav", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let sum = |b: &[u8]| b.iter().fold(0x811c_9dc5u32, |h, &b| (h ^ b as u32).wrapping_mul(0x0100_0193));
        for (name, channels, size, want) in [("ima1", 1, 4800, 0x926d12e9), ("ima2", 2, 9600, 0x527f7338), ("ms1", 1, 4800, 0xb4414b30), ("ms2", 2, 9600, 0x58935c15)] {
            let data = read(name);
            let wav = adpcm_to_wav(&data).unwrap();
            assert_eq!((wav[20], wav[22] as usize), (1, channels), "{name}");
            assert_eq!((wav.len() - 44, sum(&wav[44..])), (size, want), "{name}");
            // Damaged ones are played as far as they go, or not at all.
            for n in 0..data.len() {
                let _ = adpcm_to_wav(&data[..n]);
            }
        }
        assert!(adpcm_to_wav(&wav(&[1, 2, 3], 8000, 1)).is_none());
    }
}
