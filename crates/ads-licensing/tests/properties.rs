//! Property tests (not tied to a story): whatever the seed and the order of window openings,
//! the selector only ever returns an item of the catalog that is allowed at that placement, and never stops showing while eligible items exist. Rewritten by modification 20261218-1453 (license properties removed).
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test support: a broken expectation must abort the test"
)]

mod common;

use ads_licensing::{AdDecision, Language, Placement};
use common::{sample_catalog, service};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn bộ_chọn_chỉ_trả_mục_được_phép_ở_đúng_vị_trí(
        seed in any::<u64>(),
        openings in proptest::collection::vec(0_usize..4, 1..60),
    ) {
        let catalog = sample_catalog();
        let mut ads = service(seed);
        for i in openings {
            let placement = Placement::ALL[i];
            let eligible = catalog.eligible(placement).count();
            match ads.decide(placement, Language::English) {
                AdDecision::Show(view) => {
                    let item = catalog.items().iter().find(|it| it.id == view.id).unwrap();
                    prop_assert!(item.allows(placement));
                }
                AdDecision::NoAd => prop_assert_eq!(eligible, 0),
            }
        }
    }
}
