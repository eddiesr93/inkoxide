//! The place a render leaves for a signature: where its `ByteRange` says,
//! in the field it is for, and valid under every standard.

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

use common::{installed, qpdf_available, root, stores, verapdf};
use inkoxide::{
    Encryption, InkoxideError, InputFormat, PdfALevel, PdfUaPart, RenderOptions, Signature,
};

const FIELD: &str = r#"{"type":"field","kind":"signature","name":"approval.client","label":"Client","style":{"width":120,"height":40}}"#;
const OTHER: &str = r#"{"type":"field","kind":"signature","name":"approval.seller","label":"Seller","style":{"width":120,"height":40}}"#;
const NAME: &str = r#"{"type":"field","kind":"text","name":"name","label":"Name","font":"Inter-Regular","size":9,"style":{"width":120,"height":20}}"#;

fn document(children: &[&str]) -> String {
    format!(
        r#"{{"version":2,"meta":{{"title":"Contract","lang":"en"}},
            "fonts":[{{"id":"Inter-Regular","family":"Inter"}}],
            "pages":[{{"size":{{"width":300,"height":200}},"children":[{}]}}]}}"#,
        children.join(",")
    )
}

fn render(children: &[&str], options: &RenderOptions) -> Result<Vec<u8>, InkoxideError> {
    let (fonts, images) = stores();
    let doc = document(children);
    inkoxide::render(doc.as_bytes(), InputFormat::Json, options, &fonts, &images)
}

fn signed(signature: Signature) -> RenderOptions {
    RenderOptions::default().with_signature(signature)
}

fn count(pdf: &[u8], what: &str) -> usize {
    let what = what.as_bytes();
    pdf.windows(what.len()).filter(|w| *w == what).count()
}

/// The four numbers of the only `ByteRange` of `pdf`.
fn byte_range(pdf: &[u8]) -> [usize; 4] {
    const KEY: &[u8] = b"/ByteRange [";
    assert_eq!(count(pdf, "/ByteRange"), 1);
    let at = pdf.windows(KEY.len()).position(|w| w == KEY).unwrap() + KEY.len();
    let end = at + pdf[at..].iter().position(|b| *b == b']').unwrap();
    let numbers = std::str::from_utf8(&pdf[at..end]).unwrap();
    let numbers: Vec<usize> = numbers
        .split_whitespace()
        .map(|n| n.parse().unwrap())
        .collect();
    numbers.try_into().unwrap()
}

/// `pdf` has a place for `reserve` bytes, and its `ByteRange` covers
/// everything else.
fn check_place(pdf: &[u8], reserve: usize) {
    let [start, len, next, rest] = byte_range(pdf);
    assert_eq!((start, next + rest), (0, pdf.len()));
    let place = &pdf[len..next];
    assert_eq!(place.len(), 2 * reserve + 2);
    assert_eq!((place[0], place[place.len() - 1]), (b'<', b'>'));
    assert!(place[1..place.len() - 1].iter().all(|b| *b == b'0'));
    assert!(pdf[..len].ends_with(b"/Contents "));
}

#[test]
fn a_field_gets_a_place_for_a_signature() {
    let options = signed(
        Signature::new()
            .with_name("Ada")
            .with_reason("Approved (final)")
            .with_location("București")
            .with_contact("ada@example.com")
            .with_date("2026-12-22T10:00:00+02:00")
            .with_reserve(2000),
    )
    .with_compress(false);
    let pdf = render(&[NAME, FIELD, OTHER], &options).unwrap();
    check_place(&pdf, 2000);
    for entry in [
        "/SubFilter /ETSI.CAdES.detached",
        "/Reason (Approved (final))",
        "/M (D:20261222100000+02'00)",
        "/SigFlags 3",
    ] {
        assert_eq!(count(&pdf, entry), 1, "{entry}");
    }
    assert_eq!(count(&pdf, "/FT /Sig"), 2);
    assert_eq!(pdf, render(&[NAME, FIELD, OTHER], &options).unwrap());
}

#[test]
fn the_signed_field_is_the_first_or_the_one_named() {
    if !qpdf_available() {
        return;
    }
    let signed_field = |signature: Signature, children: &[&str]| {
        let pdf = render(children, &signed(signature)).unwrap();
        check_place(&pdf, 16 << 10);
        let file = root().join("target/signature-field.pdf");
        fs::write(&file, &pdf).unwrap();
        let o = Command::new("qpdf").arg("--json=2").arg(&file).output();
        let json: serde_json::Value = serde_json::from_slice(&o.unwrap().stdout).unwrap();
        let fields = json["acroform"]["fields"].as_array().unwrap();
        let object = |f: &serde_json::Value| {
            let key = format!("obj:{}", f["object"].as_str().unwrap());
            json["qpdf"][1][&key]["value"].clone()
        };
        let of: Vec<_> = fields
            .iter()
            .filter(|f| object(f).get("/V").is_some())
            .map(|f| f["fullname"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(of.len(), 1, "{of:?}");
        of[0].clone()
    };
    let named = Signature::new().with_field("approval.seller");
    let both = [FIELD, OTHER];
    assert_eq!(signed_field(Signature::new(), &both), "approval.client");
    assert_eq!(signed_field(named, &both), "approval.seller");
    assert_eq!(signed_field(Signature::new(), &[]), "Signature");
    let taken = FIELD.replace("approval.client", "Signature.a").replace(
        "\"kind\":\"signature\"",
        "\"kind\":\"text\",\"font\":\"Inter-Regular\",\"size\":9",
    );
    assert_eq!(signed_field(Signature::new(), &[&taken]), "Signature_");
}

#[test]
fn what_cannot_be_signed_says_why() {
    let error = |signature: Signature| match render(&[NAME, FIELD], &signed(signature)) {
        Err(InkoxideError::Validation(e)) => format!("{}: {}", e.path, e.message),
        other => panic!("{other:?}"),
    };
    for (signature, why) in [
        (
            Signature::new().with_field("client"),
            "options.signature.field: the document has no signature field `client`",
        ),
        (
            Signature::new().with_field("name"),
            "options.signature.field: the document has no signature field `name`",
        ),
        (
            Signature::new().with_date("today"),
            "options.signature.date: `today` is not an RFC 3339 timestamp",
        ),
        (
            Signature::new().with_reserve(10),
            "options.signature.reserve: 10 bytes: expected 1024 to 1048576",
        ),
    ] {
        assert_eq!(error(signature), why);
    }
}

/// The strings of a signature are encrypted, but not its `Contents`, and
/// the `ByteRange` counts the `Encrypt` entry of the trailer.
#[test]
fn an_encrypted_file_has_a_place_too() {
    let options = signed(Signature::new().with_reason("Secret reason"))
        .with_encryption(Encryption::new().with_owner_password("owner"));
    let pdf = render(&[FIELD], &options).unwrap();
    check_place(&pdf, 16 << 10);
    assert_eq!(count(&pdf, "Secret reason"), 0);
    if qpdf_available() {
        let file = root().join("target/signature-encrypted.pdf");
        fs::write(&file, &pdf).unwrap();
        let o = Command::new("qpdf")
            .arg("--check")
            .arg(&file)
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    }
}

/// `pdf` signed as a signer does it, with `openssl` and the key in `dir`:
/// a detached signature of what the `ByteRange` covers, over the zeros.
fn sign(mut pdf: Vec<u8>, dir: &Path) -> Vec<u8> {
    let [_, len, next, _] = byte_range(&pdf);
    fs::write(dir.join("data"), [&pdf[..len], &pdf[next..]].concat()).unwrap();
    openssl(
        dir,
        "cms -sign -binary -cades -md sha256 -outform DER -signer cert.pem -inkey key.pem -in data -out signature",
    );
    let signature = fs::read(dir.join("signature")).unwrap();
    for (i, byte) in signature.iter().enumerate() {
        let at = len + 1 + 2 * i;
        pdf[at..at + 2].copy_from_slice(format!("{byte:02x}").as_bytes());
    }
    pdf
}

fn openssl(dir: &Path, args: &str) {
    let o = Command::new("openssl")
        .args(args.split(' '))
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

/// Signed in a field of the document or in one of its own, which no page
/// shows, a file has a valid signature that covers it whole, and passes
/// the standard it is written to.
#[test]
fn a_signed_file_is_valid_under_every_standard() {
    if !installed("openssl", "version") || !installed("pdfsig", "-v") {
        return;
    }
    let dir = root().join("target/signature");
    fs::create_dir_all(&dir).unwrap();
    openssl(
        &dir,
        "req -x509 -newkey rsa:2048 -nodes -keyout key.pem -out cert.pem -days 2 -subj /CN=Ada",
    );
    let base = || {
        signed(Signature::new().with_reason("Approved")).with_creation_date("2026-12-22T10:00:00Z")
    };
    for (flavour, options) in [
        ("", base()),
        ("1b", base().with_pdf_a_level(PdfALevel::A1b)),
        ("2b", base().with_pdf_a_level(PdfALevel::A2b)),
        ("3a", base().with_pdf_a_level(PdfALevel::A3a)),
        ("ua1", base().with_pdf_ua_part(PdfUaPart::Ua1)),
        ("ua2", base().with_pdf_ua_part(PdfUaPart::Ua2)),
    ] {
        let files = [("field", &[FIELD][..]), ("none", &[])].map(|(name, children)| {
            let file = dir.join(format!("{name}-{flavour}.pdf"));
            let pdf = sign(render(children, &options).unwrap(), &dir);
            fs::write(&file, pdf).unwrap();
            let o = Command::new("pdfsig")
                .arg("-nocert")
                .arg(&file)
                .output()
                .unwrap();
            let report = String::from_utf8_lossy(&o.stdout).into_owned();
            for line in [
                "Signature Validation: Signature is Valid.",
                "Total document signed",
                "ETSI.CAdES.detached",
            ] {
                assert!(report.contains(line), "{name} {flavour}: {report}");
            }
            file
        });
        if !flavour.is_empty() {
            verapdf(flavour, &files);
        }
    }
}
