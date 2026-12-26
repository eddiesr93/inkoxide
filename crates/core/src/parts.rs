//! The parts of the engine a small build leaves out, each a cargo feature
//! on by default: what a document rarely needs and takes much code. A
//! render first checks what its document needs ([`lacking`]), and fails
//! with [`InkoxideError::NotLoaded`](crate::InkoxideError::NotLoaded)
//! before it starts when this build has not got it; a build with every
//! part gives the same document the same bytes.
//!
//! The data of a part holds its token ([`Svg`], [`Encryption`]), a type
//! without values in a build without it: the compiler then drops the code
//! that takes such data, which needs no `cfg` of its own.

use std::collections::BTreeSet;

use crate::images::ImageStore;
use crate::schema::Document;
use crate::{FontStore, InkoxideError, NotLoaded, RenderOptions};

macro_rules! parts {
    ($($(#[$m:meta])* $part:ident = $feature:literal,)+) => {
        /// A part a build can leave out.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub(crate) enum Part {
            $($(#[$m])* $part,)+
        }

        impl Part {
            /// The name of its cargo feature.
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$part => $feature,)+
                }
            }

            /// Whether this build has it.
            pub const fn built(self) -> bool {
                match self {
                    $(Self::$part => cfg!(feature = $feature),)+
                }
            }
        }
    };
}

parts! {
    /// SVG images, and the SVG glyphs of fonts.
    Svg = "svg",
    /// Pages of other PDF files.
    PdfPages = "pdf-pages",
    /// WOFF and WOFF2 fonts.
    Woff = "woff",
    /// Colour glyphs.
    ColorGlyphs = "color-glyphs",
    /// Instances of variable fonts.
    VariableFonts = "variable-fonts",
    /// GIF images.
    Gif = "gif",
    /// WebP images.
    Webp = "webp",
    /// CMYK JPEG images in PDF/A, which are converted to RGB.
    CmykToRgb = "cmyk-to-rgb",
    /// Encrypted output.
    Encryption = "encryption",
}

impl Part {
    /// What a build without it says.
    #[allow(dead_code)]
    pub fn missing(self) -> String {
        format!("this build of the engine has no `{}` part", self.name())
    }

    /// The error of a build without it: a build with it renders the same.
    pub fn not_loaded(self) -> InkoxideError {
        InkoxideError::NotLoaded(NotLoaded {
            parts: vec![self.name().to_string()],
            ..NotLoaded::default()
        })
    }
}

/// That this build has a part.
#[derive(Debug, Clone, Copy)]
#[cfg(any(feature = "svg", feature = "encryption"))]
pub(crate) struct Token;

/// The token of SVG images.
#[cfg(feature = "svg")]
pub(crate) type Svg = Token;
/// The token of SVG images: this build reads none.
#[cfg(not(feature = "svg"))]
pub(crate) type Svg = std::convert::Infallible;

/// The token of SVG images, or that there is none.
#[cfg(feature = "svg")]
#[allow(clippy::unnecessary_wraps)]
pub(crate) fn svg() -> Result<Svg, String> {
    Ok(Token)
}

/// The token of SVG images, or that there is none.
#[cfg(not(feature = "svg"))]
pub(crate) fn svg() -> Result<Svg, String> {
    Err(Part::Svg.missing())
}

/// The token of encryption.
#[cfg(feature = "encryption")]
pub(crate) type Encryption = Token;
/// The token of encryption: this build does not encrypt.
#[cfg(not(feature = "encryption"))]
pub(crate) type Encryption = std::convert::Infallible;

/// The parts a render needs that this build has not got, by name.
/// Fonts and images the document names and the stores have not got are
/// left to validation.
pub(crate) fn lacking(
    document: &Document,
    options: &RenderOptions,
    fonts: &FontStore,
    images: &ImageStore,
) -> Vec<String> {
    let mut needed = BTreeSet::new();
    crate::images::needed(document, options.pdf_a, images, &mut |part| {
        needed.insert(part);
    });
    for font in document.fonts.iter().filter_map(|d| fonts.get(d.source())) {
        if font.has_color() {
            needed.insert(Part::ColorGlyphs);
        }
        if font.is_variable() {
            needed.insert(Part::VariableFonts);
        }
    }
    if options.encryption.is_some() {
        needed.insert(Part::Encryption);
    }
    needed
        .into_iter()
        .filter(|p| !p.built())
        .map(|p| p.name().to_string())
        .collect()
}
