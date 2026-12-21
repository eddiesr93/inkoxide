//! Arbitrary bytes as a PDF file whose pages go in a document. Seed with
//! the PDF files of `fixtures/images`.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let _ = inkoxide_fuzz::check_embedded(data);
});
