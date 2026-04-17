pub mod checksum;
pub mod colorspace;
pub mod compression;
pub mod data_block;
pub mod display;
pub mod error;
pub mod fits;
pub mod geometry;
pub mod header;
pub mod image;
pub mod property;
pub mod reader;
pub mod types;
pub mod writer;

pub use colorspace::{lab_to_rgb, rgb_to_lab};
pub use display::{ColorFilterArray, DisplayFunction};
pub use error::{Result, XisfError};
pub use fits::FITSKeyword;
pub use geometry::ImageGeometry;
pub use image::{PixelData, XisfImage};
pub use property::{Property, PropertyType, PropertyValue};
pub use types::{
    BlockLocation, ChecksumAlgorithm, ColorSpace, CompressionCodec, DataEncoding, ImageType,
    PixelStorage, SampleFormat,
};
pub use writer::{XisfWriter, encode_pixels};
