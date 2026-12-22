//! The signature option: what a signature says, and its checks.

use crate::date::{self, Timestamp};
use crate::error::{ValidationCode, ValidationError};

/// The least and the most bytes [`Signature::reserve`] takes.
const RESERVE: std::ops::RangeInclusive<usize> = 1024..=(1 << 20);

/// Leaves a place for a digital signature in the PDF, for a signer to fill
/// in: the engine takes no key and signs nothing.
///
/// The file is whole, with a signature dictionary (`ETSI.CAdES.detached`,
/// as `PAdES` asks for) whose `/Contents` are zeros. To sign it, make a
/// detached CMS signature of the bytes its `/ByteRange` covers, and write
/// it in hex over the zeros. Until then, viewers show a signature that is
/// not valid.
///
/// It signs the signature field called [`field`](Self::field), or else the
/// first signature field of the document. Without one, it goes in a field
/// of its own that no page shows.
///
/// ```
/// use inkoxide::{RenderOptions, Signature};
///
/// let options = RenderOptions::default().with_signature(
///     Signature::new()
///         .with_reason("Approved")
///         .with_date("2026-12-22T10:00:00Z"),
/// );
/// assert!(options.signature.is_some());
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Signature {
    /// The name of the signature field to sign.
    pub field: Option<String>,
    /// Who signs. Viewers show the name in the certificate.
    pub name: Option<String>,
    /// Why it is signed.
    pub reason: Option<String>,
    /// Where it is signed.
    pub location: Option<String>,
    /// How to reach the signer.
    pub contact: Option<String>,
    /// When it is signed, an RFC 3339 timestamp. `None`: the creation date,
    /// if the document has one.
    pub date: Option<String>,
    /// How many bytes the signature may take (default 16,384, from 1024 to
    /// 1,048,576): a long certificate chain needs more.
    pub reserve: Option<usize>,
}

impl Signature {
    /// A signature that says nothing about itself.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets [`field`](Self::field).
    #[must_use]
    pub fn with_field(mut self, name: impl Into<String>) -> Self {
        self.field = Some(name.into());
        self
    }

    /// Sets [`name`](Self::name).
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Sets [`reason`](Self::reason).
    #[must_use]
    pub fn with_reason(mut self, reason: impl Into<String>) -> Self {
        self.reason = Some(reason.into());
        self
    }

    /// Sets [`location`](Self::location).
    #[must_use]
    pub fn with_location(mut self, location: impl Into<String>) -> Self {
        self.location = Some(location.into());
        self
    }

    /// Sets [`contact`](Self::contact).
    #[must_use]
    pub fn with_contact(mut self, contact: impl Into<String>) -> Self {
        self.contact = Some(contact.into());
        self
    }

    /// Sets [`date`](Self::date).
    #[must_use]
    pub fn with_date(mut self, date: impl Into<String>) -> Self {
        self.date = Some(date.into());
        self
    }

    /// Sets [`reserve`](Self::reserve).
    #[must_use]
    pub fn with_reserve(mut self, bytes: usize) -> Self {
        self.reserve = Some(bytes);
        self
    }

    /// The checked option.
    pub(crate) fn params(&self) -> Result<Params, ValidationError> {
        let date =
            match &self.date {
                Some(s) => Some(date::parse_rfc3339(s).ok_or_else(|| {
                    invalid(".date", format!("`{s}` is not an RFC 3339 timestamp"))
                })?),
                None => None,
            };
        let reserve = self.reserve.unwrap_or(16 << 10);
        if !RESERVE.contains(&reserve) {
            let (least, most) = (RESERVE.start(), RESERVE.end());
            return Err(invalid(
                ".reserve",
                format!("{reserve} bytes: expected {least} to {most}"),
            ));
        }
        Ok(Params {
            field: self.field.clone(),
            name: self.name.clone(),
            reason: self.reason.clone(),
            location: self.location.clone(),
            contact: self.contact.clone(),
            date,
            reserve,
        })
    }
}

/// An error at `path` in the option.
pub(crate) fn invalid(path: &str, message: String) -> ValidationError {
    ValidationError {
        code: ValidationCode::InvalidValue,
        path: format!("options.signature{path}"),
        message,
    }
}

/// A checked [`Signature`].
#[derive(Debug, Clone)]
pub(crate) struct Params {
    pub field: Option<String>,
    pub name: Option<String>,
    pub reason: Option<String>,
    pub location: Option<String>,
    pub contact: Option<String>,
    pub date: Option<Timestamp>,
    pub reserve: usize,
}
