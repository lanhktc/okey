//! `CompatProfileCatalog` aggregate and its factory.

use super::app_id::AppId;
use super::profile::{AppMatcher, CompatProfile, ProfileId, ProfileSource};

/// Why a user profile was left out of the catalog (shown by desktop-shell).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProfileRejection {
    /// The strategy is not implemented in this product.
    StrategyUnavailable,
    /// The profile matches no application.
    EmptyMatcher,
    /// User profiles must list applications (no groups, no default).
    NotAnAppList,
    /// Another user profile matches the same application with a different behaviour.
    ConflictingDuplicate,
}

/// A user profile that was refused, with the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RejectedProfile {
    /// The refused profile's identifier.
    pub id: ProfileId,
    /// Why.
    pub reason: ProfileRejection,
}

/// Errors in the built-in profiles (a product defect, caught by tests).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CatalogError {
    /// Not exactly one default profile.
    #[error("built-in profiles must contain exactly one default profile, found {0}")]
    DefaultCount(usize),
    /// A built-in profile is invalid.
    #[error("built-in profile {0:?} is invalid: {1:?}")]
    InvalidBuiltin(ProfileId, ProfileRejection),
}

/// The effective set of profiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatProfileCatalog {
    default: CompatProfile,
    builtin: Vec<CompatProfile>,
    user: Vec<CompatProfile>,
}

impl CompatProfileCatalog {
    /// user profile for the app > built-in profile for the app >
    /// built-in group containing the app > default.
    pub fn resolve(&self, app: Option<&AppId>) -> &CompatProfile {
        let Some(app) = app else { return &self.default };
        self.user
            .iter()
            .find(|p| p.matcher.matches_app(app))
            .or_else(|| self.builtin.iter().find(|p| p.matcher.matches_app(app)))
            .or_else(|| self.builtin.iter().find(|p| p.matcher.matches_group(app)))
            .unwrap_or(&self.default)
    }

    /// The default profile.
    pub fn default_profile(&self) -> &CompatProfile {
        &self.default
    }

    /// The accepted user profiles.
    pub fn user_profiles(&self) -> &[CompatProfile] {
        &self.user
    }
}

/// Builds catalogs (CompatProfileCatalogFactory).
#[derive(Debug, Clone, Copy, Default)]
pub struct CompatProfileCatalogFactory;

impl CompatProfileCatalogFactory {
    /// Builds the catalog from built-in and user profiles. Invalid user profiles are left out
    /// and reported.
    ///
    /// # Errors
    ///
    /// Returns a [`CatalogError`] when the built-in profiles are invalid.
    pub fn build(
        builtin: &[CompatProfile],
        user: Vec<CompatProfile>,
    ) -> Result<(CompatProfileCatalog, Vec<RejectedProfile>), CatalogError> {
        let (defaults, others): (Vec<_>, Vec<_>) = builtin
            .iter()
            .cloned()
            .partition(|p| p.matcher == AppMatcher::Default);
        let [default]: [CompatProfile; 1] = defaults
            .try_into()
            .map_err(|d: Vec<CompatProfile>| CatalogError::DefaultCount(d.len()))?;
        for p in std::iter::once(&default).chain(&others) {
            if !p.strategy.is_available() {
                return Err(CatalogError::InvalidBuiltin(
                    p.id.clone(),
                    ProfileRejection::StrategyUnavailable,
                ));
            }
            if p.matcher.is_empty() {
                return Err(CatalogError::InvalidBuiltin(
                    p.id.clone(),
                    ProfileRejection::EmptyMatcher,
                ));
            }
        }
        let (accepted, rejected) = Self::screen_user(user);
        Ok((
            CompatProfileCatalog {
                default,
                builtin: others,
                user: accepted,
            },
            rejected,
        ))
    }

    fn screen_user(user: Vec<CompatProfile>) -> (Vec<CompatProfile>, Vec<RejectedProfile>) {
        let mut rejected = Vec::new();
        let mut candidates = Vec::new();
        for mut p in user {
            p.source = ProfileSource::User;
            let reason = match &p.matcher {
                AppMatcher::Apps(list) if list.is_empty() => Some(ProfileRejection::EmptyMatcher),
                AppMatcher::Apps(_) if !p.strategy.is_available() => {
                    Some(ProfileRejection::StrategyUnavailable)
                }
                AppMatcher::Apps(_) => None,
                AppMatcher::Group { .. } | AppMatcher::Default => {
                    Some(ProfileRejection::NotAnAppList)
                }
            };
            match reason {
                Some(reason) => rejected.push(RejectedProfile {
                    id: p.id.clone(),
                    reason,
                }),
                None => candidates.push(p),
            }
        }
        let conflicting: Vec<bool> = candidates
            .iter()
            .map(|p| {
                candidates.iter().any(|q| {
                    !std::ptr::eq(p, q)
                        && !p.same_behaviour(q)
                        && shares_app(&p.matcher, &q.matcher)
                })
            })
            .collect();
        let mut accepted = Vec::new();
        for (p, conflict) in candidates.into_iter().zip(conflicting) {
            if conflict {
                rejected.push(RejectedProfile {
                    id: p.id,
                    reason: ProfileRejection::ConflictingDuplicate,
                });
            } else {
                accepted.push(p);
            }
        }
        (accepted, rejected)
    }
}

fn shares_app(a: &AppMatcher, b: &AppMatcher) -> bool {
    match a {
        AppMatcher::Apps(list) => list.iter().any(|app| b.matches_app(app)),
        AppMatcher::Group { .. } | AppMatcher::Default => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::profile::{DeliveryStrategy, ProfileFlags};

    fn app(s: &str) -> AppId {
        AppId::from_image_path(s).unwrap()
    }

    fn builtin(id: &str, matcher: AppMatcher, strategy: DeliveryStrategy) -> CompatProfile {
        CompatProfile {
            id: ProfileId(id.into()),
            matcher,
            strategy,
            flags: ProfileFlags::default(),
            address_bar_classes: vec![],
            source: ProfileSource::Builtin,
        }
    }

    fn sample() -> Vec<CompatProfile> {
        vec![
            builtin(
                "default",
                AppMatcher::Default,
                DeliveryStrategy::BackspaceThenInsert,
            ),
            builtin(
                "browsers",
                AppMatcher::Group {
                    name: "b".into(),
                    members: vec![app("chrome.exe"), app("x.exe")],
                },
                DeliveryStrategy::BackspaceThenInsert,
            ),
            builtin(
                "x-exact",
                AppMatcher::Apps(vec![app("x.exe")]),
                DeliveryStrategy::PassOnly,
            ),
        ]
    }

    #[test]
    fn resolution_order() {
        let user = vec![CompatProfile::user(
            "mine",
            vec![app("chrome.exe")],
            DeliveryStrategy::PassOnly,
        )];
        let (cat, rejected) = CompatProfileCatalogFactory::build(&sample(), user).unwrap();
        assert!(rejected.is_empty());
        assert_eq!(cat.resolve(Some(&app("chrome.exe"))).id.0.as_ref(), "mine");
        assert_eq!(cat.resolve(Some(&app("x.exe"))).id.0.as_ref(), "x-exact");
        assert_eq!(
            cat.resolve(Some(&app("unknown.exe"))).id.0.as_ref(),
            "default"
        );
        assert_eq!(cat.resolve(None).id.0.as_ref(), "default");
        assert_eq!(cat.default_profile().id.0.as_ref(), "default");
        assert_eq!(cat.user_profiles().len(), 1);
        let (cat, _) = CompatProfileCatalogFactory::build(&sample(), vec![]).unwrap();
        assert_eq!(
            cat.resolve(Some(&app("chrome.exe"))).id.0.as_ref(),
            "browsers"
        );
    }

    #[test]
    fn invalid_user_profiles_are_reported_and_left_out() {
        let mut group = CompatProfile::user("grp", vec![app("a.exe")], DeliveryStrategy::PassOnly);
        group.matcher = AppMatcher::Group {
            name: "g".into(),
            members: vec![app("a.exe")],
        };
        let user = vec![
            CompatProfile::user("clip", vec![app("a.exe")], DeliveryStrategy::Clipboard),
            CompatProfile::user(
                "sel",
                vec![app("a.exe")],
                DeliveryStrategy::SelectThenReplace,
            ),
            CompatProfile::user("empty", vec![], DeliveryStrategy::PassOnly),
            group,
            CompatProfile::user("p1", vec![app("b.exe")], DeliveryStrategy::PassOnly),
            CompatProfile::user(
                "p2",
                vec![app("b.exe"), app("c.exe")],
                DeliveryStrategy::BackspaceThenInsert,
            ),
            CompatProfile::user("same1", vec![app("d.exe")], DeliveryStrategy::PassOnly),
            CompatProfile::user("same2", vec![app("d.exe")], DeliveryStrategy::PassOnly),
        ];
        let (cat, rejected) = CompatProfileCatalogFactory::build(&sample(), user).unwrap();
        let reasons: Vec<_> = rejected
            .iter()
            .map(|r| (r.id.0.as_ref().to_owned(), r.reason))
            .collect();
        assert!(reasons.contains(&("clip".into(), ProfileRejection::StrategyUnavailable)));
        assert!(reasons.contains(&("sel".into(), ProfileRejection::StrategyUnavailable)));
        assert!(reasons.contains(&("empty".into(), ProfileRejection::EmptyMatcher)));
        assert!(reasons.contains(&("grp".into(), ProfileRejection::NotAnAppList)));
        assert!(reasons.contains(&("p1".into(), ProfileRejection::ConflictingDuplicate)));
        assert!(reasons.contains(&("p2".into(), ProfileRejection::ConflictingDuplicate)));
        assert_eq!(
            cat.user_profiles().len(),
            2,
            "same-behaviour duplicates are kept"
        );
        assert_eq!(cat.resolve(Some(&app("b.exe"))).id.0.as_ref(), "default");
    }

    #[test]
    fn builtin_defects_are_errors() {
        let mut no_default = sample();
        no_default.remove(0);
        assert_eq!(
            CompatProfileCatalogFactory::build(&no_default, vec![]).unwrap_err(),
            CatalogError::DefaultCount(0)
        );
        let mut two = sample();
        two.push(builtin(
            "d2",
            AppMatcher::Default,
            DeliveryStrategy::PassOnly,
        ));
        assert_eq!(
            CompatProfileCatalogFactory::build(&two, vec![]).unwrap_err(),
            CatalogError::DefaultCount(2)
        );
        let mut clip = sample();
        clip.push(builtin(
            "c",
            AppMatcher::Apps(vec![app("c.exe")]),
            DeliveryStrategy::Clipboard,
        ));
        assert!(matches!(
            CompatProfileCatalogFactory::build(&clip, vec![]),
            Err(CatalogError::InvalidBuiltin(
                _,
                ProfileRejection::StrategyUnavailable
            ))
        ));
        let mut empty = sample();
        empty.push(builtin(
            "e",
            AppMatcher::Apps(vec![]),
            DeliveryStrategy::PassOnly,
        ));
        assert!(matches!(
            CompatProfileCatalogFactory::build(&empty, vec![]),
            Err(CatalogError::InvalidBuiltin(
                _,
                ProfileRejection::EmptyMatcher
            ))
        ));
        assert!(!CatalogError::DefaultCount(0).to_string().is_empty());
    }
}
