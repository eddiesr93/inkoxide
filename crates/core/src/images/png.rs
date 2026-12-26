//! PNG images, decoded to 8-bit planes: the chunks and the filters are
//! read here, on the inflate the engine has already, for a fraction of the
//! code of a general decoder.
//!
//! The probe ([`super::probe`]) bounds the pixels before this runs, and the
//! data inflates only to the size the header asks for.

use std::io::Read as _;

use flate2::read::DeflateDecoder;

use super::decode::RawColor;

/// The samples of an image, 8 bits each.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Planes {
    pub width: u32,
    pub height: u32,
    pub color: RawColor,
    /// Without alpha.
    pub samples: Vec<u8>,
    /// `None` when every pixel is opaque.
    pub alpha: Option<Vec<u8>>,
}

/// The first column and row of each pass of an interlaced image, and the
/// steps between its columns and its rows.
const ADAM7: [[usize; 4]; 7] = [
    [0, 0, 8, 8],
    [4, 0, 8, 8],
    [0, 4, 4, 8],
    [2, 0, 4, 4],
    [0, 2, 2, 4],
    [1, 0, 2, 2],
    [0, 1, 1, 2],
];

/// How the header stores pixels.
#[derive(Clone, Copy)]
struct Header {
    width: usize,
    height: usize,
    /// Bits of a sample.
    depth: usize,
    /// Samples of a pixel, alpha included.
    channels: usize,
    indexed: bool,
    interlaced: bool,
}

impl Header {
    fn read(data: &[u8]) -> Result<Self, String> {
        let &[a, b, c, d, e, f, g, h, depth, color, compression, filter, interlace] = data else {
            return Err("its header is malformed".into());
        };
        let channels = match (color, depth) {
            (0, 1 | 2 | 4 | 8 | 16) | (3, 1 | 2 | 4 | 8) => 1,
            (2, 8 | 16) => 3,
            (4, 8 | 16) => 2,
            (6, 8 | 16) => 4,
            _ => return Err(format!("colour type {color} has no bit depth {depth}")),
        };
        let (width, height) = (
            u32::from_be_bytes([a, b, c, d]) as usize,
            u32::from_be_bytes([e, f, g, h]) as usize,
        );
        if width == 0 || height == 0 || compression != 0 || filter != 0 || interlace > 1 {
            return Err("its header is malformed".into());
        }
        Ok(Self {
            width,
            height,
            depth: depth.into(),
            channels,
            indexed: color == 3,
            interlaced: interlace == 1,
        })
    }

    /// The bytes of a row of `width` pixels, without its filter.
    fn row(self, width: usize) -> usize {
        (width * self.channels * self.depth).div_ceil(8)
    }

    /// The passes of the image: where each starts, its steps, and its size.
    fn passes(self) -> impl Iterator<Item = ([usize; 4], usize, usize)> {
        let passes = if self.interlaced {
            &ADAM7[..]
        } else {
            &[[0, 0, 1, 1]]
        };
        passes.iter().filter_map(move |&at| {
            let [x, y, dx, dy] = at;
            let w = self.width.saturating_sub(x).div_ceil(dx);
            let h = self.height.saturating_sub(y).div_ceil(dy);
            (w > 0 && h > 0).then_some((at, w, h))
        })
    }
}

/// The parts of a file its pixels come from.
struct Parts<'a> {
    header: Header,
    palette: &'a [u8],
    transparency: Option<&'a [u8]>,
    data: Vec<u8>,
}

/// The CRC-32 of a chunk, four bits at a time.
fn crc(bytes: &[u8]) -> u32 {
    const TABLE: [u32; 16] = {
        let mut table = [0; 16];
        let mut i = 0;
        while i < 16 {
            let mut c = i as u32;
            let mut bit = 0;
            while bit < 4 {
                c = if c & 1 == 1 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
                bit += 1;
            }
            table[i] = c;
            i += 1;
        }
        table
    };
    !bytes.iter().fold(!0, |c, &b| {
        let c = c ^ u32::from(b);
        let c = TABLE[(c & 15) as usize] ^ (c >> 4);
        TABLE[(c & 15) as usize] ^ (c >> 4)
    })
}

impl<'a> Parts<'a> {
    fn read(bytes: &'a [u8]) -> Result<Self, String> {
        const CUT: &str = "the file is cut short";
        let mut rest = bytes
            .strip_prefix(b"\x89PNG\r\n\x1a\n")
            .ok_or("it does not start as a PNG")?;
        let mut header = None;
        let mut palette: &[u8] = &[];
        let mut transparency = None;
        let mut data = Vec::new();
        loop {
            let (len, after) = rest.split_first_chunk::<4>().ok_or(CUT)?;
            let kind = after.first_chunk::<4>().ok_or(CUT)?;
            if !data.is_empty() && kind != b"IDAT" {
                break;
            }
            let len = u32::from_be_bytes(*len) as usize;
            let chunk = after.get(..len.saturating_add(4)).ok_or(CUT)?;
            let sum = after[chunk.len()..].first_chunk::<4>().ok_or(CUT)?;
            let body = &chunk[4..];
            rest = &after[len + 8..];
            let critical = kind[0] & 32 == 0;
            if crc(chunk) != u32::from_be_bytes(*sum) {
                if critical {
                    return Err("a chunk does not match its checksum".into());
                }
                continue;
            }
            match (kind, header) {
                (b"IHDR", None) => header = Some(Header::read(body)?),
                (_, None) => return Err("it does not start with its header".into()),
                (b"PLTE", _) => palette = body,
                (b"tRNS", _) => transparency = transparency.or(Some(body)),
                (b"IDAT", _) => data.extend_from_slice(body),
                (b"IEND", _) => break,
                _ if critical => return Err("it has a chunk that is not known".into()),
                _ => {}
            }
        }
        let header = header.ok_or(CUT)?;
        if header.indexed {
            if palette.is_empty() {
                return Err("it has no palette".into());
            }
            transparency = transparency.filter(|t| t.len() <= palette.len() / 3);
        }
        Ok(Self {
            header,
            palette,
            transparency,
            data,
        })
    }

    /// The deflate stream, past a header that says it is one.
    fn deflated(&self) -> Result<&[u8], String> {
        match self.data[..] {
            [a, b, ..]
                if a & 15 == 8
                    && a >> 4 <= 7
                    && b & 32 == 0
                    && u16::from_be_bytes([a, b]).is_multiple_of(31) =>
            {
                Ok(&self.data[2..])
            }
            _ => Err("its data is not a zlib stream".into()),
        }
    }

    /// The colour the file makes transparent, one of its samples a value.
    fn key(&self) -> Result<Option<Vec<u16>>, String> {
        let h = self.header;
        match self.transparency {
            Some(t) if !h.indexed && h.channels % 2 == 1 => {
                let key: Vec<u16> = t
                    .chunks_exact(2)
                    .take(h.channels)
                    .map(|v| u16::from_be_bytes([v[0], v[1]]))
                    .collect();
                if key.len() == h.channels {
                    Ok(Some(key))
                } else {
                    Err("its transparent colour is malformed".into())
                }
            }
            _ => Ok(None),
        }
    }
}

/// Undoes `filter` on `row`, whose pixels are `step` bytes, after `above`.
fn unfilter(filter: u8, step: usize, row: &mut [u8], above: &[u8]) -> Result<(), String> {
    for i in 0..row.len() {
        let left = if i < step { 0 } else { row[i - step] };
        let up = above[i];
        let predicted = match filter {
            0 => return Ok(()),
            1 => left,
            2 => up,
            3 => left.midpoint(up),
            4 => {
                let corner = if i < step { 0 } else { above[i - step] };
                paeth(left, up, corner)
            }
            _ => return Err(format!("it has no filter {filter}")),
        };
        row[i] = row[i].wrapping_add(predicted);
    }
    Ok(())
}

/// Which of the three is closest to `left + up - corner`.
fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let (a, b, c) = (i16::from(left), i16::from(up), i16::from(corner));
    let (pa, pb, pc) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
    if pa <= pb && pa <= pc {
        left
    } else if pb <= pc {
        up
    } else {
        corner
    }
}

/// Decodes the PNG file `bytes`.
///
/// # Errors
///
/// What is wrong with a file that is malformed or cut short.
pub(super) fn decode(bytes: &[u8]) -> Result<Planes, String> {
    let parts = Parts::read(bytes)?;
    let h = parts.header;
    let key = parts.key()?;
    let colors = if h.indexed { 3 } else { (h.channels - 1) | 1 };
    let pixels = h.width * h.height;
    let mut samples = vec![0; pixels * colors];
    let see_through = h.channels.is_multiple_of(2) || parts.transparency.is_some();
    let mut alpha = see_through.then(|| vec![255; pixels]);
    let mut data = DeflateDecoder::new(parts.deflated()?);
    let step = (h.channels * h.depth).div_ceil(8);
    let max = (1u32 << h.depth) - 1;
    let to_8 = |v: u16| ((u32::from(v) * 255 + max / 2) / max) as u8;

    for ([x0, y0, dx, dy], width, height) in h.passes() {
        let mut row = vec![0; h.row(width)];
        let mut above = row.clone();
        for y in 0..height {
            let mut filter = [0];
            data.read_exact(&mut filter)
                .and_then(|()| data.read_exact(&mut row))
                .map_err(|_| "its data is malformed or cut short")?;
            unfilter(filter[0], step, &mut row, &above)?;
            for x in 0..width {
                let at = (y0 + y * dy) * h.width + x0 + x * dx;
                let mut pixel = [0; 4];
                for (c, v) in pixel[..h.channels].iter_mut().enumerate() {
                    let i = x * h.channels + c;
                    *v = match h.depth {
                        16 => u16::from_be_bytes([row[2 * i], row[2 * i + 1]]),
                        8 => row[i].into(),
                        depth => {
                            let bit = i * depth;
                            (u16::from(row[bit / 8]) >> (8 - depth - bit % 8)) & max as u16
                        }
                    };
                }
                let out = &mut samples[at * colors..][..colors];
                let opacity = if h.indexed {
                    let i = usize::from(pixel[0]);
                    out.copy_from_slice(parts.palette.get(3 * i..3 * i + 3).unwrap_or(&[0; 3]));
                    parts.transparency.and_then(|t| t.get(i)).copied()
                } else {
                    for (out, v) in out.iter_mut().zip(pixel) {
                        *out = to_8(v);
                    }
                    if h.channels.is_multiple_of(2) {
                        Some(to_8(pixel[colors]))
                    } else {
                        (key.as_deref() == Some(&pixel[..colors])).then_some(0)
                    }
                };
                if let (Some(alpha), Some(v)) = (&mut alpha, opacity) {
                    alpha[at] = v;
                }
            }
            std::mem::swap(&mut row, &mut above);
        }
    }
    Ok(Planes {
        width: h.width as u32,
        height: h.height as u32,
        color: if colors == 1 {
            RawColor::Gray
        } else {
            RawColor::Rgb
        },
        samples,
        alpha: alpha.filter(|a| a.iter().any(|&v| v != 255)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flate::deflate;

    /// What the `image` crate decodes `bytes` to.
    fn reference(bytes: &[u8]) -> Result<Planes, String> {
        let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        let (width, height, color) = (img.width(), img.height(), img.color());
        let gray = !color.has_color();
        let rgba = img.into_rgba8().into_raw();
        let alpha: Vec<u8> = rgba.chunks_exact(4).map(|p| p[3]).collect();
        let kept = if gray { 1 } else { 3 };
        let samples = rgba.chunks_exact(4).flat_map(|p| &p[..kept]).copied();
        Ok(Planes {
            width,
            height,
            color: if gray { RawColor::Gray } else { RawColor::Rgb },
            samples: samples.collect(),
            alpha: alpha.iter().any(|&a| a != 255).then_some(alpha),
        })
    }

    fn chunk(out: &mut Vec<u8>, kind: [u8; 4], body: &[u8]) {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        let at = out.len();
        out.extend(kind);
        out.extend_from_slice(body);
        let sum = crc(&out[at..]);
        out.extend_from_slice(&sum.to_be_bytes());
    }

    /// Noise that is the same in every run.
    fn noise(seed: &mut u32) -> u8 {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*seed >> 24) as u8
    }

    /// A PNG of noise with every filter, its size `(w, h)`.
    fn png((w, h): (u32, u32), [depth, color, interlace]: [u8; 3], keyed: bool) -> Vec<u8> {
        let mut seed = w * 31 + h + u32::from(depth) * 7 + u32::from(color);
        let mut header = [w.to_be_bytes(), h.to_be_bytes()].concat();
        header.extend([depth, color, 0, 0, interlace]);
        let head = Header::read(&header).unwrap();
        let mut data = Vec::new();
        for (_, width, height) in head.passes() {
            for y in 0..height {
                data.push((y % 5) as u8);
                data.extend((0..head.row(width)).map(|_| noise(&mut seed) & 0x5B));
            }
        }
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        chunk(&mut out, *b"IHDR", &header);
        if color == 3 {
            let palette: Vec<u8> = (0..3 << depth.min(6)).map(|_| noise(&mut seed)).collect();
            chunk(&mut out, *b"PLTE", &palette);
        }
        if keyed {
            let key: &[u8] = match color {
                0 => &[0, 1],
                2 => &[0, 1, 0, 2, 0, 3],
                _ => &[0, 127, 255],
            };
            chunk(&mut out, *b"tRNS", key);
        }
        for part in deflate(&data, 6).unwrap().chunks(100) {
            chunk(&mut out, *b"IDAT", part);
        }
        chunk(&mut out, *b"IEND", &[]);
        out
    }

    fn kinds() -> impl Iterator<Item = (u8, u8, bool)> {
        [(0, 1), (0, 2), (0, 4), (0, 8), (0, 16), (2, 8), (2, 16)]
            .into_iter()
            .chain([
                (3, 1),
                (3, 2),
                (3, 4),
                (3, 8),
                (4, 8),
                (4, 16),
                (6, 8),
                (6, 16),
            ])
            .flat_map(|(color, depth)| [(color, depth, false), (color, depth, true)])
            .filter(|&(color, _, keyed)| !keyed || color < 4)
    }

    #[test]
    fn every_kind_of_png_decodes_as_the_reference_does() {
        for (color, depth, keyed) in kinds() {
            for interlace in [0, 1] {
                for size in [(1, 1), (3, 2), (5, 9), (17, 13), (33, 8)] {
                    let file = png(size, [depth, color, interlace], keyed);
                    let what =
                        format!("type {color}, {depth} bits, {interlace}, {size:?}, {keyed}");
                    assert_eq!(decode(&file), reference(&file), "{what}");
                }
            }
        }
    }

    #[test]
    fn a_damaged_png_fails_or_decodes_as_the_reference_does() {
        let mut seed = 7;
        let mut apart = Vec::new();
        for (color, depth, keyed) in kinds() {
            let file = png((9, 7), [depth, color, 1], keyed);
            for n in 0..200 {
                let mut damaged = file.clone();
                let at = (usize::from(noise(&mut seed)) << 8 | usize::from(noise(&mut seed)))
                    % file.len();
                if n % 4 == 0 {
                    damaged.truncate(at);
                } else {
                    damaged[at] ^= noise(&mut seed) | 1;
                }
                let (ours, theirs) = (decode(&damaged), reference(&damaged));
                if ours.is_ok() != theirs.is_ok() || (ours.is_ok() && ours != theirs) {
                    apart.push(format!(
                        "{color}/{depth} at {at} of {}: {:?} {:?}",
                        file.len(),
                        ours.err(),
                        theirs.err()
                    ));
                }
            }
        }
        assert!(
            apart.is_empty(),
            "{} {:#?}",
            apart.len(),
            &apart[..apart.len().min(12)]
        );
    }
}
