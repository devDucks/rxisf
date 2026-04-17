use crate::error::{Result, XisfError};
use crate::types::SampleFormat;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageGeometry {
    pub width: u32,
    pub height: u32,
    pub channel_count: u32,
}

impl ImageGeometry {
    pub fn new(width: u32, height: u32, channel_count: u32) -> Result<Self> {
        if width == 0 || height == 0 || channel_count == 0 {
            return Err(XisfError::InvalidGeometry(
                "width, height, and channel_count must be non-zero".to_string(),
            ));
        }
        Ok(Self {
            width,
            height,
            channel_count,
        })
    }

    pub fn from_xisf_str(s: &str) -> Result<Self> {
        let parts: Vec<&str> = s.split(':').collect();
        if parts.len() != 3 {
            return Err(XisfError::InvalidGeometry(format!(
                "expected W:H:C, got {s:?}"
            )));
        }
        let parse = |v: &str, field: &str| {
            v.parse::<u32>()
                .map_err(|_| XisfError::InvalidGeometry(format!("invalid {field}: {v:?}")))
        };
        let width = parse(parts[0], "width")?;
        let height = parse(parts[1], "height")?;
        let channel_count = parse(parts[2], "channel_count")?;
        Self::new(width, height, channel_count)
    }

    pub fn to_xisf_string(self) -> String {
        format!("{}:{}:{}", self.width, self.height, self.channel_count)
    }

    pub fn pixel_count(self) -> u64 {
        self.width as u64 * self.height as u64
    }

    pub fn sample_count(self) -> u64 {
        self.pixel_count() * self.channel_count as u64
    }

    pub fn data_size(self, fmt: SampleFormat) -> u64 {
        self.sample_count() * fmt.bytes_per_sample() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_geometry() {
        let g = ImageGeometry::from_xisf_str("960:540:3").unwrap();
        assert_eq!(g.width, 960);
        assert_eq!(g.height, 540);
        assert_eq!(g.channel_count, 3);
    }

    #[test]
    fn geometry_round_trip() {
        let g = ImageGeometry::new(1920, 1080, 3).unwrap();
        let s = g.to_xisf_string();
        assert_eq!(ImageGeometry::from_xisf_str(&s).unwrap(), g);
    }

    #[test]
    fn pixel_count() {
        let g = ImageGeometry::from_xisf_str("960:540:3").unwrap();
        assert_eq!(g.pixel_count(), 960 * 540);
    }

    #[test]
    fn sample_count() {
        let g = ImageGeometry::from_xisf_str("960:540:3").unwrap();
        assert_eq!(g.sample_count(), 960 * 540 * 3);
    }

    #[test]
    fn data_size_float32() {
        let g = ImageGeometry::from_xisf_str("960:540:3").unwrap();
        assert_eq!(g.data_size(SampleFormat::Float32), 960 * 540 * 3 * 4);
    }

    #[test]
    fn data_size_uint16() {
        let g = ImageGeometry::from_xisf_str("100:100:1").unwrap();
        assert_eq!(g.data_size(SampleFormat::UInt16), 100 * 100 * 2);
    }

    #[test]
    fn invalid_geometry_zero() {
        assert!(ImageGeometry::from_xisf_str("0:540:3").is_err());
        assert!(ImageGeometry::new(0, 100, 1).is_err());
    }

    #[test]
    fn invalid_geometry_format() {
        assert!(ImageGeometry::from_xisf_str("960:540").is_err());
        assert!(ImageGeometry::from_xisf_str("abc:def:ghi").is_err());
    }
}
