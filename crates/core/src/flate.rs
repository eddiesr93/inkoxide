//! Flate (zlib) compression, for the PDF writer and for the image
//! decoder, which keeps decoded samples compressed. Neither depends on the
//! other for it.

use std::io::Read as _;

use flate2::read::ZlibDecoder;
use sirocco::deflate::Level;
use sirocco::Format;

/// Level for embedded objects (font programs, image samples, SVG forms):
/// fonts and images are compressed once and cached, so favour size.
pub(crate) const LEVEL: u32 = 6;

/// `data` as a zlib stream, at `level` from 0 (stored) to 9.
#[expect(
    clippy::unnecessary_wraps,
    reason = "its callers report a compressor that can fail"
)]
pub(crate) fn deflate(data: &[u8], level: u32) -> std::io::Result<Vec<u8>> {
    Ok(sirocco::compress(
        Format::Zlib,
        Level::new(level.min(9) as u8),
        data,
    ))
}

/// The `len` bytes `data` holds, which [`deflate`] compressed: data that
/// holds another length is an error.
pub(crate) fn inflate(data: &[u8], len: usize) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(len);
    ZlibDecoder::new(data)
        .take(len as u64 + 1)
        .read_to_end(&mut out)?;
    if out.len() == len {
        Ok(out)
    } else {
        Err(std::io::Error::other(format!(
            "{} bytes where {len} were compressed",
            out.len()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::{deflate, inflate, LEVEL};

    /// Data inflates only to the length it was compressed at: shorter is
    /// an error, and so is longer, which stops one byte past that length.
    #[test]
    fn inflate_takes_exactly_the_compressed_length() {
        let data = vec![7u8; 10_000];
        let packed = deflate(&data, LEVEL).unwrap();
        assert_eq!(inflate(&packed, data.len()).unwrap(), data);
        let short = inflate(&packed, 10_001).unwrap_err();
        assert!(
            short.to_string().contains("10000 bytes where 10001"),
            "{short}"
        );
        let long = inflate(&packed, 10).unwrap_err();
        assert!(long.to_string().contains("11 bytes where 10"), "{long}");
    }
}
