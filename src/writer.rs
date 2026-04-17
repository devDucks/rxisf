use std::fs::File;
use std::io::{Seek, Write};
use std::path::Path;

use crate::checksum::compute as compute_checksum;
use crate::compression::compress;
use crate::error::Result;
use crate::fits::FITSKeyword;
use crate::header::{ChecksumInfo, CompressionInfo, ImageElement, XisfHeader, write_header};
use crate::image::{PixelData, XisfImage};
use crate::property::Property;
use crate::reader::XISF_SIGNATURE;
use crate::types::{BlockLocation, ChecksumAlgorithm, CompressionCodec};

pub struct XisfWriter {
    images: Vec<XisfImage>,
    compression: Option<CompressionCodec>,
    checksum_algorithm: Option<ChecksumAlgorithm>,
    properties: Vec<Property>,
    fits_keywords: Vec<FITSKeyword>,
}

impl XisfWriter {
    pub fn new() -> Self {
        Self {
            images: Vec::new(),
            compression: None,
            checksum_algorithm: None,
            properties: Vec::new(),
            fits_keywords: Vec::new(),
        }
    }

    pub fn add_image(mut self, image: XisfImage) -> Self {
        self.images.push(image);
        self
    }

    pub fn set_compression(mut self, codec: CompressionCodec) -> Self {
        self.compression = Some(codec);
        self
    }

    pub fn set_checksum(mut self, algorithm: ChecksumAlgorithm) -> Self {
        self.checksum_algorithm = Some(algorithm);
        self
    }

    pub fn add_property(mut self, prop: Property) -> Self {
        self.properties.push(prop);
        self
    }

    pub fn add_fits_keyword(mut self, kw: FITSKeyword) -> Self {
        self.fits_keywords.push(kw);
        self
    }

    pub fn write_to(&self, mut writer: impl Write + Seek) -> Result<()> {
        // Encode each image's pixels to raw LE bytes
        let encoded: Vec<Vec<u8>> = self
            .images
            .iter()
            .map(|img| encode_pixels(&img.data))
            .collect();

        // Optionally compress
        let (blocks, comp_infos): (Vec<_>, Vec<_>) = encoded
            .iter()
            .map(|raw| -> Result<(Vec<u8>, Option<CompressionInfo>)> {
                if let Some(ref codec) = self.compression {
                    let (compressed, uncompressed_size) = compress(raw, codec)?;
                    Ok((
                        compressed,
                        Some(CompressionInfo {
                            codec: codec.clone(),
                            uncompressed_size,
                            subblocks: vec![],
                        }),
                    ))
                } else {
                    Ok((raw.clone(), None))
                }
            })
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .unzip();

        // Compute checksums on stored (possibly compressed) bytes
        let cs_infos: Vec<Option<ChecksumInfo>> = blocks
            .iter()
            .map(|block| {
                self.checksum_algorithm.map(|alg| ChecksumInfo {
                    algorithm: alg,
                    value: compute_checksum(block, alg),
                })
            })
            .collect();

        let sizes: Vec<u64> = blocks.iter().map(|b| b.len() as u64).collect();

        // Two-pass: iterate until XML length stabilises
        let (xml_bytes, _offsets) = self.compute_xml_and_offsets(&sizes, &comp_infos, &cs_infos)?;

        let header_length = xml_bytes.len() as u32;

        writer.write_all(XISF_SIGNATURE)?;
        writer.write_all(&header_length.to_le_bytes())?;
        writer.write_all(&[0u8; 4])?;
        writer.write_all(&xml_bytes)?;

        if !blocks.is_empty() {
            let current = 16 + xml_bytes.len();
            let aligned = align_up(current, 4096);
            let pad = aligned - current;
            if pad > 0 {
                writer.write_all(&vec![0u8; pad])?;
            }
            for block in &blocks {
                writer.write_all(block)?;
            }
        }

        Ok(())
    }

    pub fn write_to_file(&self, path: impl AsRef<Path>) -> Result<()> {
        let file = File::create(path.as_ref())?;
        self.write_to(file)
    }

    fn compute_xml_and_offsets(
        &self,
        sizes: &[u64],
        comp_infos: &[Option<CompressionInfo>],
        cs_infos: &[Option<ChecksumInfo>],
    ) -> Result<(Vec<u8>, Vec<u64>)> {
        let mut xml_len: usize = 0;
        loop {
            let data_start = align_up(16 + xml_len, 4096);
            let offsets = compute_offsets(data_start as u64, sizes);
            let header = self.build_header(&offsets, sizes, comp_infos, cs_infos);
            let xml_bytes = write_header(&header)?;
            if xml_bytes.len() == xml_len {
                return Ok((xml_bytes, offsets));
            }
            xml_len = xml_bytes.len();
        }
    }

    fn build_header(
        &self,
        offsets: &[u64],
        sizes: &[u64],
        comp_infos: &[Option<CompressionInfo>],
        cs_infos: &[Option<ChecksumInfo>],
    ) -> XisfHeader {
        let images = self
            .images
            .iter()
            .enumerate()
            .map(|(i, img)| ImageElement {
                geometry: img.geometry,
                sample_format: img.sample_format,
                color_space: img.color_space,
                pixel_storage: img.pixel_storage,
                image_type: img.image_type,
                bounds: img.bounds,
                location: BlockLocation::Attachment {
                    offset: offsets[i],
                    size: sizes[i],
                },
                compression: comp_infos[i].clone(),
                checksum: cs_infos[i].clone(),
                properties: img.properties.clone(),
                fits_keywords: img.fits_keywords.clone(),
                thumbnail: img.thumbnail.clone(),
                resolution: None,
                icc_profile: None,
                rgb_working_space: None,
                display_function: None,
                cfa: None,
            })
            .collect();

        XisfHeader {
            images,
            properties: self.properties.clone(),
            fits_keywords: self.fits_keywords.clone(),
            references: vec![],
        }
    }
}

impl Default for XisfWriter {
    fn default() -> Self {
        Self::new()
    }
}

pub fn encode_pixels(data: &PixelData) -> Vec<u8> {
    match data {
        PixelData::UInt8(v) => v.clone(),
        PixelData::UInt16(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(),
        PixelData::UInt32(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(),
        PixelData::UInt64(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(),
        PixelData::Float32(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(),
        PixelData::Float64(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(),
        PixelData::Complex32(v) => v
            .iter()
            .flat_map(|(re, im)| re.to_le_bytes().into_iter().chain(im.to_le_bytes()))
            .collect(),
        PixelData::Complex64(v) => v
            .iter()
            .flat_map(|(re, im)| re.to_le_bytes().into_iter().chain(im.to_le_bytes()))
            .collect(),
    }
}

fn align_up(val: usize, align: usize) -> usize {
    (val + align - 1) / align * align
}

fn compute_offsets(data_start: u64, sizes: &[u64]) -> Vec<u64> {
    let mut offsets = Vec::with_capacity(sizes.len());
    let mut off = data_start;
    for &size in sizes {
        offsets.push(off);
        off += size;
    }
    offsets
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::geometry::ImageGeometry;
    use crate::reader::open_from_reader;
    use crate::types::{ColorSpace, PixelStorage, SampleFormat};

    fn make_gray_uint8(pixels: Vec<u8>, w: u32, h: u32) -> XisfImage {
        XisfImage {
            geometry: ImageGeometry {
                width: w,
                height: h,
                channel_count: 1,
            },
            sample_format: SampleFormat::UInt8,
            color_space: ColorSpace::Gray,
            pixel_storage: PixelStorage::Planar,
            image_type: None,
            bounds: None,
            data: PixelData::UInt8(pixels),
            properties: vec![],
            fits_keywords: vec![],
            thumbnail: None,
        }
    }

    fn make_rgb_float32(pixels: Vec<f32>, w: u32, h: u32) -> XisfImage {
        XisfImage {
            geometry: ImageGeometry {
                width: w,
                height: h,
                channel_count: 3,
            },
            sample_format: SampleFormat::Float32,
            color_space: ColorSpace::RGB,
            pixel_storage: PixelStorage::Planar,
            image_type: None,
            bounds: None,
            data: PixelData::Float32(pixels),
            properties: vec![],
            fits_keywords: vec![],
            thumbnail: None,
        }
    }

    fn round_trip(writer: XisfWriter) -> Vec<XisfImage> {
        let mut buf = Cursor::new(Vec::new());
        writer.write_to(&mut buf).unwrap();
        buf.set_position(0);
        let mut xisf = open_from_reader(buf).unwrap();
        xisf.read_all_images().unwrap()
    }

    #[test]
    fn round_trip_uint8_gray() {
        let pixels = vec![10u8, 20, 30, 40];
        let img = make_gray_uint8(pixels.clone(), 4, 1);
        let images = round_trip(XisfWriter::new().add_image(img));
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].data.as_u8().unwrap(), pixels.as_slice());
    }

    #[test]
    fn round_trip_uint16_rgb() {
        let pixels: Vec<u16> = vec![100, 200, 300, 400, 500, 600];
        let img = XisfImage {
            geometry: ImageGeometry {
                width: 2,
                height: 1,
                channel_count: 3,
            },
            sample_format: SampleFormat::UInt16,
            color_space: ColorSpace::RGB,
            pixel_storage: PixelStorage::Planar,
            image_type: None,
            bounds: None,
            data: PixelData::UInt16(pixels.clone()),
            properties: vec![],
            fits_keywords: vec![],
            thumbnail: None,
        };
        let images = round_trip(XisfWriter::new().add_image(img));
        assert_eq!(images[0].data.as_u16().unwrap(), pixels.as_slice());
    }

    #[test]
    fn round_trip_float32_rgb() {
        let pixels: Vec<f32> = vec![0.1, 0.5, 0.9, 0.2, 0.6, 0.8];
        let img = make_rgb_float32(pixels.clone(), 2, 1);
        let images = round_trip(XisfWriter::new().add_image(img));
        let got = images[0].data.as_f32().unwrap();
        for (a, b) in got.iter().zip(pixels.iter()) {
            assert!((a - b).abs() < 1e-6, "{a} != {b}");
        }
    }

    #[test]
    fn round_trip_zlib_compression() {
        let pixels: Vec<u8> = (0u8..100).collect();
        let img = make_gray_uint8(pixels.clone(), 100, 1);
        let images = round_trip(
            XisfWriter::new()
                .add_image(img)
                .set_compression(CompressionCodec::Zlib),
        );
        assert_eq!(images[0].data.as_u8().unwrap(), pixels.as_slice());
    }

    #[test]
    fn round_trip_sha256_checksum() {
        let pixels = vec![1u8, 2, 3, 4, 5];
        let img = make_gray_uint8(pixels.clone(), 5, 1);
        let images = round_trip(
            XisfWriter::new()
                .add_image(img)
                .set_checksum(ChecksumAlgorithm::Sha256),
        );
        assert_eq!(images[0].data.as_u8().unwrap(), pixels.as_slice());
    }

    #[test]
    fn round_trip_properties_and_fits() {
        use crate::fits::FITSKeyword;
        use crate::property::{Property, PropertyType, PropertyValue};

        let pixels = vec![42u8];
        let mut img = make_gray_uint8(pixels, 1, 1);
        img.properties.push(Property {
            id: "Test:Value".to_string(),
            type_: PropertyType::UInt16,
            value: PropertyValue::UInt16(999),
            comment: None,
            format: None,
        });
        img.fits_keywords.push(FITSKeyword {
            name: "OBJECT".to_string(),
            value: "'M31'".to_string(),
            comment: "Target".to_string(),
        });
        let images = round_trip(XisfWriter::new().add_image(img));
        assert_eq!(images[0].properties[0].value, PropertyValue::UInt16(999));
        assert_eq!(images[0].fits_keywords[0].name, "OBJECT");
    }

    #[test]
    fn round_trip_multiple_images() {
        let img0 = make_gray_uint8(vec![1u8, 2], 2, 1);
        let img1 = make_gray_uint8(vec![3u8, 4, 5], 3, 1);
        let images = round_trip(XisfWriter::new().add_image(img0).add_image(img1));
        assert_eq!(images.len(), 2);
        assert_eq!(images[0].data.as_u8().unwrap(), &[1u8, 2]);
        assert_eq!(images[1].data.as_u8().unwrap(), &[3u8, 4, 5]);
    }

    #[test]
    fn binary_structure_signature_and_header_length() {
        let img = make_gray_uint8(vec![0u8], 1, 1);
        let mut buf = Cursor::new(Vec::new());
        XisfWriter::new().add_image(img).write_to(&mut buf).unwrap();
        let bytes = buf.into_inner();
        assert_eq!(&bytes[..8], b"XISF0100");
        let header_length = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        assert!(header_length > 0);
        assert_eq!(bytes[12..16], [0u8; 4]);
        // XML starts at byte 16 and should be well-formed
        let xml = &bytes[16..16 + header_length];
        assert!(xml.starts_with(b"<?xml"));
    }
}
