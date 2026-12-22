//! PDF pages as PNG images (npm `@inkoxide/preview`), through a small C
//! ABI that `packages/preview/index.js` calls. The module imports nothing.
//!
//! - **Input.** Each byte buffer is allocated with [`ink_alloc`], filled
//!   by JavaScript and passed as a pointer and a length. The call takes it
//!   and frees it.
//! - **Output.** [`ink_pages`] and [`ink_sizes`] leave their result, located by
//!   [`ink_result_ptr`] and [`ink_result_len`] until the next call. They
//!   return 0 when the result is the pages, and 1 when it is the message
//!   of an error, in UTF-8.
//!
//! The pages of a result are one after the other, each as its page number,
//! width, height and byte length (little-endian `u32`), then its PNG.
//! Before them is how many pages the PDF has. The sizes are the width and
//! height of each page, in points (little-endian `f32`).

#![allow(clippy::missing_errors_doc)]

use std::cell::RefCell;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::{LoadPdfError, Pdf};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};

/// Longest side of an image, in pixels.
pub const MAX_SIDE: f32 = 10_000.0;
/// Most pixels of all the images of one call: 1 GB of bitmaps, one at a
/// time, and the time they take.
pub const MAX_PIXELS: f32 = 250_000_000.0;

thread_local! {
    /// The result of the last call.
    static RESULT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn open(pdf: Vec<u8>, password: &str) -> Result<Pdf, String> {
    let opened = if password.is_empty() {
        Pdf::new(pdf)
    } else {
        Pdf::new_with_password(pdf, password)
    };
    opened.map_err(|e| match e {
        LoadPdfError::Decryption(_) if password.is_empty() => "the PDF needs a password".to_owned(),
        LoadPdfError::Decryption(_) => "the password does not open the PDF".to_owned(),
        LoadPdfError::Invalid => "not a PDF, or a broken one".to_owned(),
    })
}

/// The pages of `pdf` numbered in `numbers` (from 1; all of them when it
/// is empty), at `scale` pixels per point, as the module's result.
pub fn pages(pdf: Vec<u8>, password: &str, numbers: &[u32], scale: f32) -> Result<Vec<u8>, String> {
    if !(scale.is_finite() && scale > 0.0) {
        return Err("the scale must be a number above 0".to_owned());
    }
    let pdf = open(pdf, password)?;
    let count = pdf.pages().len();
    let all: Vec<u32>;
    let numbers = if numbers.is_empty() {
        all = (1..=u32::try_from(count).unwrap_or(u32::MAX)).collect();
        &all
    } else {
        numbers
    };

    let mut chosen = Vec::with_capacity(numbers.len());
    let mut pixels = 0.0;
    for &number in numbers {
        let page = (number as usize)
            .checked_sub(1)
            .and_then(|i| pdf.pages().get(i))
            .ok_or_else(|| format!("there is no page {number}: the PDF has {count}"))?;
        let (width, height) = page.render_dimensions();
        let (width, height) = (width * scale, height * scale);
        if width > MAX_SIDE || height > MAX_SIDE {
            return Err(format!(
                "page {number} would be {width:.0} × {height:.0} pixels: a side is at most {MAX_SIDE}"
            ));
        }
        pixels += width * height;
        chosen.push((number, page));
    }
    if pixels > MAX_PIXELS {
        return Err(
            "the images would be too large: ask for fewer pages, or a smaller scale".to_owned(),
        );
    }

    let cache = RenderCache::new();
    let interpreter = InterpreterSettings::default();
    let settings = RenderSettings::default();
    let pixmap = PixmapSettings {
        x_scale: scale,
        y_scale: scale,
        bg_color: WHITE,
    };
    let mut out = le(count);
    for (number, page) in chosen {
        let image = render(page, &cache, &interpreter, &settings, &pixmap);
        let (width, height) = (image.width(), image.height());
        let png = image
            .into_png()
            .map_err(|e| format!("page {number} could not be written as PNG: {e}"))?;
        out.extend(le(number as usize));
        out.extend(le(width.into()));
        out.extend(le(height.into()));
        out.extend(le(png.len()));
        out.extend(png);
    }
    Ok(out)
}

/// The width and height of each page of `pdf`, in points, as the module's
/// result.
pub fn sizes(pdf: Vec<u8>, password: &str) -> Result<Vec<u8>, String> {
    let pdf = open(pdf, password)?;
    Ok(pdf
        .pages()
        .iter()
        .flat_map(|page| {
            let (width, height) = page.render_dimensions();
            [width.to_le_bytes(), height.to_le_bytes()].concat()
        })
        .collect())
}

fn le(n: usize) -> Vec<u8> {
    u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes().to_vec()
}

/// A buffer of `len` bytes for JavaScript to fill, which the next call
/// that takes it frees.
#[no_mangle]
pub extern "C" fn ink_alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

/// # Safety
///
/// `ptr` and `len` are of one [`ink_alloc`], not taken before.
unsafe fn take(ptr: *mut u8, len: usize) -> Vec<u8> {
    unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) }.into_vec()
}

/// [`pages`]: the PDF, the password (UTF-8) and the page numbers
/// (little-endian `u32`).
///
/// # Safety
///
/// Each pointer and length are of one [`ink_alloc`], not taken before.
#[no_mangle]
pub unsafe extern "C" fn ink_pages(
    pdf: *mut u8,
    pdf_len: usize,
    password: *mut u8,
    password_len: usize,
    numbers: *mut u8,
    numbers_len: usize,
    scale: f32,
) -> u32 {
    let (pdf, password, numbers) = unsafe {
        (
            take(pdf, pdf_len),
            take(password, password_len),
            take(numbers, numbers_len),
        )
    };
    let numbers: Vec<u32> = numbers
        .chunks_exact(4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    leave(pages(
        pdf,
        &String::from_utf8_lossy(&password),
        &numbers,
        scale,
    ))
}

/// [`sizes`]: the PDF and the password (UTF-8).
///
/// # Safety
///
/// As [`ink_pages`].
#[no_mangle]
pub unsafe extern "C" fn ink_sizes(
    pdf: *mut u8,
    pdf_len: usize,
    password: *mut u8,
    password_len: usize,
) -> u32 {
    let (pdf, password) = unsafe { (take(pdf, pdf_len), take(password, password_len)) };
    leave(sizes(pdf, &String::from_utf8_lossy(&password)))
}

/// Leaves `result` for JavaScript, and says which it is.
fn leave(result: Result<Vec<u8>, String>) -> u32 {
    let (status, bytes) = match result {
        Ok(bytes) => (0, bytes),
        Err(message) => (1, message.into_bytes()),
    };
    RESULT.with(|r| *r.borrow_mut() = bytes);
    status
}

#[no_mangle]
pub extern "C" fn ink_result_ptr() -> *const u8 {
    RESULT.with(|r| r.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn ink_result_len() -> usize {
    RESULT.with(|r| r.borrow().len())
}

#[no_mangle]
pub extern "C" fn ink_result_free() {
    RESULT.with(|r| *r.borrow_mut() = Vec::new());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(bytes: &[u8], at: usize) -> usize {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
    }

    #[test]
    fn a_result_holds_each_page_it_was_asked_for() {
        let pdf = include_bytes!("../test/two-pages.pdf");
        let result = pages(pdf.to_vec(), "", &[2], 1.0).unwrap();
        assert_eq!(
            [0, 4, 8, 12].map(|at| number(&result, at)),
            [2, 2, 40, 30],
            "the page count, then the page, its width and height"
        );
        assert_eq!(result.len(), 20 + number(&result, 16));
        assert_eq!(&result[20..24], b"\x89PNG");
    }

    #[test]
    fn sizes_are_in_points() {
        let result = sizes(include_bytes!("../test/two-pages.pdf").to_vec(), "").unwrap();
        let numbers: Vec<f32> = result
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        assert_eq!(numbers, [40.0, 30.0, 40.0, 30.0]);
    }

    #[test]
    fn what_cannot_be_drawn_is_an_error() {
        let pdf = include_bytes!("../test/two-pages.pdf").to_vec();
        for (numbers, scale) in [(&[3][..], 1.0), (&[0], 1.0), (&[1], -1.0), (&[1], 1e6)] {
            assert!(pages(pdf.clone(), "", numbers, scale).is_err());
        }
        assert!(pages(b"hello".to_vec(), "", &[], 1.0).is_err());
    }
}
