use crate::error::{Result, XisfError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleFormat {
    UInt8,
    UInt16,
    UInt32,
    UInt64,
    Float32,
    Float64,
    Complex32,
    Complex64,
}

impl SampleFormat {
    pub fn from_xisf_str(s: &str) -> Result<Self> {
        match s {
            "UInt8" => Ok(Self::UInt8),
            "UInt16" => Ok(Self::UInt16),
            "UInt32" => Ok(Self::UInt32),
            "UInt64" => Ok(Self::UInt64),
            "Float32" => Ok(Self::Float32),
            "Float64" => Ok(Self::Float64),
            "Complex32" => Ok(Self::Complex32),
            "Complex64" => Ok(Self::Complex64),
            other => Err(XisfError::UnsupportedSampleFormat(other.to_string())),
        }
    }

    pub fn as_xisf_str(self) -> &'static str {
        match self {
            Self::UInt8 => "UInt8",
            Self::UInt16 => "UInt16",
            Self::UInt32 => "UInt32",
            Self::UInt64 => "UInt64",
            Self::Float32 => "Float32",
            Self::Float64 => "Float64",
            Self::Complex32 => "Complex32",
            Self::Complex64 => "Complex64",
        }
    }

    pub fn bytes_per_sample(self) -> usize {
        match self {
            Self::UInt8 => 1,
            Self::UInt16 => 2,
            Self::UInt32 => 4,
            Self::UInt64 => 8,
            Self::Float32 => 4,
            Self::Float64 => 8,
            Self::Complex32 => 8,
            Self::Complex64 => 16,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSpace {
    Gray,
    RGB,
    CIELab,
}

impl ColorSpace {
    pub fn from_xisf_str(s: &str) -> Result<Self> {
        match s {
            "Gray" => Ok(Self::Gray),
            "RGB" => Ok(Self::RGB),
            "CIELab" => Ok(Self::CIELab),
            other => Err(XisfError::UnsupportedColorSpace(other.to_string())),
        }
    }

    pub fn as_xisf_str(self) -> &'static str {
        match self {
            Self::Gray => "Gray",
            Self::RGB => "RGB",
            Self::CIELab => "CIELab",
        }
    }

    pub fn nominal_channels(self) -> u32 {
        match self {
            Self::Gray => 1,
            Self::RGB => 3,
            Self::CIELab => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PixelStorage {
    #[default]
    Planar,
    Normal,
}

impl PixelStorage {
    pub fn from_xisf_str(s: &str) -> Result<Self> {
        match s {
            "Planar" => Ok(Self::Planar),
            "Normal" => Ok(Self::Normal),
            other => Err(XisfError::InvalidHeader(format!(
                "unknown pixel storage: {other}"
            ))),
        }
    }

    pub fn as_xisf_str(self) -> &'static str {
        match self {
            Self::Planar => "Planar",
            Self::Normal => "Normal",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageType {
    Bias,
    Dark,
    Flat,
    Light,
    MasterBias,
    MasterDark,
    MasterFlat,
    MasterLight,
    DefectMap,
    RejectionMapHigh,
    RejectionMapLow,
    SlopeMap,
    WeightMap,
}

impl ImageType {
    pub fn from_xisf_str(s: &str) -> Result<Self> {
        match s {
            "Bias" => Ok(Self::Bias),
            "Dark" => Ok(Self::Dark),
            "Flat" => Ok(Self::Flat),
            "Light" => Ok(Self::Light),
            "MasterBias" => Ok(Self::MasterBias),
            "MasterDark" => Ok(Self::MasterDark),
            "MasterFlat" => Ok(Self::MasterFlat),
            "MasterLight" => Ok(Self::MasterLight),
            "DefectMap" => Ok(Self::DefectMap),
            "RejectionMapHigh" => Ok(Self::RejectionMapHigh),
            "RejectionMapLow" => Ok(Self::RejectionMapLow),
            "SlopeMap" => Ok(Self::SlopeMap),
            "WeightMap" => Ok(Self::WeightMap),
            other => Err(XisfError::InvalidHeader(format!(
                "unknown image type: {other}"
            ))),
        }
    }

    pub fn as_xisf_str(self) -> &'static str {
        match self {
            Self::Bias => "Bias",
            Self::Dark => "Dark",
            Self::Flat => "Flat",
            Self::Light => "Light",
            Self::MasterBias => "MasterBias",
            Self::MasterDark => "MasterDark",
            Self::MasterFlat => "MasterFlat",
            Self::MasterLight => "MasterLight",
            Self::DefectMap => "DefectMap",
            Self::RejectionMapHigh => "RejectionMapHigh",
            Self::RejectionMapLow => "RejectionMapLow",
            Self::SlopeMap => "SlopeMap",
            Self::WeightMap => "WeightMap",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BlockLocation {
    Inline(Vec<u8>),
    Embedded,
    Attachment { offset: u64, size: u64 },
    Url(String),
    Path(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataEncoding {
    Base64,
    Hex,
}

impl DataEncoding {
    pub fn from_xisf_str(s: &str) -> Result<Self> {
        match s {
            "base64" => Ok(Self::Base64),
            "hex" => Ok(Self::Hex),
            other => Err(XisfError::InvalidHeader(format!(
                "unknown data encoding: {other}"
            ))),
        }
    }

    pub fn as_xisf_str(self) -> &'static str {
        match self {
            Self::Base64 => "base64",
            Self::Hex => "hex",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompressionCodec {
    Zlib,
    ZlibSh { item_size: u32 },
    Lz4,
    Lz4Sh { item_size: u32 },
    Lz4Hc,
    Lz4HcSh { item_size: u32 },
}

impl CompressionCodec {
    /// Parse a bare codec name (without item-size suffix).
    /// +sh variants carry item_size from the compression attribute, not the codec name.
    pub fn from_xisf_str(s: &str) -> Result<Self> {
        match s {
            "zlib" => Ok(Self::Zlib),
            "lz4" => Ok(Self::Lz4),
            "lz4hc" => Ok(Self::Lz4Hc),
            other => Err(XisfError::UnsupportedCompression(other.to_string())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecksumAlgorithm {
    Sha1,
    Sha256,
    Sha512,
    Sha3_256,
    Sha3_512,
}

impl ChecksumAlgorithm {
    pub fn from_xisf_str(s: &str) -> Result<Self> {
        match s {
            "sha-1" | "sha1" => Ok(Self::Sha1),
            "sha-256" | "sha256" => Ok(Self::Sha256),
            "sha-512" | "sha512" => Ok(Self::Sha512),
            "sha3-256" => Ok(Self::Sha3_256),
            "sha3-512" => Ok(Self::Sha3_512),
            other => Err(XisfError::InvalidHeader(format!(
                "unknown checksum algorithm: {other}"
            ))),
        }
    }

    pub fn as_xisf_str(self) -> &'static str {
        match self {
            Self::Sha1 => "sha-1",
            Self::Sha256 => "sha-256",
            Self::Sha512 => "sha-512",
            Self::Sha3_256 => "sha3-256",
            Self::Sha3_512 => "sha3-512",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_format_round_trip() {
        let formats = [
            SampleFormat::UInt8,
            SampleFormat::UInt16,
            SampleFormat::UInt32,
            SampleFormat::UInt64,
            SampleFormat::Float32,
            SampleFormat::Float64,
            SampleFormat::Complex32,
            SampleFormat::Complex64,
        ];
        for fmt in formats {
            assert_eq!(SampleFormat::from_xisf_str(fmt.as_xisf_str()).unwrap(), fmt);
        }
    }

    #[test]
    fn sample_format_bytes_per_sample() {
        assert_eq!(SampleFormat::UInt8.bytes_per_sample(), 1);
        assert_eq!(SampleFormat::UInt16.bytes_per_sample(), 2);
        assert_eq!(SampleFormat::UInt32.bytes_per_sample(), 4);
        assert_eq!(SampleFormat::UInt64.bytes_per_sample(), 8);
        assert_eq!(SampleFormat::Float32.bytes_per_sample(), 4);
        assert_eq!(SampleFormat::Float64.bytes_per_sample(), 8);
        assert_eq!(SampleFormat::Complex32.bytes_per_sample(), 8);
        assert_eq!(SampleFormat::Complex64.bytes_per_sample(), 16);
    }

    #[test]
    fn sample_format_invalid() {
        assert!(SampleFormat::from_xisf_str("Float16").is_err());
        assert!(SampleFormat::from_xisf_str("").is_err());
    }

    #[test]
    fn color_space_round_trip() {
        let spaces = [ColorSpace::Gray, ColorSpace::RGB, ColorSpace::CIELab];
        for cs in spaces {
            assert_eq!(ColorSpace::from_xisf_str(cs.as_xisf_str()).unwrap(), cs);
        }
    }

    #[test]
    fn color_space_nominal_channels() {
        assert_eq!(ColorSpace::Gray.nominal_channels(), 1);
        assert_eq!(ColorSpace::RGB.nominal_channels(), 3);
        assert_eq!(ColorSpace::CIELab.nominal_channels(), 3);
    }

    #[test]
    fn color_space_invalid() {
        assert!(ColorSpace::from_xisf_str("CMYK").is_err());
    }
}
