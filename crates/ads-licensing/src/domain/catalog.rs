//! `AdCatalog` aggregate and `AdCatalogValidator` (domain model §6.1, §6.4, §8.3).
//!
//! The catalog is immutable for a release. It is validated by the
//! crate's tests as a build gate: an invalid catalog fails the tests and cannot ship. An empty
//! catalog is valid: every placement then gets `NoAd`.

use super::ad::AdItem;
use super::placement::Placement;

/// Maximum size of one ad image (approved 2026-12-18).
pub const MAX_IMAGE_BYTES: usize = 32 * 1024;
/// Maximum total size of all ad images (approved 2026-12-18).
pub const MAX_TOTAL_IMAGE_BYTES: usize = 128 * 1024;
/// Maximum image width in pixels.
pub const MAX_IMAGE_WIDTH: u32 = 320;
/// Maximum image height in pixels.
pub const MAX_IMAGE_HEIGHT: u32 = 64;

/// PNG file signature.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Which text field of an ad failed validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextField {
    /// `text_vi`.
    TextVi,
    /// `text_en`.
    TextEn,
    /// `alt_vi`.
    AltVi,
    /// `alt_en`.
    AltEn,
}

/// Why a catalog, an ad or a link is invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CatalogError {
    /// A published domain is not a plain lower-case host name.
    #[error("published domain {0:?} is not a plain lower-case host name")]
    InvalidDomain(&'static str),
    /// Two ads share an id.
    #[error("ad id {0:?} appears more than once")]
    DuplicateId(&'static str),
    /// An ad id is empty or not `[a-z0-9-]`.
    #[error("ad id {0:?} is empty or not [a-z0-9-]")]
    InvalidId(&'static str),
    /// A text is empty or spans more than one line.
    #[error("ad {id:?}: {field:?} must be one non-empty line")]
    InvalidText {
        /// Ad id.
        id: &'static str,
        /// Field.
        field: TextField,
    },
    /// The link is not `https://<published domain>/<constant path>`.
    #[error("link {0:?} is not HTTPS on a published domain with a constant path")]
    InvalidLink(&'static str),
    /// The ad has no placement.
    #[error("ad {0:?} has no placement")]
    NoPlacement(&'static str),
    /// The image is not a PNG with a readable header.
    #[error("ad {0:?}: image is not a PNG")]
    ImageNotPng(&'static str),
    /// The image is larger than [`MAX_IMAGE_BYTES`].
    #[error("ad {id:?}: image has {bytes} bytes, over the limit")]
    ImageTooLarge {
        /// Ad id.
        id: &'static str,
        /// Size.
        bytes: usize,
    },
    /// The image is wider or taller than allowed (or zero).
    #[error("ad {id:?}: image is {width}x{height} px, outside 1..=320 x 1..=64")]
    ImageDimensions {
        /// Ad id.
        id: &'static str,
        /// Width.
        width: u32,
        /// Height.
        height: u32,
    },
    /// All images together exceed [`MAX_TOTAL_IMAGE_BYTES`].
    #[error("all ad images together have {0} bytes, over the limit")]
    TotalImagesTooLarge(usize),
}

/// The bundled ad catalog of one release (aggregate root).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdCatalog {
    items: &'static [AdItem],
}

impl AdCatalog {
    /// Validates `items` against the published `domains` and builds the catalog.
    ///
    /// # Errors
    ///
    /// The first [`CatalogError`] found (domains first, then ads in order, then the total).
    pub fn new(
        items: &'static [AdItem],
        domains: &'static [&'static str],
    ) -> Result<Self, CatalogError> {
        AdCatalogValidator::validate(items, domains)?;
        Ok(Self { items })
    }

    /// An empty catalog (always valid).
    #[must_use]
    pub const fn empty() -> Self {
        Self { items: &[] }
    }

    /// All ads.
    #[must_use]
    pub const fn items(&self) -> &'static [AdItem] {
        self.items
    }

    /// Ads allowed at `placement`, in catalog order.
    pub fn eligible(&self, placement: Placement) -> impl Iterator<Item = &'static AdItem> {
        self.items.iter().filter(move |item| item.allows(placement))
    }
}

/// Checks catalog content (domain service; used by `AdCatalog::new` and the build-gate tests).
pub struct AdCatalogValidator;

impl AdCatalogValidator {
    /// Validates domains, every ad and the total image budget.
    ///
    /// # Errors
    ///
    /// The first [`CatalogError`] found.
    pub fn validate(
        items: &'static [AdItem],
        domains: &'static [&'static str],
    ) -> Result<(), CatalogError> {
        if let Some(bad) = domains.iter().find(|d| !is_plain_host(d)) {
            return Err(CatalogError::InvalidDomain(bad));
        }
        let mut total: usize = 0;
        for (i, item) in items.iter().enumerate() {
            if items.iter().take(i).any(|earlier| earlier.id == item.id) {
                return Err(CatalogError::DuplicateId(item.id));
            }
            Self::validate_item(item, domains)?;
            total = total.saturating_add(item.image_png.len());
        }
        if total > MAX_TOTAL_IMAGE_BYTES {
            return Err(CatalogError::TotalImagesTooLarge(total));
        }
        Ok(())
    }

    /// Validates one ad.
    fn validate_item(item: &AdItem, domains: &[&str]) -> Result<(), CatalogError> {
        if item.id.is_empty()
            || !item
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(CatalogError::InvalidId(item.id));
        }
        for (field, text) in [
            (TextField::TextVi, item.text_vi),
            (TextField::TextEn, item.text_en),
            (TextField::AltVi, item.alt_vi),
            (TextField::AltEn, item.alt_en),
        ] {
            if text.trim().is_empty() || text.chars().any(is_forbidden_text_char) {
                return Err(CatalogError::InvalidText { id: item.id, field });
            }
        }
        validate_link(item.link, domains)?;
        if item.placements.is_empty() {
            return Err(CatalogError::NoPlacement(item.id));
        }
        Self::validate_image(item)
    }

    /// Checks the PNG header, byte size and pixel size of an ad image.
    fn validate_image(item: &AdItem) -> Result<(), CatalogError> {
        let bytes = item.image_png.len();
        if bytes > MAX_IMAGE_BYTES {
            return Err(CatalogError::ImageTooLarge { id: item.id, bytes });
        }
        let (width, height) =
            png_dimensions(item.image_png).ok_or(CatalogError::ImageNotPng(item.id))?;
        if width == 0 || height == 0 || width > MAX_IMAGE_WIDTH || height > MAX_IMAGE_HEIGHT {
            return Err(CatalogError::ImageDimensions {
                id: item.id,
                width,
                height,
            });
        }
        Ok(())
    }
}

/// Checks that `link` is `https://<domain>[/<path>]` with `domain` in `domains` (exact match),
/// no user info, port, query or fragment, and a path of unreserved characters only — so no
/// runtime parameter can be carried.
///
/// # Errors
///
/// [`CatalogError::InvalidLink`] otherwise.
pub fn validate_link(link: &'static str, domains: &[&str]) -> Result<(), CatalogError> {
    let invalid = CatalogError::InvalidLink(link);
    let rest = link.strip_prefix("https://").ok_or(invalid)?;
    let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
    if !domains.contains(&host) {
        return Err(invalid);
    }
    // WHY: unreserved characters only, and no empty / dot segments, so the path is a plain
    // constant (no `//other-host`, `..`, `%xx` or template that could look like a parameter).
    let segments: Vec<&str> = path.split('/').collect();
    let last = segments.len().saturating_sub(1);
    let path_ok = segments.iter().enumerate().all(|(i, seg)| {
        let empty_allowed = i == last;
        (if seg.is_empty() {
            empty_allowed
        } else {
            *seg != "." && *seg != ".."
        }) && seg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'))
    });
    if path_ok { Ok(()) } else { Err(invalid) }
}

/// Control, line-separator and bidirectional-override characters, which could break the
/// one-line slot or spoof its text.
fn is_forbidden_text_char(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{2028}' | '\u{2029}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        )
}

/// `true` for a lower-case DNS host name with at least one dot and an alphabetic top-level
/// label (no IP literal, scheme, port or path), within the DNS length limits.
fn is_plain_host(domain: &str) -> bool {
    let labels: Vec<&str> = domain.split('.').collect();
    let tld_alphabetic = labels
        .last()
        .is_some_and(|tld| tld.bytes().all(|b| b.is_ascii_lowercase()));
    domain.len() <= 253
        && labels.len() >= 2
        && tld_alphabetic
        && labels.iter().all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// Width and height from the IHDR chunk of a PNG, without decoding the image.
fn png_dimensions(png: &[u8]) -> Option<(u32, u32)> {
    let (signature, rest) = png.split_first_chunk::<8>()?;
    if *signature != PNG_SIGNATURE {
        return None;
    }
    let (length, rest) = rest.split_first_chunk::<4>()?;
    let (chunk_type, rest) = rest.split_first_chunk::<4>()?;
    if u32::from_be_bytes(*length) != 13 || chunk_type != b"IHDR" {
        return None;
    }
    let (width, rest) = rest.split_first_chunk::<4>()?;
    let (height, _) = rest.split_first_chunk::<4>()?;
    Some((u32::from_be_bytes(*width), u32::from_be_bytes(*height)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32, extra: usize) -> &'static [u8] {
        let mut v = PNG_SIGNATURE.to_vec();
        v.extend_from_slice(&13_u32.to_be_bytes());
        v.extend_from_slice(b"IHDR");
        v.extend_from_slice(&width.to_be_bytes());
        v.extend_from_slice(&height.to_be_bytes());
        v.extend(std::iter::repeat_n(0_u8, extra));
        Vec::leak(v)
    }

    const DOMAINS: &[&str] = &["ads.example.com", "shop.example.test"];

    fn item(id: &'static str) -> AdItem {
        AdItem {
            id,
            text_vi: "Một dòng chữ",
            text_en: "One line",
            alt_vi: "Mô tả",
            alt_en: "Description",
            link: "https://ads.example.com/r/a-1",
            image_png: png(320, 64, 10),
            placements: &[Placement::SettingsWindow],
        }
    }

    fn check(items: Vec<AdItem>) -> Result<AdCatalog, CatalogError> {
        AdCatalog::new(Vec::leak(items), DOMAINS)
    }

    #[test]
    fn accepts_hosts_with_digits_and_hyphens_in_inner_labels() {
        assert!(AdCatalog::new(&[], &["r-1.ads2.example.com"]).is_ok());
    }

    #[test]
    fn empty_catalog_is_valid() {
        assert!(AdCatalog::new(&[], &[]).unwrap().items().is_empty());
        assert_eq!(
            AdCatalog::empty().eligible(Placement::AboutWindow).count(),
            0
        );
    }

    #[test]
    fn valid_items_build_a_catalog() {
        let c = check(vec![item("a"), item("b")]).unwrap();
        assert_eq!(c.items().len(), 2);
        assert_eq!(c.eligible(Placement::SettingsWindow).count(), 2);
        assert_eq!(c.eligible(Placement::AboutWindow).count(), 0);
    }

    #[test]
    fn rejects_duplicate_or_bad_ids_and_missing_placements() {
        assert_eq!(
            check(vec![item("a"), item("a")]).unwrap_err(),
            CatalogError::DuplicateId("a")
        );
        assert_eq!(
            check(vec![item("")]).unwrap_err(),
            CatalogError::InvalidId("")
        );
        assert_eq!(
            check(vec![item("A b")]).unwrap_err(),
            CatalogError::InvalidId("A b")
        );
        let none = AdItem {
            placements: &[],
            ..item("a")
        };
        assert_eq!(
            check(vec![none]).unwrap_err(),
            CatalogError::NoPlacement("a")
        );
    }

    #[test]
    fn rejects_missing_or_multi_line_texts() {
        let cases = [
            (
                AdItem {
                    text_vi: " ",
                    ..item("a")
                },
                TextField::TextVi,
            ),
            (
                AdItem {
                    text_en: "",
                    ..item("a")
                },
                TextField::TextEn,
            ),
            (
                AdItem {
                    alt_vi: "a\nb",
                    ..item("a")
                },
                TextField::AltVi,
            ),
            (
                AdItem {
                    alt_en: "a\rb",
                    ..item("a")
                },
                TextField::AltEn,
            ),
            (
                AdItem {
                    text_vi: "a\u{2028}b",
                    ..item("a")
                },
                TextField::TextVi,
            ),
            (
                AdItem {
                    text_en: "\u{202E}evil",
                    ..item("a")
                },
                TextField::TextEn,
            ),
            (
                AdItem {
                    alt_vi: "a\u{0}b",
                    ..item("a")
                },
                TextField::AltVi,
            ),
        ];
        for (bad, field) in cases {
            assert_eq!(
                check(vec![bad]).unwrap_err(),
                CatalogError::InvalidText { id: "a", field }
            );
        }
    }

    #[test]
    fn accepts_only_constant_https_links_on_published_domains() {
        for ok in [
            "https://ads.example.com",
            "https://ads.example.com/",
            "https://shop.example.test/x_y/z.~-1",
        ] {
            assert_eq!(validate_link(ok, DOMAINS), Ok(()), "{ok}");
        }
        for bad in [
            "http://ads.example.com/r",
            "https://evil.example.com/r",
            "https://ads.example.com.evil.test/r",
            "https://ADS.example.com/r",
            "https://ads.example.com:8443/r",
            "https://user@ads.example.com/r",
            "https://ads.example.com/r?id=1",
            "https://ads.example.com/r#x",
            "https://ads.example.com/r%20x",
            "https://ads.example.com/{machine}",
            "https://ads.example.com//evil.test/x",
            "https://ads.example.com/r/../x",
            "https://ads.example.com/./x",
            "ads.example.com/r",
        ] {
            assert_eq!(
                validate_link(bad, DOMAINS),
                Err(CatalogError::InvalidLink(bad)),
                "{bad}"
            );
        }
    }

    #[test]
    fn rejects_domains_that_are_not_plain_hosts() {
        for bad in [
            "",
            "localhost",
            "Ads.example.com",
            "https://a.b",
            "a.b/c",
            "a..b",
            "-a.b",
            "a.b:1",
            "1.2.3.4",
            "a.b1",
            Box::leak(format!("{}.com", "a".repeat(64)).into_boxed_str()),
        ] {
            let leaked: &'static [&'static str] = Vec::leak(vec![bad]);
            assert_eq!(
                AdCatalog::new(&[], leaked).unwrap_err(),
                CatalogError::InvalidDomain(bad),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn enforces_image_format_and_limits() {
        let not_png = AdItem {
            image_png: b"GIF89a....",
            ..item("a")
        };
        assert_eq!(
            check(vec![not_png]).unwrap_err(),
            CatalogError::ImageNotPng("a")
        );
        let truncated = AdItem {
            image_png: &PNG_SIGNATURE,
            ..item("a")
        };
        assert_eq!(
            check(vec![truncated]).unwrap_err(),
            CatalogError::ImageNotPng("a")
        );
        let wide = AdItem {
            image_png: png(321, 64, 0),
            ..item("a")
        };
        assert_eq!(
            check(vec![wide]).unwrap_err(),
            CatalogError::ImageDimensions {
                id: "a",
                width: 321,
                height: 64
            }
        );
        let tall = AdItem {
            image_png: png(10, 65, 0),
            ..item("a")
        };
        assert!(matches!(
            check(vec![tall]).unwrap_err(),
            CatalogError::ImageDimensions { .. }
        ));
        let zero = AdItem {
            image_png: png(0, 10, 0),
            ..item("a")
        };
        assert!(matches!(
            check(vec![zero]).unwrap_err(),
            CatalogError::ImageDimensions { .. }
        ));
        let at_limit = AdItem {
            image_png: png(1, 1, MAX_IMAGE_BYTES - 24),
            ..item("a")
        };
        assert!(check(vec![at_limit]).is_ok());
        let heavy = AdItem {
            image_png: png(1, 1, MAX_IMAGE_BYTES - 23),
            ..item("a")
        };
        assert_eq!(
            check(vec![heavy]).unwrap_err(),
            CatalogError::ImageTooLarge {
                id: "a",
                bytes: MAX_IMAGE_BYTES + 1
            }
        );
    }

    #[test]
    fn enforces_the_total_image_budget() {
        let big = png(1, 1, MAX_IMAGE_BYTES - 24);
        let ids = ["a", "b", "c", "d", "e"];
        let four: Vec<AdItem> = ids[..4]
            .iter()
            .map(|id| AdItem {
                image_png: big,
                ..item(id)
            })
            .collect();
        assert!(check(four).is_ok());
        let five: Vec<AdItem> = ids
            .iter()
            .map(|id| AdItem {
                image_png: big,
                ..item(id)
            })
            .collect();
        assert_eq!(
            check(five).unwrap_err(),
            CatalogError::TotalImagesTooLarge(5 * MAX_IMAGE_BYTES)
        );
    }
}
