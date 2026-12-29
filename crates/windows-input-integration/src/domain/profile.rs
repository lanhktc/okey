//! Compatibility profiles and delivery strategies.

use super::app_id::AppId;

/// How a replacement is applied to the target application (open set).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeliveryStrategy {
    /// Backspace × n, then insert (default).
    BackspaceThenInsert,
    /// One Delete (drops an inline-autocomplete selection), Backspace × n, then insert.
    /// Only used on a recognized address bar with the caret at the end.
    ClearSuggestionThenReplace,
    /// Shift+Left × n, then type over (0% in the spike — not in the product).
    SelectThenReplace,
    /// Never transform: every key passes through.
    PassOnly,
    /// Through the clipboard.
    Clipboard,
}

impl DeliveryStrategy {
    /// Whether the product implements this strategy.
    pub fn is_available(self) -> bool {
        matches!(
            self,
            DeliveryStrategy::BackspaceThenInsert
                | DeliveryStrategy::ClearSuggestionThenReplace
                | DeliveryStrategy::PassOnly
        )
    }
}

/// Special behaviours of a profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ProfileFlags {
    /// Fields may show an inline autocomplete suggestion (browser address bars).
    pub autocomplete_prone: bool,
    /// Excluded from automatic capitalization.
    pub capitalization_excluded: bool,
    /// Field kind is only known through UI Automation (browsers, Electron).
    pub needs_uia: bool,
    /// No password field Windows could tell about (Start menu, terminals): UI Automation is
    /// not loaded for these applications, and keys never wait.
    pub plain_fields: bool,
    /// Full screen means watching or working (video, slides, browser, terminal, remote
    /// desktop), not a game.
    pub fullscreen_media: bool,
}

/// Which applications a profile applies to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppMatcher {
    /// These applications, individually.
    Apps(Vec<AppId>),
    /// A named group of applications (built-in profiles only).
    Group {
        /// Group name.
        name: Box<str>,
        /// Members.
        members: Vec<AppId>,
    },
    /// Every application not matched by another profile.
    Default,
}

impl AppMatcher {
    /// Whether the matcher lists `app` individually.
    pub fn matches_app(&self, app: &AppId) -> bool {
        matches!(self, AppMatcher::Apps(list) if list.contains(app))
    }

    /// Whether the matcher is a group containing `app`.
    pub fn matches_group(&self, app: &AppId) -> bool {
        matches!(self, AppMatcher::Group { members, .. } if members.contains(app))
    }

    /// Whether the matcher selects nothing.
    pub fn is_empty(&self) -> bool {
        match self {
            AppMatcher::Apps(list) | AppMatcher::Group { members: list, .. } => list.is_empty(),
            AppMatcher::Default => false,
        }
    }
}

/// Where a profile comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProfileSource {
    /// Shipped with the product.
    Builtin,
    /// An exception set by the user in desktop-shell.
    User,
}

/// Identifier of a profile.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProfileId(pub Box<str>);

/// A compatibility profile (entity, identified by [`ProfileId`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatProfile {
    /// Identifier.
    pub id: ProfileId,
    /// Applications it applies to.
    pub matcher: AppMatcher,
    /// Delivery strategy.
    pub strategy: DeliveryStrategy,
    /// Flags.
    pub flags: ProfileFlags,
    /// UI Automation class names of the address bar (when `autocomplete_prone`).
    pub address_bar_classes: Vec<Box<str>>,
    /// Origin.
    pub source: ProfileSource,
}

impl CompatProfile {
    /// A user exception for the given applications.
    pub fn user(id: &str, apps: Vec<AppId>, strategy: DeliveryStrategy) -> Self {
        Self {
            id: ProfileId(id.into()),
            matcher: AppMatcher::Apps(apps),
            strategy,
            flags: ProfileFlags::default(),
            address_bar_classes: Vec::new(),
            source: ProfileSource::User,
        }
    }

    /// Whether full screen in this application may switch to English.
    pub fn auto_english_when_fullscreen(&self) -> bool {
        !self.flags.fullscreen_media
    }

    /// Whether `class` is an address-bar class of this profile.
    pub fn is_address_bar_class(&self, class: &str) -> bool {
        self.address_bar_classes.iter().any(|c| c.as_ref() == class)
    }

    /// Same behaviour (strategy, flags, classes), ignoring identity and matcher.
    pub fn same_behaviour(&self, other: &Self) -> bool {
        self.strategy == other.strategy
            && self.flags == other.flags
            && self.address_bar_classes == other.address_bar_classes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(s: &str) -> AppId {
        AppId::from_image_path(s).unwrap()
    }

    #[test]
    fn availability_of_strategies() {
        assert!(DeliveryStrategy::BackspaceThenInsert.is_available());
        assert!(DeliveryStrategy::ClearSuggestionThenReplace.is_available());
        assert!(DeliveryStrategy::PassOnly.is_available());
        assert!(!DeliveryStrategy::SelectThenReplace.is_available());
        assert!(!DeliveryStrategy::Clipboard.is_available());
    }

    #[test]
    fn matchers() {
        let apps = AppMatcher::Apps(vec![app("a.exe")]);
        assert!(apps.matches_app(&app("a.exe")) && !apps.matches_group(&app("a.exe")));
        let group = AppMatcher::Group {
            name: "g".into(),
            members: vec![app("b.exe")],
        };
        assert!(group.matches_group(&app("b.exe")) && !group.matches_app(&app("b.exe")));
        assert!(AppMatcher::Apps(vec![]).is_empty());
        assert!(!AppMatcher::Default.is_empty());
        assert!(!AppMatcher::Default.matches_app(&app("b.exe")));
    }

    #[test]
    fn profile_helpers() {
        let mut p = CompatProfile::user("x", vec![app("x.exe")], DeliveryStrategy::PassOnly);
        assert_eq!(p.source, ProfileSource::User);
        assert!(p.auto_english_when_fullscreen());
        p.flags.fullscreen_media = true;
        assert!(!p.auto_english_when_fullscreen());
        p.address_bar_classes.push("OmniboxViewViews".into());
        assert!(p.is_address_bar_class("OmniboxViewViews"));
        assert!(!p.is_address_bar_class("Edit"));
        let q = CompatProfile::user("y", vec![], DeliveryStrategy::PassOnly);
        assert!(!p.same_behaviour(&q));
    }
}
