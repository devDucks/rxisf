use crate::error::{Result, XisfError};
use crate::fits::FITSKeyword;
use crate::geometry::ImageGeometry;
use crate::header::ImageElement;
use crate::property::Property;
use crate::types::{ColorSpace, ImageType, PixelStorage, SampleFormat};

// ---------------------------------------------------------------------------
// PixelData
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum PixelData {
    UInt8(Vec<u8>),
    UInt16(Vec<u16>),
    UInt32(Vec<u32>),
    UInt64(Vec<u64>),
    Float32(Vec<f32>),
    Float64(Vec<f64>),
    /// Complex single-precision samples; each element is `(real, imag)`.
    Complex32(Vec<(f32, f32)>),
    /// Complex double-precision samples; each element is `(real, imag)`.
    Complex64(Vec<(f64, f64)>),
}

impl PixelData {
    pub fn as_u8(&self) -> Option<&[u8]> {
        if let Self::UInt8(v) = self {
            Some(v)
        } else {
            None
        }
    }

    pub fn as_u16(&self) -> Option<&[u16]> {
        if let Self::UInt16(v) = self {
            Some(v)
        } else {
            None
        }
    }

    pub fn as_u32(&self) -> Option<&[u32]> {
        if let Self::UInt32(v) = self {
            Some(v)
        } else {
            None
        }
    }

    pub fn as_u64(&self) -> Option<&[u64]> {
        if let Self::UInt64(v) = self {
            Some(v)
        } else {
            None
        }
    }

    pub fn as_f32(&self) -> Option<&[f32]> {
        if let Self::Float32(v) = self {
            Some(v)
        } else {
            None
        }
    }

    pub fn as_f64(&self) -> Option<&[f64]> {
        if let Self::Float64(v) = self {
            Some(v)
        } else {
            None
        }
    }

    pub fn as_complex32(&self) -> Option<&[(f32, f32)]> {
        if let Self::Complex32(v) = self {
            Some(v)
        } else {
            None
        }
    }

    pub fn as_complex64(&self) -> Option<&[(f64, f64)]> {
        if let Self::Complex64(v) = self {
            Some(v)
        } else {
            None
        }
    }

    pub fn len(&self) -> usize {
        match self {
            Self::UInt8(v) => v.len(),
            Self::UInt16(v) => v.len(),
            Self::UInt32(v) => v.len(),
            Self::UInt64(v) => v.len(),
            Self::Float32(v) => v.len(),
            Self::Float64(v) => v.len(),
            Self::Complex32(v) => v.len(),
            Self::Complex64(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

// ---------------------------------------------------------------------------
// XisfImage
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct XisfImage {
    pub geometry: ImageGeometry,
    pub sample_format: SampleFormat,
    pub color_space: ColorSpace,
    pub pixel_storage: PixelStorage,
    pub image_type: Option<ImageType>,
    pub bounds: Option<(f64, f64)>,
    pub data: PixelData,
    pub properties: Vec<Property>,
    pub fits_keywords: Vec<FITSKeyword>,
    pub thumbnail: Option<Box<ImageElement>>,
}

// ---------------------------------------------------------------------------
// 7f: Reserved property accessors
// ---------------------------------------------------------------------------

impl XisfImage {
    /// Look up a property by its XISF property ID.
    pub fn find_property(&self, id: &str) -> Option<&Property> {
        Property::find(&self.properties, id)
    }

    // -- XISF: namespace --

    pub fn xisf_author(&self) -> Option<&str> {
        self.find_property("XISF:Author")?.as_str()
    }

    pub fn xisf_brief_description(&self) -> Option<&str> {
        self.find_property("XISF:BriefDescription")?.as_str()
    }

    pub fn xisf_comment(&self) -> Option<&str> {
        self.find_property("XISF:Comment")?.as_str()
    }

    pub fn xisf_copyright(&self) -> Option<&str> {
        self.find_property("XISF:Copyright")?.as_str()
    }

    pub fn xisf_creation_time(&self) -> Option<&str> {
        self.find_property("XISF:CreationTime")?.as_str()
    }

    pub fn xisf_description(&self) -> Option<&str> {
        self.find_property("XISF:Description")?.as_str()
    }

    pub fn xisf_title(&self) -> Option<&str> {
        self.find_property("XISF:Title")?.as_str()
    }

    // -- Observer: namespace --

    pub fn observer_name(&self) -> Option<&str> {
        self.find_property("Observer:Name")?.as_str()
    }

    pub fn observer_email(&self) -> Option<&str> {
        self.find_property("Observer:Email")?.as_str()
    }

    pub fn observer_organization(&self) -> Option<&str> {
        self.find_property("Observer:Organization")?.as_str()
    }

    // -- Instrument: namespace --

    pub fn instrument_camera_name(&self) -> Option<&str> {
        self.find_property("Instrument:Camera:Name")?.as_str()
    }

    pub fn instrument_telescope_name(&self) -> Option<&str> {
        self.find_property("Instrument:Telescope:Name")?.as_str()
    }

    pub fn instrument_telescope_aperture(&self) -> Option<f64> {
        self.find_property("Instrument:Telescope:Aperture")?
            .as_f64()
    }

    pub fn instrument_telescope_focal_length(&self) -> Option<f64> {
        self.find_property("Instrument:Telescope:FocalLength")?
            .as_f64()
    }

    pub fn instrument_sensor_x_pixel_size(&self) -> Option<f64> {
        self.find_property("Instrument:Sensor:XPixelSize")?.as_f64()
    }

    pub fn instrument_sensor_y_pixel_size(&self) -> Option<f64> {
        self.find_property("Instrument:Sensor:YPixelSize")?.as_f64()
    }

    pub fn instrument_exposure_time(&self) -> Option<f64> {
        self.find_property("Instrument:ExposureTime")?.as_f64()
    }

    pub fn instrument_gain(&self) -> Option<f64> {
        self.find_property("Instrument:Gain")?.as_f64()
    }

    // -- Observation: namespace --

    pub fn observation_time_start(&self) -> Option<&str> {
        self.find_property("Observation:Time:Start")?.as_str()
    }

    pub fn observation_time_end(&self) -> Option<&str> {
        self.find_property("Observation:Time:End")?.as_str()
    }

    pub fn observation_center_ra(&self) -> Option<f64> {
        self.find_property("Observation:Center:RA")?.as_f64()
    }

    pub fn observation_center_dec(&self) -> Option<f64> {
        self.find_property("Observation:Center:Dec")?.as_f64()
    }

    pub fn observation_object_name(&self) -> Option<&str> {
        self.find_property("Observation:Object:Name")?.as_str()
    }
}

// ---------------------------------------------------------------------------
// Pixel decoding
// ---------------------------------------------------------------------------

pub fn decode_pixels(raw: &[u8], element: &ImageElement) -> Result<PixelData> {
    let bps = element.sample_format.bytes_per_sample();
    let expected = element.geometry.sample_count() as usize * bps;
    if raw.len() != expected {
        return Err(XisfError::InvalidGeometry(format!(
            "expected {expected} bytes for pixel data, got {}",
            raw.len()
        )));
    }

    let data = match element.sample_format {
        SampleFormat::UInt8 => PixelData::UInt8(raw.to_vec()),
        SampleFormat::UInt16 => {
            let samples = raw
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            PixelData::UInt16(samples)
        }
        SampleFormat::UInt32 => {
            let samples = raw
                .chunks_exact(4)
                .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect();
            PixelData::UInt32(samples)
        }
        SampleFormat::UInt64 => {
            let samples = raw
                .chunks_exact(8)
                .map(|c| u64::from_le_bytes(c.try_into().unwrap()))
                .collect();
            PixelData::UInt64(samples)
        }
        SampleFormat::Float32 => {
            let samples = raw
                .chunks_exact(4)
                .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect();
            PixelData::Float32(samples)
        }
        SampleFormat::Float64 => {
            let samples = raw
                .chunks_exact(8)
                .map(|c| f64::from_le_bytes(c.try_into().unwrap()))
                .collect();
            PixelData::Float64(samples)
        }
        SampleFormat::Complex32 => {
            let samples = raw
                .chunks_exact(8)
                .map(|c| {
                    let re = f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                    let im = f32::from_le_bytes([c[4], c[5], c[6], c[7]]);
                    (re, im)
                })
                .collect();
            PixelData::Complex32(samples)
        }
        SampleFormat::Complex64 => {
            let samples = raw
                .chunks_exact(16)
                .map(|c| {
                    let re = f64::from_le_bytes(c[..8].try_into().unwrap());
                    let im = f64::from_le_bytes(c[8..].try_into().unwrap());
                    (re, im)
                })
                .collect();
            PixelData::Complex64(samples)
        }
    };

    // Convert Normal (interleaved) storage to Planar
    if element.pixel_storage == PixelStorage::Normal {
        Ok(normal_to_planar(data, &element.geometry))
    } else {
        Ok(data)
    }
}

fn normal_to_planar(data: PixelData, geom: &ImageGeometry) -> PixelData {
    let channels = geom.channel_count as usize;
    let ppc = (geom.width * geom.height) as usize;

    match data {
        PixelData::UInt8(v) => PixelData::UInt8(interleaved_to_planar(v, channels, ppc)),
        PixelData::UInt16(v) => PixelData::UInt16(interleaved_to_planar(v, channels, ppc)),
        PixelData::UInt32(v) => PixelData::UInt32(interleaved_to_planar(v, channels, ppc)),
        PixelData::UInt64(v) => PixelData::UInt64(interleaved_to_planar(v, channels, ppc)),
        PixelData::Float32(v) => PixelData::Float32(interleaved_to_planar(v, channels, ppc)),
        PixelData::Float64(v) => PixelData::Float64(interleaved_to_planar(v, channels, ppc)),
        PixelData::Complex32(v) => PixelData::Complex32(interleaved_to_planar(v, channels, ppc)),
        PixelData::Complex64(v) => PixelData::Complex64(interleaved_to_planar(v, channels, ppc)),
    }
}

fn interleaved_to_planar<T: Copy + Default>(
    src: Vec<T>,
    channels: usize,
    pixels_per_channel: usize,
) -> Vec<T> {
    if channels <= 1 {
        return src;
    }
    let mut out = vec![T::default(); src.len()];
    for px in 0..pixels_per_channel {
        for ch in 0..channels {
            out[ch * pixels_per_channel + px] = src[px * channels + ch];
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::ImageGeometry;
    use crate::header::{ChecksumInfo, CompressionInfo, ImageElement, Resolution};
    use crate::types::{BlockLocation, ColorSpace, PixelStorage, SampleFormat};

    fn make_element(
        fmt: SampleFormat,
        cs: ColorSpace,
        w: u32,
        h: u32,
        ch: u32,
        storage: PixelStorage,
    ) -> ImageElement {
        ImageElement {
            geometry: ImageGeometry {
                width: w,
                height: h,
                channel_count: ch,
            },
            sample_format: fmt,
            color_space: cs,
            pixel_storage: storage,
            image_type: None,
            bounds: None,
            location: BlockLocation::Inline(vec![]),
            compression: None::<CompressionInfo>,
            checksum: None::<ChecksumInfo>,
            properties: vec![],
            fits_keywords: vec![],
            thumbnail: None,
            resolution: None::<Resolution>,
            icc_profile: None,
            rgb_working_space: None,
            display_function: None,
            cfa: None,
        }
    }

    #[test]
    fn decode_uint8() {
        let el = make_element(
            SampleFormat::UInt8,
            ColorSpace::Gray,
            3,
            1,
            1,
            PixelStorage::Planar,
        );
        let pd = decode_pixels(&[10, 20, 30], &el).unwrap();
        assert_eq!(pd.as_u8().unwrap(), &[10, 20, 30]);
    }

    #[test]
    fn decode_uint16_little_endian() {
        let el = make_element(
            SampleFormat::UInt16,
            ColorSpace::Gray,
            2,
            1,
            1,
            PixelStorage::Planar,
        );
        let raw = vec![0x01u8, 0x00, 0xFF, 0xFF];
        let pd = decode_pixels(&raw, &el).unwrap();
        assert_eq!(pd.as_u16().unwrap(), &[1, 65535]);
    }

    #[test]
    fn decode_float32_little_endian() {
        let el = make_element(
            SampleFormat::Float32,
            ColorSpace::Gray,
            1,
            1,
            1,
            PixelStorage::Planar,
        );
        let raw = 1.5f32.to_le_bytes().to_vec();
        let pd = decode_pixels(&raw, &el).unwrap();
        assert_eq!(pd.as_f32().unwrap(), &[1.5f32]);
    }

    #[test]
    fn decode_float64() {
        let el = make_element(
            SampleFormat::Float64,
            ColorSpace::Gray,
            1,
            1,
            1,
            PixelStorage::Planar,
        );
        let raw = 2.71828f64.to_le_bytes().to_vec();
        let pd = decode_pixels(&raw, &el).unwrap();
        assert!((pd.as_f64().unwrap()[0] - 2.71828).abs() < 1e-10);
    }

    #[test]
    fn decode_complex32() {
        let el = make_element(
            SampleFormat::Complex32,
            ColorSpace::Gray,
            1,
            1,
            1,
            PixelStorage::Planar,
        );
        let mut raw = Vec::new();
        raw.extend_from_slice(&1.0f32.to_le_bytes()); // real
        raw.extend_from_slice(&2.0f32.to_le_bytes()); // imag
        let pd = decode_pixels(&raw, &el).unwrap();
        let c = pd.as_complex32().unwrap();
        assert_eq!(c.len(), 1);
        assert!((c[0].0 - 1.0).abs() < 1e-6);
        assert!((c[0].1 - 2.0).abs() < 1e-6);
    }

    #[test]
    fn decode_complex64() {
        let el = make_element(
            SampleFormat::Complex64,
            ColorSpace::Gray,
            1,
            1,
            1,
            PixelStorage::Planar,
        );
        let mut raw = Vec::new();
        raw.extend_from_slice(&3.0f64.to_le_bytes());
        raw.extend_from_slice(&4.0f64.to_le_bytes());
        let pd = decode_pixels(&raw, &el).unwrap();
        let c = pd.as_complex64().unwrap();
        assert_eq!(c.len(), 1);
        assert!((c[0].0 - 3.0).abs() < 1e-10);
        assert!((c[0].1 - 4.0).abs() < 1e-10);
    }

    #[test]
    fn decode_wrong_length_errors() {
        let el = make_element(
            SampleFormat::UInt16,
            ColorSpace::Gray,
            3,
            1,
            1,
            PixelStorage::Planar,
        );
        assert!(decode_pixels(&[0u8; 5], &el).is_err());
    }

    #[test]
    fn normal_to_planar_conversion() {
        let el = make_element(
            SampleFormat::UInt8,
            ColorSpace::RGB,
            2,
            1,
            3,
            PixelStorage::Normal,
        );
        let raw = vec![1u8, 2, 3, 4, 5, 6];
        let pd = decode_pixels(&raw, &el).unwrap();
        assert_eq!(pd.as_u8().unwrap(), &[1, 4, 2, 5, 3, 6]);
    }

    #[test]
    fn planar_storage_unchanged() {
        let el = make_element(
            SampleFormat::UInt8,
            ColorSpace::RGB,
            2,
            1,
            3,
            PixelStorage::Planar,
        );
        let raw = vec![1u8, 2, 3, 4, 5, 6];
        let pd = decode_pixels(&raw, &el).unwrap();
        assert_eq!(pd.as_u8().unwrap(), &[1, 2, 3, 4, 5, 6]);
    }

    // -- 7f property accessor tests --

    fn make_image_with_props(props: Vec<Property>) -> XisfImage {
        XisfImage {
            geometry: ImageGeometry {
                width: 1,
                height: 1,
                channel_count: 1,
            },
            sample_format: SampleFormat::UInt8,
            color_space: ColorSpace::Gray,
            pixel_storage: PixelStorage::Planar,
            image_type: None,
            bounds: None,
            data: PixelData::UInt8(vec![0]),
            properties: props,
            fits_keywords: vec![],
            thumbnail: None,
        }
    }

    #[test]
    fn property_accessors_string() {
        use crate::property::{PropertyType, PropertyValue};
        let props = vec![
            Property {
                id: "XISF:Author".to_string(),
                type_: PropertyType::String,
                value: PropertyValue::String("Alice".to_string()),
                comment: None,
                format: None,
            },
            Property {
                id: "Observer:Name".to_string(),
                type_: PropertyType::String,
                value: PropertyValue::String("Bob".to_string()),
                comment: None,
                format: None,
            },
            Property {
                id: "Instrument:Camera:Name".to_string(),
                type_: PropertyType::String,
                value: PropertyValue::String("ASI2600".to_string()),
                comment: None,
                format: None,
            },
        ];
        let img = make_image_with_props(props);
        assert_eq!(img.xisf_author(), Some("Alice"));
        assert_eq!(img.observer_name(), Some("Bob"));
        assert_eq!(img.instrument_camera_name(), Some("ASI2600"));
        assert_eq!(img.xisf_description(), None);
    }

    #[test]
    fn property_accessors_numeric() {
        use crate::property::{PropertyType, PropertyValue};
        let props = vec![
            Property {
                id: "Instrument:ExposureTime".to_string(),
                type_: PropertyType::Float32,
                value: PropertyValue::Float32(300.0),
                comment: None,
                format: None,
            },
            Property {
                id: "Observation:Center:RA".to_string(),
                type_: PropertyType::Float64,
                value: PropertyValue::Float64(83.8221),
                comment: None,
                format: None,
            },
        ];
        let img = make_image_with_props(props);
        let exp = img.instrument_exposure_time().unwrap();
        assert!((exp - 300.0).abs() < 1e-3);
        let ra = img.observation_center_ra().unwrap();
        assert!((ra - 83.8221).abs() < 1e-6);
    }
}
