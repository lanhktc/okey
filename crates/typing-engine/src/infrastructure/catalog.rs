//! `RuleSetCatalog`: the rule sets shipped with the product.

use crate::domain::options::InputMethod;
use crate::domain::rules::RuleSet;
use crate::infrastructure::rule_sets::{TELEX, VNI};

/// Input methods available in this release.
pub const AVAILABLE: &[InputMethod] = &[InputMethod::Telex, InputMethod::Vni];

/// Rule set of an input method.
pub fn rule_set(method: InputMethod) -> &'static RuleSet {
    match method {
        InputMethod::Telex => &TELEX,
        InputMethod::Vni => &VNI,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_available_method_has_a_matching_rule_set() {
        for &method in AVAILABLE {
            assert_eq!(rule_set(method).method, method);
        }
    }
}
