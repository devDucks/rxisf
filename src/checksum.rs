use sha1::Digest as _;

use crate::error::{Result, XisfError};
use crate::header::ChecksumInfo;
use crate::types::ChecksumAlgorithm;

pub fn compute(data: &[u8], algorithm: ChecksumAlgorithm) -> String {
    match algorithm {
        ChecksumAlgorithm::Sha1 => bytes_to_hex(&sha1::Sha1::digest(data)),
        ChecksumAlgorithm::Sha256 => bytes_to_hex(&sha2::Sha256::digest(data)),
        ChecksumAlgorithm::Sha512 => bytes_to_hex(&sha2::Sha512::digest(data)),
        ChecksumAlgorithm::Sha3_256 => bytes_to_hex(&sha3::Sha3_256::digest(data)),
        ChecksumAlgorithm::Sha3_512 => bytes_to_hex(&sha3::Sha3_512::digest(data)),
    }
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn verify(data: &[u8], info: &ChecksumInfo) -> Result<()> {
    let expected = info.value.to_lowercase();
    let actual = compute(data, info.algorithm);
    if actual == expected {
        Ok(())
    } else {
        Err(XisfError::ChecksumMismatch)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::header::ChecksumInfo;
    use crate::types::ChecksumAlgorithm;

    #[test]
    fn sha256_known_digest() {
        // NIST test vector: SHA-256("abc")
        let digest = compute(b"abc", ChecksumAlgorithm::Sha256);
        assert_eq!(
            digest,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn sha1_known_digest() {
        let digest = compute(b"abc", ChecksumAlgorithm::Sha1);
        assert_eq!(digest, "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn verify_success() {
        let data = b"hello";
        let alg = ChecksumAlgorithm::Sha256;
        let value = compute(data, alg);
        let info = ChecksumInfo {
            algorithm: alg,
            value,
        };
        assert!(verify(data, &info).is_ok());
    }

    #[test]
    fn verify_mismatch() {
        let info = ChecksumInfo {
            algorithm: ChecksumAlgorithm::Sha256,
            value: "deadbeef".to_string(),
        };
        assert!(matches!(
            verify(b"hello", &info),
            Err(XisfError::ChecksumMismatch)
        ));
    }

    #[test]
    fn verify_case_insensitive() {
        let data = b"test";
        let alg = ChecksumAlgorithm::Sha256;
        let value = compute(data, alg).to_uppercase();
        let info = ChecksumInfo {
            algorithm: alg,
            value,
        };
        assert!(verify(data, &info).is_ok());
    }
}
