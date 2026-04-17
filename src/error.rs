use thiserror::Error;

#[derive(Debug, Error)]
pub enum XisfError {
    #[error("invalid XISF signature")]
    InvalidSignature,
    #[error("invalid header: {0}")]
    InvalidHeader(String),
    #[error("unsupported sample format: {0}")]
    UnsupportedSampleFormat(String),
    #[error("unsupported color space: {0}")]
    UnsupportedColorSpace(String),
    #[error("unsupported compression: {0}")]
    UnsupportedCompression(String),
    #[error("checksum mismatch")]
    ChecksumMismatch,
    #[error("invalid geometry: {0}")]
    InvalidGeometry(String),
    #[error("invalid property: {0}")]
    InvalidProperty(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("XML error: {0}")]
    Xml(#[from] quick_xml::Error),
    #[error("data block error: {0}")]
    DataBlock(String),
    #[error("decompression error: {0}")]
    Decompression(String),
}

pub type Result<T> = std::result::Result<T, XisfError>;
