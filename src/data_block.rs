use std::io::{Read, Seek, SeekFrom};

use crate::error::{Result, XisfError};
use crate::types::BlockLocation;

pub fn read_attachment<R: Read + Seek>(reader: &mut R, offset: u64, size: u64) -> Result<Vec<u8>> {
    reader.seek(SeekFrom::Start(offset))?;
    let mut buf = vec![0u8; size as usize];
    reader.read_exact(&mut buf)?;
    Ok(buf)
}

pub fn decode_inline(data: &[u8]) -> Vec<u8> {
    data.to_vec()
}

pub fn read_block<R: Read + Seek>(reader: &mut R, location: &BlockLocation) -> Result<Vec<u8>> {
    match location {
        BlockLocation::Attachment { offset, size } => read_attachment(reader, *offset, *size),
        BlockLocation::Inline(data) => Ok(decode_inline(data)),
        BlockLocation::Embedded => Err(XisfError::DataBlock(
            "embedded location must be resolved during header parsing".to_string(),
        )),
        BlockLocation::Url(url) => Err(XisfError::DataBlock(format!(
            "URL locations are not supported: {url}"
        ))),
        BlockLocation::Path(path) => Err(XisfError::DataBlock(format!(
            "path locations are not supported: {path}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    #[test]
    fn read_attachment_basic() {
        let data = b"hello world data block";
        let mut cursor = Cursor::new(data.to_vec());
        let result = read_attachment(&mut cursor, 6, 5).unwrap();
        assert_eq!(result, b"world");
    }

    #[test]
    fn read_attachment_at_start() {
        let data = vec![10u8, 20, 30, 40, 50];
        let mut cursor = Cursor::new(data.clone());
        let result = read_attachment(&mut cursor, 0, 5).unwrap();
        assert_eq!(result, data);
    }

    #[test]
    fn read_attachment_out_of_bounds() {
        let data = vec![1u8, 2, 3];
        let mut cursor = Cursor::new(data);
        assert!(read_attachment(&mut cursor, 0, 10).is_err());
    }

    #[test]
    fn decode_inline_returns_copy() {
        let data = vec![1u8, 2, 3, 4];
        assert_eq!(decode_inline(&data), data);
    }

    #[test]
    fn read_block_inline() {
        let data = vec![42u8, 43, 44];
        let mut cursor = Cursor::new(vec![]);
        let loc = BlockLocation::Inline(data.clone());
        assert_eq!(read_block(&mut cursor, &loc).unwrap(), data);
    }

    #[test]
    fn read_block_attachment() {
        let mut buf = vec![0u8; 16];
        buf[8] = 0xff;
        buf[9] = 0xfe;
        let mut cursor = Cursor::new(buf);
        let loc = BlockLocation::Attachment { offset: 8, size: 2 };
        assert_eq!(read_block(&mut cursor, &loc).unwrap(), vec![0xff, 0xfe]);
    }

    #[test]
    fn read_block_embedded_errors() {
        let mut cursor = Cursor::new(vec![]);
        assert!(read_block(&mut cursor, &BlockLocation::Embedded).is_err());
    }

    #[test]
    fn read_block_url_errors() {
        let mut cursor = Cursor::new(vec![]);
        assert!(
            read_block(
                &mut cursor,
                &BlockLocation::Url("http://example.com".to_string())
            )
            .is_err()
        );
    }
}
