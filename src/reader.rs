use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::Path;

use crate::checksum::verify as verify_checksum;
use crate::compression::decompress;
use crate::data_block::read_block;
use crate::error::{Result, XisfError};
use crate::header::{XisfHeader, parse_header};
use crate::image::{XisfImage, decode_pixels};

pub const XISF_SIGNATURE: &[u8; 8] = b"XISF0100";

pub struct XisfFile<R: Read + Seek> {
    header: XisfHeader,
    reader: R,
}

impl<R: Read + Seek> XisfFile<R> {
    pub fn header(&self) -> &XisfHeader {
        &self.header
    }

    pub fn image_count(&self) -> usize {
        self.header.images.len()
    }

    pub fn read_image(&mut self, index: usize) -> Result<XisfImage> {
        let element = self
            .header
            .images
            .get(index)
            .ok_or_else(|| XisfError::InvalidHeader(format!("image index {index} out of range")))?
            .clone();
        let raw = self.read_image_data(index)?;
        let data = decode_pixels(&raw, &element)?;
        Ok(XisfImage {
            geometry: element.geometry,
            sample_format: element.sample_format,
            color_space: element.color_space,
            pixel_storage: element.pixel_storage,
            image_type: element.image_type,
            bounds: element.bounds,
            data,
            properties: element.properties,
            fits_keywords: element.fits_keywords,
            thumbnail: element.thumbnail,
        })
    }

    pub fn read_all_images(&mut self) -> Result<Vec<XisfImage>> {
        (0..self.image_count())
            .map(|i| self.read_image(i))
            .collect()
    }

    pub fn read_image_data(&mut self, index: usize) -> Result<Vec<u8>> {
        let image = self
            .header
            .images
            .get(index)
            .ok_or_else(|| XisfError::InvalidHeader(format!("image index {index} out of range")))?
            .clone();
        let raw = read_block(&mut self.reader, &image.location)?;
        if let Some(ref info) = image.checksum {
            verify_checksum(&raw, info)?;
        }
        if let Some(ref info) = image.compression {
            return decompress(&raw, info);
        }
        Ok(raw)
    }
}

/// Open a distributed XISF file pair.
///
/// In a distributed XISF set the `.xish` file is an ordinary XISF header
/// (with the standard 16-byte prefix) that contains no attached data, and
/// the `.xisb` file holds the binary data blocks.  Attachment offsets in the
/// header refer to byte positions within the `.xisb` file.
pub fn open_distributed(
    xish_path: impl AsRef<Path>,
    xisb_path: impl AsRef<Path>,
) -> Result<XisfFile<BufReader<File>>> {
    // Parse the header from the .xish file (same format as monolithic)
    let xish = File::open(xish_path.as_ref())?;
    let header = {
        let mut r = BufReader::new(xish);
        let mut sig = [0u8; 8];
        r.read_exact(&mut sig)?;
        if &sig != XISF_SIGNATURE {
            return Err(XisfError::InvalidSignature);
        }
        let mut len_bytes = [0u8; 4];
        r.read_exact(&mut len_bytes)?;
        let header_length = u32::from_le_bytes(len_bytes) as usize;
        let mut reserved = [0u8; 4];
        r.read_exact(&mut reserved)?;
        let mut xml = vec![0u8; header_length];
        r.read_exact(&mut xml)?;
        parse_header(&xml)?
    };

    // Data blocks are read from the .xisb file; offsets in the header
    // reference positions within this file directly.
    let xisb = File::open(xisb_path.as_ref())?;
    Ok(XisfFile {
        header,
        reader: BufReader::new(xisb),
    })
}

pub fn open(path: impl AsRef<Path>) -> Result<XisfFile<BufReader<File>>> {
    let file = File::open(path)?;
    open_from_reader(BufReader::new(file))
}

pub fn open_from_reader<R: Read + Seek>(mut reader: R) -> Result<XisfFile<R>> {
    // Validate 8-byte signature
    let mut sig = [0u8; 8];
    reader.read_exact(&mut sig)?;
    if &sig != XISF_SIGNATURE {
        return Err(XisfError::InvalidSignature);
    }

    // Read header_length (u32 LE at offset 8)
    let mut len_bytes = [0u8; 4];
    reader.read_exact(&mut len_bytes)?;
    let header_length = u32::from_le_bytes(len_bytes) as usize;

    // Skip reserved 4 bytes (offset 12–15)
    let mut reserved = [0u8; 4];
    reader.read_exact(&mut reserved)?;

    // Read XML header
    let mut xml = vec![0u8; header_length];
    reader.read_exact(&mut xml)?;

    let header = parse_header(&xml)?;

    Ok(XisfFile { header, reader })
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use flate2::Compression;
    use flate2::write::ZlibEncoder;
    use std::io::Cursor;
    use std::io::Write as _;

    use super::*;

    fn build_xisf(xml: &str, data_blocks: &[&[u8]]) -> Vec<u8> {
        let xml_bytes = xml.as_bytes();
        let header_length = xml_bytes.len() as u32;
        let mut out = Vec::new();
        out.extend_from_slice(XISF_SIGNATURE);
        out.extend_from_slice(&header_length.to_le_bytes());
        out.extend_from_slice(&[0u8; 4]);
        out.extend_from_slice(xml_bytes);
        for block in data_blocks {
            out.extend_from_slice(block);
        }
        out
    }

    /// Iteratively compute the data offset by stabilising the XML length.
    /// The XML contains the offset value itself, so its digit count can affect
    /// the string length — converges in at most 2 iterations.
    fn make_single_image_xml(size: usize) -> (String, u64) {
        let mut off = 0u64;
        loop {
            let xml = format!(
                r#"<?xml version="1.0"?><xisf version="1.0"><Image geometry="1:1:{size}" sampleFormat="UInt8" colorSpace="RGB" location="attachment:{off}:{size}"/></xisf>"#,
            );
            let next = (16 + xml.len()) as u64;
            if next == off {
                return (xml, off);
            }
            off = next;
        }
    }

    fn make_two_image_xml(sz0: usize, sz1: usize) -> (String, u64, u64) {
        let mut base = 0u64;
        loop {
            let off0 = base;
            let off1 = base + sz0 as u64;
            let xml = format!(
                r#"<?xml version="1.0"?><xisf version="1.0"><Image geometry="1:1:{sz0}" sampleFormat="UInt8" colorSpace="RGB" location="attachment:{off0}:{sz0}"/><Image geometry="1:1:{sz1}" sampleFormat="UInt8" colorSpace="RGB" location="attachment:{off1}:{sz1}"/></xisf>"#,
            );
            let next = (16 + xml.len()) as u64;
            if next == base {
                return (xml, off0, off1);
            }
            base = next;
        }
    }

    #[test]
    fn round_trip_minimal() {
        let pixel_data = vec![10u8, 20, 30];
        let (xml, _off) = make_single_image_xml(pixel_data.len());
        let raw = build_xisf(&xml, &[&pixel_data]);
        let mut xisf = open_from_reader(Cursor::new(raw)).unwrap();
        assert_eq!(xisf.image_count(), 1);
        assert_eq!(xisf.read_image_data(0).unwrap(), pixel_data);
    }

    #[test]
    fn invalid_signature() {
        let mut raw = build_xisf(r#"<?xml version="1.0"?><xisf version="1.0"/>"#, &[]);
        raw[0] = b'X';
        raw[1] = b'X';
        assert!(matches!(
            open_from_reader(Cursor::new(raw)),
            Err(XisfError::InvalidSignature)
        ));
    }

    #[test]
    fn inline_data_reading() {
        // base64 of [1, 2, 3] is "AQID"
        let xml = r#"<?xml version="1.0"?><xisf version="1.0"><Image geometry="1:1:3" sampleFormat="UInt8" colorSpace="RGB" location="inline:base64">AQID</Image></xisf>"#;
        let raw = build_xisf(xml, &[]);
        let mut xisf = open_from_reader(Cursor::new(raw)).unwrap();
        assert_eq!(xisf.image_count(), 1);
        assert_eq!(xisf.read_image_data(0).unwrap(), vec![1, 2, 3]);
    }

    #[test]
    fn multiple_images_separate_attachments() {
        let data0 = vec![11u8, 22];
        let data1 = vec![33u8, 44, 55];
        let (xml, _off0, _off1) = make_two_image_xml(data0.len(), data1.len());
        let raw = build_xisf(&xml, &[&data0, &data1]);
        let mut xisf = open_from_reader(Cursor::new(raw)).unwrap();
        assert_eq!(xisf.image_count(), 2);
        assert_eq!(xisf.read_image_data(0).unwrap(), data0);
        assert_eq!(xisf.read_image_data(1).unwrap(), data1);
    }

    #[test]
    fn out_of_range_index() {
        let xml = r#"<?xml version="1.0"?><xisf version="1.0"><Image geometry="1:1:1" sampleFormat="UInt8" colorSpace="Gray" location="inline:base64">AQ==</Image></xisf>"#;
        let raw = build_xisf(xml, &[]);
        let mut xisf = open_from_reader(Cursor::new(raw)).unwrap();
        assert!(xisf.read_image_data(1).is_err());
    }

    #[test]
    fn zlib_compressed_attachment() {
        let pixel_data: Vec<u8> = (0u8..=99).collect();
        let uncomp_size = pixel_data.len();

        let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&pixel_data).unwrap();
        let compressed = enc.finish().unwrap();
        let comp_size = compressed.len();

        let mut off = 0u64;
        let xml = loop {
            let candidate = format!(
                r#"<?xml version="1.0"?><xisf version="1.0"><Image geometry="100:1:1" sampleFormat="UInt8" colorSpace="Gray" location="attachment:{off}:{comp_size}" compression="zlib:{uncomp_size}"/></xisf>"#,
            );
            let next = (16 + candidate.len()) as u64;
            if next == off {
                break candidate;
            }
            off = next;
        };

        let raw = build_xisf(&xml, &[&compressed]);
        let mut xisf = open_from_reader(Cursor::new(raw)).unwrap();
        assert_eq!(xisf.read_image_data(0).unwrap(), pixel_data);
    }

    #[test]
    fn read_image_grayscale_uint16() {
        // 2x1 grayscale UInt16: values 256 and 512
        let samples: Vec<u16> = vec![256, 512];
        let raw_bytes: Vec<u8> = samples.iter().flat_map(|v| v.to_le_bytes()).collect();
        let size = raw_bytes.len();

        let (xml, _) = make_single_image_xml_fmt(size, "UInt16", "Gray", 2, 1, 1);
        let file = build_xisf(&xml, &[&raw_bytes]);
        let mut xisf = open_from_reader(Cursor::new(file)).unwrap();
        let img = xisf.read_image(0).unwrap();
        assert_eq!(img.geometry.width, 2);
        assert_eq!(img.color_space, crate::types::ColorSpace::Gray);
        assert_eq!(img.data.as_u16().unwrap(), &[256u16, 512]);
    }

    #[test]
    fn read_image_rgb_float32() {
        // 1x1 RGB Float32 planar: R=0.1, G=0.5, B=0.9
        let samples: Vec<f32> = vec![0.1, 0.5, 0.9];
        let raw_bytes: Vec<u8> = samples.iter().flat_map(|v| v.to_le_bytes()).collect();
        let size = raw_bytes.len();

        let (xml, _) = make_single_image_xml_fmt(size, "Float32", "RGB", 1, 1, 3);
        let file = build_xisf(&xml, &[&raw_bytes]);
        let mut xisf = open_from_reader(Cursor::new(file)).unwrap();
        let img = xisf.read_image(0).unwrap();
        let data = img.data.as_f32().unwrap();
        assert!((data[0] - 0.1f32).abs() < 1e-6);
        assert!((data[1] - 0.5f32).abs() < 1e-6);
        assert!((data[2] - 0.9f32).abs() < 1e-6);
    }

    #[test]
    fn read_all_images_multiple() {
        // Two 1x1 Gray UInt8 images
        let data0 = vec![42u8];
        let data1 = vec![99u8];
        let sz0 = data0.len();
        let sz1 = data1.len();

        let mut base = 0u64;
        let xml = loop {
            let off0 = base;
            let off1 = base + sz0 as u64;
            let candidate = format!(
                r#"<?xml version="1.0"?><xisf version="1.0"><Image geometry="1:1:1" sampleFormat="UInt8" colorSpace="Gray" location="attachment:{off0}:{sz0}"/><Image geometry="1:1:1" sampleFormat="UInt8" colorSpace="Gray" location="attachment:{off1}:{sz1}"/></xisf>"#,
            );
            let next = (16 + candidate.len()) as u64;
            if next == base {
                break candidate;
            }
            base = next;
        };
        let file = build_xisf(&xml, &[&data0, &data1]);
        let mut xisf = open_from_reader(Cursor::new(file)).unwrap();
        let images = xisf.read_all_images().unwrap();
        assert_eq!(images.len(), 2);
        assert_eq!(images[0].data.as_u8().unwrap(), &[42u8]);
        assert_eq!(images[1].data.as_u8().unwrap(), &[99u8]);
    }

    #[test]
    fn full_pipeline_inline_uint8() {
        // base64 of [7, 8, 9] = "BwgJ"
        let xml = r#"<?xml version="1.0"?><xisf version="1.0"><Image geometry="3:1:1" sampleFormat="UInt8" colorSpace="Gray" location="inline:base64">BwgJ</Image></xisf>"#;
        let file = build_xisf(xml, &[]);
        let mut xisf = open_from_reader(Cursor::new(file)).unwrap();
        let img = xisf.read_image(0).unwrap();
        assert_eq!(img.data.as_u8().unwrap(), &[7u8, 8, 9]);
    }

    fn make_single_image_xml_fmt(
        size: usize,
        fmt: &str,
        cs: &str,
        w: u32,
        h: u32,
        ch: u32,
    ) -> (String, u64) {
        let mut off = 0u64;
        loop {
            let xml = format!(
                r#"<?xml version="1.0"?><xisf version="1.0"><Image geometry="{w}:{h}:{ch}" sampleFormat="{fmt}" colorSpace="{cs}" location="attachment:{off}:{size}"/></xisf>"#,
            );
            let next = (16 + xml.len()) as u64;
            if next == off {
                return (xml, off);
            }
            off = next;
        }
    }

    // -- 7a: open_distributed tests --

    #[test]
    fn open_distributed_round_trip() {
        use std::io::Write as _;
        use tempfile::NamedTempFile;

        let pixel_data = vec![10u8, 20, 30];
        let size = pixel_data.len();

        // Build .xisb: just the raw pixel bytes (offset 0 in .xisb)
        let mut xisb_file = NamedTempFile::new().unwrap();
        xisb_file.write_all(&pixel_data).unwrap();
        xisb_file.flush().unwrap();

        // Build .xish: XISF header where attachment offset=0 (start of .xisb)
        let xml = format!(
            r#"<?xml version="1.0"?><xisf version="1.0"><Image geometry="1:1:{size}" sampleFormat="UInt8" colorSpace="RGB" location="attachment:0:{size}"/></xisf>"#
        );
        let xml_bytes = xml.as_bytes();
        let mut header_buf: Vec<u8> = Vec::new();
        header_buf.extend_from_slice(XISF_SIGNATURE);
        header_buf.extend_from_slice(&(xml_bytes.len() as u32).to_le_bytes());
        header_buf.extend_from_slice(&[0u8; 4]);
        header_buf.extend_from_slice(xml_bytes);
        let mut xish_file = NamedTempFile::new().unwrap();
        xish_file.write_all(&header_buf).unwrap();
        xish_file.flush().unwrap();

        let mut xisf = open_distributed(xish_file.path(), xisb_file.path()).unwrap();
        assert_eq!(xisf.image_count(), 1);
        assert_eq!(xisf.read_image_data(0).unwrap(), pixel_data);
    }

    #[test]
    fn open_distributed_bad_signature() {
        use std::io::Write as _;
        use tempfile::NamedTempFile;

        let mut xish_file = NamedTempFile::new().unwrap();
        xish_file
            .write_all(b"BADMAGIC\x00\x00\x00\x00\x00\x00\x00\x00")
            .unwrap();
        xish_file.flush().unwrap();
        let xisb_file = NamedTempFile::new().unwrap();

        assert!(matches!(
            open_distributed(xish_file.path(), xisb_file.path()),
            Err(XisfError::InvalidSignature)
        ));
    }
}
