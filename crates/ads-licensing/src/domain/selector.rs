//! `AdSelector` aggregate and `AdEligibilityPolicy` (domain model §6.2, §6.3).
//!
//! Rotation lives in memory only: one cursor per placement, a
//! random start per run from the caller-supplied seed, no record of what was shown. There is
//! no state that turns sponsor content off:
//! only an empty catalog, or no item for a placement, yields `NoAd`.

use super::ad::AdDecision;
use super::catalog::AdCatalog;
use super::placement::{Language, Placement};

/// Decides whether a placement may show an ad (domain service).
pub struct AdEligibilityPolicy;

impl AdEligibilityPolicy {
    /// Every [`Placement`] is a OKey window, so sponsor content is always allowed there; the
    /// closed `Placement` set is what keeps it out of everything else.
    #[must_use]
    pub const fn ads_allowed(placement: Placement) -> bool {
        matches!(
            placement,
            Placement::Widget
                | Placement::SettingsWindow
                | Placement::AboutWindow
                | Placement::UtilityWindow
        )
    }
}

/// In-memory rotation over the catalog (aggregate root, no repository).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdSelector {
    cursors: [u64; Placement::ALL.len()],
}

impl AdSelector {
    /// Creates a selector whose start positions derive from `seed` (supplied by the caller,
    /// e.g. from the OS at start-up; the crate never reads a clock or the OS).
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut cursors = [0_u64; Placement::ALL.len()];
        for (slot, placement) in cursors.iter_mut().zip(Placement::ALL) {
            let salt = u64::try_from(placement.index()).unwrap_or(0);
            *slot = splitmix64(seed ^ salt.wrapping_mul(0xA076_1D64_78BD_642F));
        }
        Self { cursors }
    }

    /// Picks the ad for one opening of a window at `placement`, then advances that placement's
    /// cursor so consecutive openings rotate.
    pub fn decide(
        &mut self,
        placement: Placement,
        language: Language,
        catalog: &AdCatalog,
    ) -> AdDecision {
        if !AdEligibilityPolicy::ads_allowed(placement) {
            return AdDecision::NoAd;
        }
        let count = u64::try_from(catalog.eligible(placement).count()).unwrap_or(u64::MAX);
        let Some(cursor) = self.cursors.get_mut(placement.index()) else {
            return AdDecision::NoAd;
        };
        let Some(position) = cursor
            .checked_rem(count)
            .and_then(|p| usize::try_from(p).ok())
        else {
            return AdDecision::NoAd;
        };
        *cursor = cursor.wrapping_add(1);
        catalog
            .eligible(placement)
            .nth(position)
            .map_or(AdDecision::NoAd, |item| {
                AdDecision::Show(item.view(language))
            })
    }
}

/// SplitMix64 mixing step: spreads nearby seeds over the whole range.
const fn splitmix64(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ad::AdItem;

    const PNG: &[u8] = &[
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0,
        0, 1, 0, 0, 0, 1,
    ];

    const fn ad(id: &'static str, placements: &'static [Placement]) -> AdItem {
        AdItem {
            id,
            text_vi: "chữ",
            text_en: "text",
            alt_vi: "mô tả",
            alt_en: "alt",
            link: "https://ads.example.com/r",
            image_png: PNG,
            placements,
        }
    }

    static ITEMS: [AdItem; 3] = [
        ad("a", &[Placement::SettingsWindow, Placement::AboutWindow]),
        ad("b", &[Placement::SettingsWindow]),
        ad("c", &[Placement::SettingsWindow]),
    ];

    fn catalog() -> AdCatalog {
        AdCatalog::new(&ITEMS, &["ads.example.com"]).unwrap()
    }

    fn shown(d: AdDecision) -> &'static str {
        match d {
            AdDecision::Show(v) => v.id,
            AdDecision::NoAd => "-",
        }
    }

    #[test]
    fn rotates_through_every_eligible_ad() {
        let mut s = AdSelector::new(42);
        let c = catalog();
        let seen: Vec<&str> = (0..6)
            .map(|_| shown(s.decide(Placement::SettingsWindow, Language::English, &c)))
            .collect();
        for pair in seen.windows(2) {
            assert_ne!(pair[0], pair[1]);
        }
        assert_eq!(seen[0], seen[3]);
        let mut distinct = seen[..3].to_vec();
        distinct.sort_unstable();
        assert_eq!(distinct, ["a", "b", "c"]);
    }

    #[test]
    fn a_single_eligible_ad_is_shown_every_time() {
        let mut s = AdSelector::new(u64::MAX);
        let c = catalog();
        for _ in 0..3 {
            assert_eq!(
                shown(s.decide(Placement::AboutWindow, Language::English, &c,)),
                "a"
            );
        }
    }

    #[test]
    fn no_ad_only_without_eligible_items() {
        let mut s = AdSelector::new(0);
        let c = catalog();
        assert_eq!(
            s.decide(Placement::UtilityWindow, Language::English, &c),
            AdDecision::NoAd
        );
        assert_eq!(
            s.decide(Placement::Widget, Language::English, &AdCatalog::empty()),
            AdDecision::NoAd
        );
        assert_ne!(
            s.decide(Placement::SettingsWindow, Language::English, &c),
            AdDecision::NoAd
        );
    }

    #[test]
    fn every_placement_is_a_okey_window() {
        assert!(
            Placement::ALL
                .into_iter()
                .all(AdEligibilityPolicy::ads_allowed)
        );
    }

    #[test]
    fn start_position_depends_on_the_seed() {
        let c = catalog();
        let firsts: std::collections::HashSet<&str> = (0..32_u64)
            .map(|seed| {
                shown(AdSelector::new(seed).decide(
                    Placement::SettingsWindow,
                    Language::Vietnamese,
                    &c,
                ))
            })
            .collect();
        assert_eq!(firsts.len(), 3);
    }

    #[test]
    fn view_uses_the_requested_language() {
        let mut s = AdSelector::new(0);
        let c = catalog();
        let AdDecision::Show(v) = s.decide(Placement::AboutWindow, Language::Vietnamese, &c) else {
            panic!("expected an ad");
        };
        assert_eq!((v.text, v.alt_text), ("chữ", "mô tả"));
        assert!(format!("{v:?}").contains("image_bytes: 24"));
    }
}
