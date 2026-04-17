use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use std::io::{Read, Write as _};

use crate::error::{Result, XisfError};
use crate::header::CompressionInfo;
use crate::types::CompressionCodec;

pub fn unshuffle(data: &[u8], item_size: usize) -> Vec<u8> {
    if item_size <= 1 || data.is_empty() {
        return data.to_vec();
    }
    let n = data.len();
    let stride = n / item_size;
    let remainder = n % item_size;
    let mut out = vec![0u8; n];
    let mut pos = 0usize;
    for i in 0..n {
        let byte_lane = i / stride.max(1);
        let sample_idx = i % stride.max(1);
        if byte_lane < item_size && sample_idx < stride {
            out[sample_idx * item_size + byte_lane] = data[i];
            pos = pos.max(sample_idx * item_size + byte_lane + 1);
        }
    }
    // Append any remainder bytes that don't fit the full-stride layout
    if remainder > 0 {
        let tail_start = stride * item_size;
        out[tail_start..].copy_from_slice(&data[n - remainder..]);
    }
    let _ = pos;
    out
}

pub fn shuffle(data: &[u8], item_size: usize) -> Vec<u8> {
    if item_size <= 1 || data.is_empty() {
        return data.to_vec();
    }
    let n = data.len();
    let stride = n / item_size;
    let remainder = n % item_size;
    let mut out = vec![0u8; n];
    for sample_idx in 0..stride {
        for byte_lane in 0..item_size {
            out[byte_lane * stride + sample_idx] = data[sample_idx * item_size + byte_lane];
        }
    }
    if remainder > 0 {
        let tail_start = stride * item_size;
        out[tail_start..].copy_from_slice(&data[tail_start..]);
    }
    out
}

pub fn compress(data: &[u8], codec: &CompressionCodec) -> Result<(Vec<u8>, u64)> {
    let uncompressed_size = data.len() as u64;
    let to_compress = match codec {
        CompressionCodec::ZlibSh { item_size }
        | CompressionCodec::Lz4Sh { item_size }
        | CompressionCodec::Lz4HcSh { item_size } => shuffle(data, *item_size as usize),
        _ => data.to_vec(),
    };
    let compressed = match codec {
        CompressionCodec::Zlib | CompressionCodec::ZlibSh { .. } => {
            let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
            enc.write_all(&to_compress)
                .map_err(|e| XisfError::Decompression(e.to_string()))?;
            enc.finish()
                .map_err(|e| XisfError::Decompression(e.to_string()))?
        }
        CompressionCodec::Lz4
        | CompressionCodec::Lz4Sh { .. }
        | CompressionCodec::Lz4Hc
        | CompressionCodec::Lz4HcSh { .. } => lz4_flex::compress(&to_compress),
    };
    Ok((compressed, uncompressed_size))
}

fn zlib_decompress(data: &[u8]) -> Result<Vec<u8>> {
    let mut decoder = ZlibDecoder::new(data);
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|e| XisfError::Decompression(e.to_string()))?;
    Ok(out)
}

fn lz4_decompress(data: &[u8], uncompressed_size: usize) -> Result<Vec<u8>> {
    lz4_flex::decompress(data, uncompressed_size)
        .map_err(|e| XisfError::Decompression(e.to_string()))
}

pub fn decompress(data: &[u8], info: &CompressionInfo) -> Result<Vec<u8>> {
    let uncompressed_size = info.uncompressed_size as usize;

    if info.subblocks.is_empty() {
        // No subblocks — decompress the whole buffer at once
        let decompressed = decompress_single(data, &info.codec, uncompressed_size)?;
        return apply_unshuffle(decompressed, &info.codec);
    }

    // Subblock support: each pair is (compressed_size, uncompressed_size)
    let subblocks: Vec<(usize, usize)> = info
        .subblocks
        .chunks(2)
        .map(|c| (c[0] as usize, c[1] as usize))
        .collect();

    let mut result = Vec::with_capacity(uncompressed_size);
    let mut offset = 0;
    for (comp_sz, uncomp_sz) in &subblocks {
        let block = &data[offset..offset + comp_sz];
        let block_out = decompress_single(block, &info.codec, *uncomp_sz)?;
        result.extend_from_slice(&block_out);
        offset += comp_sz;
    }
    apply_unshuffle(result, &info.codec)
}

fn decompress_single(
    data: &[u8],
    codec: &CompressionCodec,
    uncompressed_size: usize,
) -> Result<Vec<u8>> {
    match codec {
        CompressionCodec::Zlib | CompressionCodec::ZlibSh { .. } => zlib_decompress(data),
        CompressionCodec::Lz4
        | CompressionCodec::Lz4Sh { .. }
        | CompressionCodec::Lz4Hc
        | CompressionCodec::Lz4HcSh { .. } => lz4_decompress(data, uncompressed_size),
    }
}

fn apply_unshuffle(data: Vec<u8>, codec: &CompressionCodec) -> Result<Vec<u8>> {
    let item_size = match codec {
        CompressionCodec::ZlibSh { item_size }
        | CompressionCodec::Lz4Sh { item_size }
        | CompressionCodec::Lz4HcSh { item_size } => *item_size as usize,
        _ => return Ok(data),
    };
    Ok(unshuffle(&data, item_size))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use flate2::Compression;
    use flate2::write::ZlibEncoder;
    use std::io::Write;

    use super::*;
    use crate::header::CompressionInfo;
    use crate::types::CompressionCodec;

    fn zlib_compress(data: &[u8]) -> Vec<u8> {
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
        enc.write_all(data).unwrap();
        enc.finish().unwrap()
    }

    #[test]
    fn shuffle_unshuffle_round_trip() {
        let data: Vec<u8> = (0u8..=255).collect();
        for item_size in [1, 2, 4, 8] {
            let shuffled = shuffle(&data, item_size);
            let restored = unshuffle(&shuffled, item_size);
            assert_eq!(restored, data, "item_size={item_size}");
        }
    }

    #[test]
    fn shuffle_correctness() {
        // 4 bytes, item_size=2: [A0 A1 B0 B1] -> [A0 B0 A1 B1]
        let data = vec![0xA0u8, 0xA1, 0xB0, 0xB1];
        let shuffled = shuffle(&data, 2);
        assert_eq!(shuffled, vec![0xA0, 0xB0, 0xA1, 0xB1]);
        let unshuffled = unshuffle(&shuffled, 2);
        assert_eq!(unshuffled, data);
    }

    #[test]
    fn zlib_round_trip() {
        let data: Vec<u8> = (0u8..100).collect();
        let compressed = zlib_compress(&data);
        let info = CompressionInfo {
            codec: CompressionCodec::Zlib,
            uncompressed_size: data.len() as u64,
            subblocks: vec![],
        };
        assert_eq!(decompress(&compressed, &info).unwrap(), data);
    }

    #[test]
    fn lz4_round_trip() {
        let data: Vec<u8> = (0u8..100).collect();
        let compressed = lz4_flex::compress(&data);
        let info = CompressionInfo {
            codec: CompressionCodec::Lz4,
            uncompressed_size: data.len() as u64,
            subblocks: vec![],
        };
        assert_eq!(decompress(&compressed, &info).unwrap(), data);
    }

    #[test]
    fn zlib_sh_round_trip() {
        let data: Vec<u8> = (0u8..100).collect();
        let shuffled = shuffle(&data, 4);
        let compressed = zlib_compress(&shuffled);
        let info = CompressionInfo {
            codec: CompressionCodec::ZlibSh { item_size: 4 },
            uncompressed_size: data.len() as u64,
            subblocks: vec![],
        };
        assert_eq!(decompress(&compressed, &info).unwrap(), data);
    }

    #[test]
    fn shuffle_empty() {
        assert_eq!(shuffle(&[], 4), Vec::<u8>::new());
        assert_eq!(unshuffle(&[], 4), Vec::<u8>::new());
    }

    #[test]
    fn shuffle_item_size_one() {
        let data = vec![1u8, 2, 3, 4];
        assert_eq!(shuffle(&data, 1), data);
        assert_eq!(unshuffle(&data, 1), data);
    }
}
