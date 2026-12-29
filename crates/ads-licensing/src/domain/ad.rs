//! Ad items and ad decisions (domain model §4.1, §5).
//!
//! Every field is a compile-time constant of the release: the link is a fixed HTTPS URL with no
//! place to append runtime parameters, and the image is a PNG
//! embedded in the executable's read-only data.

use std::fmt;

use super::placement::{Language, Placement};

/// One sponsor item of the bundled catalog (constant-constructible; validated by
/// `AdCatalog::new`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct AdItem {
    /// Id, unique within the catalog.
    pub id: &'static str,
    /// One-line text, Vietnamese.
    pub text_vi: &'static str,
    /// One-line text, English.
    pub text_en: &'static str,
    /// Alternative text for screen readers, Vietnamese.
    pub alt_vi: &'static str,
    /// Alternative text for screen readers, English.
    pub alt_en: &'static str,
    /// HTTPS link on a published domain (redirect server of the project owner).
    pub link: &'static str,
    /// PNG image bytes (embedded with `include_bytes!`).
    pub image_png: &'static [u8],
    /// Placements where this ad may appear (non-empty).
    pub placements: &'static [Placement],
}

impl AdItem {
    /// The view of this ad in `language`.
    #[must_use]
    pub const fn view(&self, language: Language) -> AdView {
        let (text, alt_text) = match language {
            Language::Vietnamese => (self.text_vi, self.alt_vi),
            Language::English => (self.text_en, self.alt_en),
        };
        AdView {
            id: self.id,
            text,
            alt_text,
            link: self.link,
            image_png: self.image_png,
        }
    }

    /// `true` when this ad may appear at `placement`.
    #[must_use]
    pub fn allows(&self, placement: Placement) -> bool {
        self.placements.contains(&placement)
    }
}

impl fmt::Debug for AdItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdItem")
            .field("id", &self.id)
            .field("link", &self.link)
            .field("image_bytes", &self.image_png.len())
            .field("placements", &self.placements)
            .finish_non_exhaustive()
    }
}

/// What desktop-shell renders in one sponsor slot (it adds the "Sponsor" label itself).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct AdView {
    /// Ad id.
    pub id: &'static str,
    /// One-line text in the requested language.
    pub text: &'static str,
    /// Alternative text in the requested language.
    pub alt_text: &'static str,
    /// Constant link, opened in the default browser only when the user clicks.
    pub link: &'static str,
    /// PNG bytes; decode when the window opens, release when it closes.
    pub image_png: &'static [u8],
}

impl fmt::Debug for AdView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdView")
            .field("id", &self.id)
            .field("text", &self.text)
            .field("link", &self.link)
            .field("image_bytes", &self.image_png.len())
            .finish_non_exhaustive()
    }
}

/// Answer to "does this window show an ad, and which one?".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdDecision {
    /// No ad slot.
    NoAd,
    /// Show exactly this ad.
    Show(AdView),
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEM: AdItem = AdItem {
        id: "x",
        text_vi: "chữ",
        text_en: "text",
        alt_vi: "mô tả",
        alt_en: "alt",
        link: "https://ads.example.com/r/x",
        image_png: &[1, 2, 3],
        placements: &[Placement::Widget],
    };

    #[test]
    fn debug_of_an_item_shows_id_link_size_and_placements_but_not_the_image() {
        let text = format!("{ITEM:?}");
        assert!(text.contains("id: \"x\""));
        assert!(text.contains("image_bytes: 3"));
        assert!(text.contains("Widget"));
        assert!(!text.contains("[1, 2, 3]"));
    }

    #[test]
    fn an_item_allows_only_its_own_placements() {
        assert!(ITEM.allows(Placement::Widget));
        assert!(!ITEM.allows(Placement::SettingsWindow));
    }
}
