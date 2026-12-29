//! Built-in compatibility profiles shipped with this release. Changing a profile or a strategy
//! requires re-running the compatibility test catalog.

use crate::domain::app_id::AppId;
use crate::domain::profile::{
    AppMatcher, CompatProfile, DeliveryStrategy, ProfileFlags, ProfileId, ProfileSource,
};

/// UI Automation class of the Chromium address bar (Spike C: 10/10 on Chrome and Edge).
pub const CHROMIUM_OMNIBOX_CLASS: &str = "OmniboxViewViews";

/// UI Automation class of the Firefox address bar (measured on Firefox 162: plain Backspace is
/// wrong whenever a suggestion shows).
pub const GECKO_URLBAR_CLASS: &str = "urlbar-input textbox-input";

/// Chromium-based browsers (Chrome, Edge, Cốc Cốc, Brave).
const CHROMIUM_BROWSERS: &[&str] = &["chrome.exe", "msedge.exe", "browser.exe", "brave.exe"];
/// Gecko browsers.
const GECKO_BROWSERS: &[&str] = &["firefox.exe"];
/// Electron applications.
const ELECTRON_APPS: &[&str] = &[
    "code.exe",
    "slack.exe",
    "ms-teams.exe",
    "teams.exe",
    "zalo.exe",
    "discord.exe",
];
/// Full-screen overlays of Windows itself (screen capture, search, Start, task switcher).
const SYSTEM_OVERLAYS: &[&str] = &[
    "screenclippinghost.exe",
    "snippingtool.exe",
    "searchhost.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "explorer.exe",
    "lockapp.exe",
];
/// Full-screen media applications (not games).
const MEDIA_APPS: &[&str] = &[
    "powerpnt.exe",
    "vlc.exe",
    "wmplayer.exe",
    "mpc-hc64.exe",
    "potplayermini64.exe",
];

/// Tools people work and type in, also in full screen: not games.
const WORK_TOOLS: &[&str] = &[
    "windowsterminal.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "notepad++.exe",
    "mstsc.exe",
    "msrdc.exe",
    "devenv.exe",
    "idea64.exe",
];

/// Applications of the compatibility test catalog each built-in profile is checked against
/// (profile id → applications). Every built-in profile has at least one.
pub const COMPAT_TEST_APPS: &[(&str, &[&str])] = &[
    ("default", &["notepad.exe", "winword.exe"]),
    (
        "chromium-browsers",
        &["chrome.exe", "msedge.exe", "browser.exe"],
    ),
    ("gecko-browsers", &["firefox.exe"]),
    ("electron-apps", &["code.exe", "slack.exe"]),
    ("media-players", &["powerpnt.exe"]),
    ("work-tools", &["windowsterminal.exe", "notepad++.exe"]),
    ("system-overlays", &["snippingtool.exe", "explorer.exe"]),
];

fn apps(names: &[&str]) -> Vec<AppId> {
    names
        .iter()
        .filter_map(|n| AppId::from_image_path(n))
        .collect()
}

fn profile(id: &str, matcher: AppMatcher, flags: ProfileFlags, classes: &[&str]) -> CompatProfile {
    CompatProfile {
        id: ProfileId(id.into()),
        matcher,
        strategy: DeliveryStrategy::BackspaceThenInsert,
        flags,
        address_bar_classes: classes.iter().map(|c| Box::<str>::from(*c)).collect(),
        source: ProfileSource::Builtin,
    }
}

fn group(name: &str, members: &[&str]) -> AppMatcher {
    AppMatcher::Group {
        name: name.into(),
        members: apps(members),
    }
}

/// The built-in profiles of this release.
pub fn builtin_profiles() -> Vec<CompatProfile> {
    let web = ProfileFlags {
        needs_uia: true,
        fullscreen_media: true,
        ..ProfileFlags::default()
    };
    vec![
        profile("default", AppMatcher::Default, ProfileFlags::default(), &[]),
        profile(
            "chromium-browsers",
            group("chromium-browsers", CHROMIUM_BROWSERS),
            ProfileFlags {
                autocomplete_prone: true,
                ..web
            },
            &[CHROMIUM_OMNIBOX_CLASS],
        ),
        profile(
            "gecko-browsers",
            group("gecko-browsers", GECKO_BROWSERS),
            ProfileFlags {
                autocomplete_prone: true,
                ..web
            },
            &[GECKO_URLBAR_CLASS],
        ),
        profile(
            "electron-apps",
            group("electron-apps", ELECTRON_APPS),
            web,
            &[],
        ),
        profile(
            "media-players",
            group("media-players", MEDIA_APPS),
            ProfileFlags {
                fullscreen_media: true,
                ..ProfileFlags::default()
            },
            &[],
        ),
        profile(
            "work-tools",
            group("work-tools", WORK_TOOLS),
            ProfileFlags {
                plain_fields: true,
                fullscreen_media: true,
                ..ProfileFlags::default()
            },
            &[],
        ),
        profile(
            "system-overlays",
            group("system-overlays", SYSTEM_OVERLAYS),
            ProfileFlags {
                plain_fields: true,
                fullscreen_media: true,
                ..ProfileFlags::default()
            },
            &[],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::catalog::CompatProfileCatalogFactory;

    #[test]
    fn product_catalog_is_valid_with_exactly_one_default() {
        let (catalog, rejected) =
            CompatProfileCatalogFactory::build(&builtin_profiles(), vec![]).unwrap();
        assert!(rejected.is_empty());
        assert_eq!(
            catalog.default_profile().strategy,
            DeliveryStrategy::BackspaceThenInsert
        );
        for p in builtin_profiles() {
            assert!(p.strategy.is_available(), "{:?}", p.id);
            assert!(
                !p.flags.autocomplete_prone || !p.address_bar_classes.is_empty(),
                "{:?}",
                p.id
            );
        }
    }

    #[test]
    fn every_builtin_profile_is_tied_to_the_compatibility_test_catalog() {
        for p in builtin_profiles() {
            let entry = COMPAT_TEST_APPS
                .iter()
                .find(|(id, _)| *id == p.id.0.as_ref());
            assert!(
                entry.is_some_and(|(_, a)| !a.is_empty()),
                "{:?} has no test application",
                p.id
            );
        }
        let (catalog, _) = CompatProfileCatalogFactory::build(&builtin_profiles(), vec![]).unwrap();
        for (id, test_apps) in COMPAT_TEST_APPS {
            for a in *test_apps {
                assert_eq!(
                    catalog
                        .resolve(AppId::from_image_path(a).as_ref())
                        .id
                        .0
                        .as_ref(),
                    *id,
                    "{a}"
                );
            }
        }
    }

    #[test]
    fn browsers_are_autocomplete_prone_and_web_apps_need_uia() {
        let (catalog, _) = CompatProfileCatalogFactory::build(&builtin_profiles(), vec![]).unwrap();
        let get = |a: &str| catalog.resolve(AppId::from_image_path(a).as_ref()).clone();
        assert!(get("chrome.exe").flags.autocomplete_prone);
        assert!(get("chrome.exe").is_address_bar_class(CHROMIUM_OMNIBOX_CLASS));
        assert!(get("firefox.exe").flags.autocomplete_prone);
        assert!(get("firefox.exe").is_address_bar_class(GECKO_URLBAR_CLASS));
        assert!(!get("firefox.exe").is_address_bar_class(CHROMIUM_OMNIBOX_CLASS));
        assert!(!get("code.exe").flags.autocomplete_prone);
        assert!(get("firefox.exe").flags.needs_uia && get("zalo.exe").flags.needs_uia);
        assert!(!get("notepad.exe").flags.needs_uia);
        assert!(!get("vlc.exe").auto_english_when_fullscreen());
        assert!(get("racer.exe").auto_english_when_fullscreen());
    }
}
