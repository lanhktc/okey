//! Property tests (not tied to a story): settings files are untrusted input.

use desktop_shell::domain::language::UiLanguage;
use desktop_shell::domain::settings::{UserSettings, app_from_text};
use desktop_shell::infrastructure::storage::codec::{
    decode_launcher, decode_modes, decode_settings, encode_modes, encode_settings,
};
use proptest::prelude::*;
use typing_engine::{InputMethod, InputMode, OutputCharset, ToneStyle};
use windows_input_integration::domain::app_id::AppId;

fn mode() -> impl Strategy<Value = InputMode> {
    prop_oneof![Just(InputMode::Vietnamese), Just(InputMode::English)]
}

fn apps() -> impl Strategy<Value = Vec<AppId>> {
    proptest::collection::btree_set("\\PC{1,40}", 0..6).prop_map(|names| {
        let mut ids: Vec<_> = names
            .iter()
            .filter_map(|n| app_from_text(n))
            // Reading normalizes once more: keep names that are already normal.
            .filter(|a| AppId::from_image_path(a.as_str()).as_ref() == Some(a))
            .collect();
        ids.sort();
        ids.dedup();
        ids
    })
}

prop_compose! {
    fn settings()(
        language in prop_oneof![
            Just(None),
            Just(Some(UiLanguage::Vietnamese)),
            Just(Some(UiLanguage::English)),
        ],
        vni: bool, new: bool, spell: bool, restore: bool, remember: bool, games: bool,
        initial in mode(),
        exceptions in apps(),
        charset in prop_oneof![
            Just(OutputCharset::UnicodePrecomposed),
            Just(OutputCharset::Tcvn3),
            Just(OutputCharset::VniWindows),
        ],
    ) -> UserSettings {
        let mut s = UserSettings { language, ..UserSettings::default() };
        s.input.typing.input_method = if vni { InputMethod::Vni } else { InputMethod::Telex };
        s.input.typing.tone_style = if new { ToneStyle::New } else { ToneStyle::Old };
        s.input.typing.spell_check = spell;
        s.input.typing.output_charset = charset;
        s.input.typing.auto_restore = restore;
        s.input.remember_per_app = remember;
        s.input.auto_english_fullscreen = games;
        s.input.initial_mode = initial;
        s.input.game_exceptions = exceptions;
        s
    }
}

proptest! {
    #[test]
    fn any_bytes_are_read_without_a_crash(bytes in proptest::collection::vec(any::<u8>(), 0..400)) {
        let _settings = decode_settings(&bytes);
        let _modes = decode_modes(&bytes);
        let _board = decode_launcher(&bytes);
    }

    #[test]
    fn any_toml_like_text_is_read_without_a_crash(
        key in "(language|last_mode|typing|mode|app|shortcut|floating|schema)",
        value in "(\\PC{0,30}|\\[[a-z0-9\", ]{0,20}\\]|-?[0-9]{1,20}|\"[a-z+]{0,12}\")",
    ) {
        let text = format!("{key} = {value}");
        let _settings = decode_settings(text.as_bytes());
        let _modes = decode_modes(text.as_bytes());
        let _board = decode_launcher(text.as_bytes());
    }

    #[test]
    fn what_was_written_is_read_back(s in settings()) {
        let read = decode_settings(encode_settings(&s).as_bytes());
        prop_assert!(read.as_ref().is_ok_and(|d| !d.some_reset));
        prop_assert_eq!(read.map(|d| d.value), Ok(s));
    }

    #[test]
    fn remembered_modes_are_read_back(names in apps(), mode in mode()) {
        let memory: Vec<_> = names.into_iter().map(|a| (a, mode)).collect();
        let read = decode_modes(encode_modes(&memory).as_bytes());
        prop_assert_eq!(read.map(|d| d.value), Ok(memory));
    }
}
