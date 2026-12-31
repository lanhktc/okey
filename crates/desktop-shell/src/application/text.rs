//! UiStringCatalog: every string of the interface, in every language. One table line holds both languages, so a missing
//! translation does not compile. No interface string exists anywhere else.

use privacy_permissions::domain::permission::PermissionDescriptor;
use typing_engine::{InputMethod, InputMode, OutputCharset, TypingOptions};
use windows_input_integration::domain::chord::ChordRejection;
use windows_input_integration::domain::support::UnsupportedReason;

use super::launching::OpenFailure;
use super::ports::LoadNotice;
use super::privacy_form::words;
use super::settings_form::HotkeyTrouble;
use super::stopwatch::Session;
use crate::domain::language::UiLanguage;
use crate::domain::launcher::BOARD_CAPACITY;
use crate::domain::macro_catalog::{ImportPlan, MacroEntry};
use crate::domain::settings::is_disguising;
use crate::domain::shortcut::{DropRejection, ShortcutHealth};
use crate::domain::tray::TypingLabel;

macro_rules! ui_strings {
    ($($key:ident: $vi:literal | $en:literal;)+) => {
        /// Key of a fixed interface string.
        #[allow(missing_docs, reason = "each key is documented by its two strings")]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum TextKey { $($key),+ }

        impl TextKey {
            /// Every key.
            pub const ALL: &'static [Self] = &[$(Self::$key),+];
        }

        fn vietnamese(key: TextKey) -> &'static str {
            match key { $(TextKey::$key => $vi),+ }
        }

        fn english(key: TextKey) -> &'static str {
            match key { $(TextKey::$key => $en),+ }
        }
    };
}

// `&` marks the access key of a menu item or control.
ui_strings! {
    // Tray menu
    MenuVietnamese: "Tiếng &Việt" | "&Vietnamese";
    MenuEnglish: "Tiếng &Anh" | "&English";
    MenuInputMethod: "&Kiểu gõ" | "&Typing method";
    MenuCharset: "&Bảng mã" | "Cha&racter set";
    MenuToneStyle: "Kiểu đặt &dấu" | "T&one placement";
    MenuSpellCheck: "Kiểm tra &chính tả" | "Spell &check";
    MenuWidget: "Mở &widget" | "Open &widget";
    MenuFloatingButton: "Hiện &nút nổi" | "Show &floating button";
    MenuRetry: "Thử &lại" | "Try &again";
    MenuTextTools: "Chuyển &mã văn bản…" | "Co&nvert text…";
    MenuSettings: "Cài đặ&t…" | "&Settings…";
    MenuPrivacy: "Quyền && &riêng tư…" | "&Permissions && privacy…";
    MenuUpdate: "Kiểm tra cậ&p nhật…" | "Check for &updates…";
    MenuExit: "T&hoát" | "E&xit";
    // Values
    MethodTelex: "&Telex" | "&Telex";
    MethodVni: "&VNI" | "&VNI";
    CharsetUnicode: "&Unicode" | "&Unicode";
    CharsetTcvn3: "&TCVN3" | "&TCVN3";
    CharsetVni: "&VNI Windows" | "&VNI Windows";
    LabelTelex: "Telex" | "Telex";
    LabelVni: "VNI" | "VNI";
    LabelTcvn3: "TCVN3" | "TCVN3";
    LabelVniWindows: "VNI Win" | "VNI Win";
    ToneOld: "Kiểu &cũ: hòa, thúy" | "&Old style: hòa, thúy";
    ToneNew: "Kiểu &mới: hoà, thuý" | "&New style: hoà, thuý";
    LanguageVietnamese: "Tiếng Việt" | "Tiếng Việt";
    LanguageEnglish: "English" | "English";
    ModeVietnamese: "Tiếng Việt" | "Vietnamese";
    ModeEnglish: "Tiếng Anh" | "English";
    // Settings window
    SettingsTitle: "OKey — Cài đặt" | "OKey — Settings";
    TypingOptions: "Tuỳ chọn khi gõ" | "Typing options";
    SettingsPages: "Nhóm cài đặt" | "Settings groups";
    PageTyping: "Gõ tiếng Việt" | "Vietnamese typing";
    PageMode: "Chuyển chế độ" | "Switching modes";
    PageMacros: "Gõ tắt" | "Macros";
    PageGeneral: "Chung" | "General";
    PageFloating: "Nút nổi và widget" | "Button and widget";
    PagePrivacy: "Quyền & riêng tư" | "Permissions & privacy";
    Close: "Đón&g" | "&Close";
    InputMethod: "&Kiểu gõ:" | "&Typing method:";
    ToneStyle: "Kiểu đặt &dấu:" | "Tone &placement:";
    OutputCharset: "Bảng mã đầ&u ra:" | "Character s&et:";
    CharsetNoteTcvn3: "Cần phông TCVN3 như .VnTime; chữ hoa có dấu cần phông chữ hoa như .VnTimeH. Gõ xong tài liệu cũ, hãy chọn lại Unicode." | "Needs a TCVN3 font such as .VnTime; capitals with marks need one such as .VnTimeH. Choose Unicode again after the old document.";
    CharsetNoteVni: "Cần phông VNI như VNI-Times. Gõ xong tài liệu cũ, hãy chọn lại Unicode." | "Needs a VNI font such as VNI-Times. Choose Unicode again after the old document.";
    SpellCheck: "Kiểm tra &chính tả" | "&Spell check";
    AutoRestore: "&Trả lại phím đã gõ nếu không phải từ tiếng Việt" | "&Restore the typed keys when the word is not Vietnamese";
    AutoCapitalize: "Tự &viết hoa chữ đầu câu" | "C&apitalize the first letter of a sentence";
    NoCapitalizeApps: "Các ứng dụ&ng không tự viết hoa" | "Applications &without automatic capitals";
    NoCapitalizeName: "Tên &file chạy, ví dụ code.exe:" | "&File name, for example code.exe:";
    NoCapitalizeAdd: "Thê&m vào" | "A&dd";
    ToggleChord: "&Phím chuyển Việt/Anh:" | "&Switch Vietnamese/English with:";
    ChordCustom: "Tự đặt" | "Custom";
    ChordCtrl: "C&trl" | "C&trl";
    ChordAlt: "&Alt" | "&Alt";
    ChordShift: "&Shift" | "S&hift";
    ChordKey: "Phí&m:" | "&Key:";
    ChordNoKey: "(không)" | "(none)";
    ChordApply: "Áp &dụng" | "Appl&y";
    ChordLayoutConflict: "Windows trên máy này cũng dùng tổ hợp đó để đổi bố cục bàn phím, nên bấm một lần có thể đổi cả hai." | "Windows on this computer also uses these keys to switch keyboard layouts, so one press may change both.";
    RememberPerApp: "&Nhớ chế độ Việt/Anh theo từng ứng dụng" | "&Remember the mode for each application";
    RememberedApps: "Chế độ đã nhớ của &các ứng dụng" | "Re&membered applications";
    ForgetApp: "&Xoá" | "D&elete";
    ForgetAllApps: "Xoá &hết…" | "Delete a&ll…";
    ForgetAllQuestion: "Xoá chế độ đã nhớ của tất cả ứng dụng?" | "Delete the remembered mode of every application?";
    AutoEnglish: "Tự ch&uyển sang tiếng Anh khi chơi game toàn màn hình" | "Switch to English in full-screen &games";
    GameExceptions: "Ứng dụng toàn màn hình g&iữ nguyên chế độ" | "Full-screen a&pplications that keep their mode";
    GameExceptionName: "Tên &file chạy, ví dụ game.exe:" | "&File name, for example game.exe:";
    GameExceptionAdd: "Thêm &vào" | "A&dd";
    GameExceptionRemove: "&Bỏ" | "Remo&ve";
    GameExceptionInvalid: "Tên file chạy không hợp lệ." | "That is not a valid file name.";
    Language: "&Ngôn ngữ giao diện:" | "Interface &language:";
    UiStyle: "Kiểu g&iao diện:" | "Loo&k:";
    UiStyleStandard: "Mặc định" | "Default";
    UiStylePencil: "Bút chì" | "Pencil";
    DataFolder: "Nơi &lưu cài đặt:" | "Settings are &stored in:";
    DataFolderUnknown: "Không xác định được thư mục lưu; cài đặt chỉ có hiệu lực tới khi thoát OKey." | "The settings folder is unknown; settings last until OKey exits.";
    ResetDefaults: "&Khôi phục mặc định…" | "&Restore defaults…";
    ResetQuestion: "Đưa mọi cài đặt về mặc định, gồm cả ngôn ngữ và danh sách ứng dụng toàn màn hình?\n\nChế độ đã nhớ của các ứng dụng được giữ nguyên." | "Restore every setting to its default, including the language and the list of full-screen applications?\n\nThe remembered modes of applications are kept.";
    FloatingEnabled: "&Hiện nút nổi trên màn hình" | "Show the floating &button on the screen";
    FloatingReset: "Đưa về &vị trí mặc định" | "Move it to the &default place";
    HideHotkey: "&Phím Ctrl + Alt + H ẩn, hiện nút nổi và widget" | "&Use Ctrl + Alt + H to hide and show the button and the widget";
    HotkeyTaken: "Ứng dụng khác đang giữ Ctrl + Alt + H nên OKey chưa dùng được phím này. Đóng ứng dụng đó rồi mở lại Cài đặt." | "Another program is using Ctrl + Alt + H, so OKey cannot use it yet. Close that program, then open Settings again.";
    HotkeyIsToggle: "Ctrl + Alt + H đang là phím chuyển Việt/Anh nên chưa dùng để ẩn, hiện được. Đổi phím chuyển ở trang Chuyển chế độ trong Cài đặt." | "Ctrl + Alt + H switches between Vietnamese and English, so it cannot hide the button. Change that shortcut in Settings, page Switching modes.";
    WidgetClock: "Hiện giờ, &ngày, ngày âm và nút đổi ngày ở đầu widget" | "Show the &time, the dates and the date converter in the widget";
    WidgetTimer: "Hẹn giờ, bấm giờ khi &bấm vào giờ ở đầu widget" | "Time&r and stopwatch by clicking the time in the widget";
    FloatingNote: "Bấm nút nổi để mở widget, kéo để đổi chỗ. Widget đang mở thì đi cùng nút; giữ vào chỗ trống của widget cũng kéo được. Nút tự ẩn khi có ứng dụng toàn màn hình.\n\nMuốn thêm lối tắt: mở widget, bấm dấu + để chọn, hoặc kéo ứng dụng, thư mục, tài liệu vào. Với trang web, kéo biểu tượng ở đầu thanh địa chỉ của trình duyệt." | "Click the button to open the widget, drag it to move it. The open widget moves with it, and can be dragged by any empty part. The button hides while an application is full screen.\n\nTo add shortcuts: open the widget, click + to choose them, or drag applications, folders or documents into it. For a web page, drag the icon at the start of the address bar.";
    // Permissions & privacy
    PermissionGrant: "Cấp &quyền…" | "&Allow…";
    PermissionRevoke: "Th&u hồi" | "&Take back";
    PermissionGrantChecks: "Cấ&p quyền…" | "All&ow…";
    PermissionRevokeChecks: "Thu hồ&i" | "Take &back";
    PermissionRetry: "&Thử gỡ lại" | "Try &again";
    PermissionReview: "&Xem lại các quyền…" | "&Review permissions…";
    PolicyOpen: "&Chính sách riêng tư" | "&Privacy policy";
    StateByAdministrator: "Do quản trị viên của máy đặt." | "Decided by the administrator of this computer.";
    StateMissingHere: "Bạn đã cho phép, nhưng danh sách khởi động của Windows trên máy này không có OKey. OKey không tự thêm lại." | "You allowed it, but OKey is not in the start-up list of Windows on this computer. OKey does not add it again by itself.";
    StateSwitchedOff: "Windows đang tắt mục này: mở Task Manager, phần ứng dụng khởi động, để bật lại." | "Windows has this entry switched off: open Task Manager, start-up apps, to switch it on.";
    StateStillThere: "Mục khởi động vẫn còn trong Windows. Bấm Thử gỡ lại, hoặc tự tắt trong Task Manager, phần ứng dụng khởi động." | "The start-up entry is still in Windows. Press Try again, or switch it off in Task Manager, start-up apps.";
    StateUnclear: "Trong danh sách khởi động của Windows có mục tên OKey mà OKey không đọc được. OKey để nguyên mục đó." | "The start-up list of Windows has an entry named OKey that OKey cannot read. OKey leaves it alone.";
    AbsentIntro: "Những việc OKey không làm:" | "What OKey does not do:";
    LogShow: "&Hiện:" | "&Show:";
    LogAll: "Tất cả" | "Everything";
    ActivityLog: "&Nhật ký hoạt động" | "Activity &log";
    LogExport: "Xuất ra &file…" | "Save to a &file…";
    LogClear: "X&oá nhật ký…" | "&Delete the log…";
    LogClearQuestion: "Xoá toàn bộ nhật ký hoạt động? Không khôi phục được.\n\nMột dòng ghi lại việc xoá này. Các quyền không đổi." | "Delete the whole activity log? This cannot be undone.\n\nOne line records that you did. Permissions do not change.";
    LogExported: "Đã xuất nhật ký ra file." | "The log was saved to the file.";
    LogNotExported: "Chưa xuất được nhật ký. Hãy thử chọn thư mục khác." | "The log could not be saved. Try another folder.";
    // A failure of the last run
    CrashTitle: "OKey đã bị lỗi và dừng" | "OKey failed and stopped";
    CrashIntro: "Dưới đây là toàn bộ những gì OKey ghi lại về lần lỗi gần nhất, kèm số bản dựng Windows. OKey không gửi đi đâu. Muốn báo lỗi, bạn lưu ra file rồi tự gửi. Bỏ, hoặc đóng cửa sổ này, thì OKey xoá bản ghi." | "Below is everything OKey noted about the latest failure, with the build number of Windows. OKey sends it nowhere. To report the failure, save it to a file and send that yourself. If you discard it or close this window, OKey deletes the note.";
    CrashElevated: "OKey đang chạy với quyền quản trị nên không mở hộp chọn file để lưu báo lỗi này. Đóng cửa sổ rồi mở lại OKey theo cách thường thì báo lỗi hiện lại. Bỏ thì OKey xoá bản ghi. OKey không gửi đi đâu." | "OKey is running as administrator, so it opens no file dialog to save this report. Close the window and start OKey the normal way: the report is shown again. If you discard it, OKey deletes the note. OKey sends it nowhere.";
    CrashSave: "&Lưu ra file…" | "&Save to a file…";
    CrashDiscard: "&Bỏ" | "&Discard";
    CrashSaved: "Đã lưu báo lỗi ra file." | "The failure report was saved to the file.";
    CrashNotSaved: "Chưa lưu được báo lỗi. Hãy thử chọn thư mục khác." | "The failure report could not be saved. Try another folder.";
    LogNotCleared: "Chưa xoá hết được nhật ký." | "The log could not be deleted completely.";
    GrantNotRecorded: "Chưa cấp được quyền: OKey không ghi được vào thư mục dữ liệu. Quyền vẫn tắt." | "Not allowed: OKey could not write to its data folder. The permission stays off.";
    GrantElevated: "OKey đang chạy với quyền quản trị nên không nhận quyền mới: thay đổi có thể rơi vào tài khoản khác. Hãy mở lại OKey theo cách thường." | "OKey is running as administrator, so it takes no new permission: the change could go to another account. Start OKey the normal way.";
    ExportElevated: "OKey đang chạy với quyền quản trị nên không mở hộp chọn file: chương trình mở từ đó sẽ có cùng quyền. Hãy mở lại OKey theo cách thường." | "OKey is running as administrator, so it opens no file dialog: programs opened there would get the same rights. Start OKey the normal way.";
    GrantRefused: "Chưa cấp được quyền: Windows không cho thêm mục khởi động." | "Not allowed: Windows refused to add the start-up entry.";
    AnswerNotStored: "Quyền đã tắt, nhưng OKey chưa ghi được đầy đủ việc này vào thư mục dữ liệu." | "The permission is off, but OKey could not completely record that in its data folder.";
    LedgerUnusable: "Không đọc được file ghi các quyền, nên mọi quyền đang tắt. Xem ở Cài đặt, trang Quyền & riêng tư." | "The file with your permissions could not be read, so all of them are off. See Settings, Permissions & privacy.";
    WelcomeTitle: "Chào mừng bạn đến với OKey" | "Welcome to OKey";
    ReviewTitle: "OKey — Xem lại các quyền" | "OKey — Review permissions";
    RequestTitle: "OKey — Xin quyền" | "OKey — Permission";
    PolicyTitle: "OKey — Chính sách riêng tư" | "OKey — Privacy policy";
    SheetDone: "Xon&g" | "&Done";
    SheetSkip: "&Bỏ qua" | "S&kip";
    SheetAllow: "Cho &phép" | "&Allow";
    SheetCancel: "&Huỷ" | "&Cancel";
    FolderNotWritable: "OKey không ghi được vào thư mục của nó. Bạn vẫn gõ được, nhưng thay đổi chỉ có hiệu lực tới khi thoát. Muốn lưu, hãy dời thư mục OKey sang chỗ khác, ví dụ trong Documents." | "OKey cannot write to its folder. Typing works, but changes last until OKey exits. To keep them, move the OKey folder somewhere else, for example into Documents.";
    NotStartedAgain: "OKey không tự mở lại được. Hãy mở okey.exe trong thư mục của nó. Nếu vẫn không được, hãy xem phần mềm diệt virus có chặn OKey không." | "OKey could not start itself again. Open okey.exe in its folder. If that does not work either, see whether security software blocks OKey.";
    ExtractFirst: "OKey đang chạy từ trong file ZIP. Hãy giải nén cả thư mục OKey ra máy, rồi mở okey.exe trong thư mục đó.\n\nOKey sẽ thoát và không ghi gì ra máy." | "OKey was started inside the ZIP file. Extract the whole OKey folder first, then open okey.exe in that folder.\n\nOKey will exit now and writes nothing to this computer.";
    // Updates
    UpdateCheck: "Kiểm &tra cập nhật…" | "Check for &updates…";
    UpdateDaily: "&Bật tự kiểm tra cập nhật…" | "&Check for updates once a day…";
    UpdateTitle: "OKey — Cập nhật" | "OKey — Update";
    UpdateStart: "&Cập nhật" | "&Update";
    UpdateLater: "Để &sau" | "&Later";
    UpdateSkip: "&Bỏ qua phiên bản này" | "&Skip this version";
    // Removing OKey
    RemoveOpen: "Gỡ O&Key khỏi máy này…" | "Re&move OKey from this computer…";
    RemoveTitle: "OKey — Gỡ khỏi máy này" | "OKey — Remove from this computer";
    RemoveStart: "&Gỡ" | "&Remove";
    RemoveData: "Xoá cả &dữ liệu của tôi" | "Also delete my &data";
    RemoveElevated: "OKey đang chạy với quyền quản trị nên không gỡ: có thể đụng nhầm tài khoản khác. Hãy mở lại OKey theo cách thường." | "OKey is running as administrator, so it is not removed: that could touch another account. Start OKey the normal way.";
    StartupEntry: "mục khởi động cùng Windows: mở Task Manager, phần ứng dụng khởi động, để tự tắt" | "the start-up entry: open Task Manager, start-up apps, to switch it off yourself";
    // Macros
    MacrosOn: "&Bật gõ tắt" | "Turn macros &on";
    MacrosInEnglish: "Dùng cả khi đang gõ tiếng &Anh" | "Also in &English mode";
    MacroSearch: "&Tìm:" | "&Find:";
    MacroList: "Danh &sách" | "&List";
    MacroKey: "Từ &khoá:" | "&Key:";
    MacroContent: "&Nội dung:" | "Con&tent:";
    MacroSave: "&Lưu mục" | "&Save";
    MacroDelete: "&Xoá…" | "&Delete…";
    MacroImport: "Nhậ&p từ file…" | "&Import from a file…";
    MacroExport: "Xuất ra &file…" | "E&xport to a file…";
    MacroSaved: "Đã lưu. Dùng được ngay ở từ gõ tiếp theo." | "Saved. It works from the next word on.";
    MacroSavedOff: "Đã lưu, nhưng gõ tắt đang tắt: đánh dấu Bật gõ tắt để dùng." | "Saved, but macros are off: tick Turn macros on to use them.";
    MacroDeleted: "Đã xoá." | "Deleted.";
    MacroNoKey: "Hãy nhập từ khoá." | "Enter a key.";
    MacroKeyNotTypable: "Từ khoá không được có dấu cách hay dấu câu." | "The key must not have blanks or punctuation.";
    MacroKeyTooLong: "Từ khoá quá dài." | "The key is too long.";
    MacroNoContent: "Hãy nhập nội dung." | "Enter the content.";
    MacroSeveralLines: "Nội dung chỉ được một dòng, không có dấu tab." | "The content must be one line without tabs.";
    MacroContentTooLong: "Nội dung dài quá 2.000 ký tự." | "The content is longer than 2,000 characters.";
    MacroFull: "Danh sách gõ tắt đã đầy (tối đa 10.000 mục)." | "The list of macros is full (at most 10,000).";
    MacrosExported: "Đã xuất danh sách gõ tắt ra file." | "The macros were saved to the file.";
    MacrosNotExported: "Chưa xuất được danh sách. Hãy thử chọn thư mục khác." | "The macros could not be saved. Try another folder.";
    MacroFileUnreadable: "Không đọc được file đó, hoặc file lớn quá 8 MB." | "That file could not be read, or it is larger than 8 MB.";
    ImportTitle: "OKey — Nhập gõ tắt" | "OKey — Import macros";
    ImportStart: "&Nhập" | "&Import";
    // Widget
    WidgetTitle: "OKey" | "OKey";
    WidgetTelex: "Việt · &Telex" | "Viet · &Telex";
    WidgetVni: "Việt · VN&I" | "Viet · VN&I";
    WidgetShortcuts: "&Lối tắt" | "Sho&rtcuts";
    WidgetAdd: "Thêm lối tắt…" | "Add a shortcut…";
    ShortcutsNotPicked: "Chưa mở được hộp chọn file. Hãy kéo lối tắt vào widget." | "The dialog to choose files could not be opened. Drag the shortcut into the widget instead.";
    WidgetMode: "Chế độ" | "Mode";
    WidgetSettings: "&Cài đặt…" | "&Settings…";
    WidgetHomePage: "Trang GitHub của OKey" | "OKey on GitHub";
    WidgetTextTools: "Chuyển &mã…" | "C&onvert…";
    WidgetToPencil: "Đổi sang giao diện Bút chì" | "Switch to the Pencil look";
    WidgetToStandard: "Đổi sang giao diện Mặc định" | "Switch to the Default look";
    WidgetCollapse: "Thu gọ&n" | "&Collapse";
    DatesTitle: "Đổi n&gày" | "Convert a &date";
    DatesMonthPage: "&Bảng lịch" | "C&alendar";
    DatesSolar: "Dương lịch" | "Solar";
    DatesLunar: "Âm lịch" | "Lunar";
    DatesSolarDay: "Ngày dương lịch" | "Solar day";
    DatesSolarMonth: "Tháng dương lịch" | "Solar month";
    DatesSolarYear: "Năm dương lịch" | "Solar year";
    DatesLunarDay: "Ngày âm lịch" | "Lunar day";
    DatesLunarMonth: "Tháng âm lịch" | "Lunar month";
    DatesLunarYear: "Năm âm lịch" | "Lunar year";
    DatesLeap: "N&huận" | "&Leap";
    DatesHint: "Gõ ở hàng nào, hàng kia tự đổi theo. Từ 1/1/1968 tới 31/12/2100." | "Type into one row and the other follows. From 1 Jan 1968 to 31 Dec 2100.";
    PageBack: "Quay lại" | "Back";
    PageToday: "Hôm na&y" | "Toda&y";
    MonthPage: "Lịch tháng" | "Calendar of the month";
    MonthEarlier: "Tháng trước" | "The month before";
    MonthLater: "Tháng sau" | "The month after";
    DatesRange: "OKey tra được từ 1/1/1968 tới 31/12/2100." | "OKey knows the days from 1 Jan 1968 to 31 Dec 2100.";
    DatesIncomplete: "Nhập ngày, tháng và năm, ví dụ 2/9/2027." | "Type a day, a month and a year, for example 2, 9 and 2027.";
    DatesWrongMonth: "Tháng phải từ 1 tới 12." | "The month must be from 1 to 12.";
    DatesDayZero: "Ngày bắt đầu từ 1." | "Days begin with 1.";
    TimerTitle: "Hẹn giờ" | "Timer";
    TimerQuick: "Chọn nhanh" | "Quick choice";
    TimerAgain: "Đặt lại" | "Set again";
    TimerOther: "Số phút khác (1 tới 600)" | "Other minutes (1 to 600)";
    TimerStart: "Bắt đầ&u" | "Sta&rt";
    TimerStop: "&Dừng" | "Sto&p";
    TimerOver: "Hết giờ" | "Time is up";
    TimerInfo: "Hết giờ thì có thông báo, tiếng và thẻ \"Hết giờ\" ở nút nổi.\nVẫn chạy khi widget thu gọn. Thoát OKey thì mất." | "At the end: a notification, a sound, a label on the button.\nIt goes on while the widget is collapsed. Leaving OKey ends it.";
    TimerWrongNumber: "Nhập từ 1 tới 600 phút." | "Type 1 to 600 minutes.";
    TimerPartCountdown: "Đếm ngược" | "Countdown";
    TimerPartStopwatch: "&Bấm giờ" | "Stop&watch";
    WatchStart: "Bắt đầ&u" | "St&art";
    WatchPause: "Tạm &dừng" | "&Pause";
    WatchGoOn: "Tiế&p tục" | "Contin&ue";
    WatchReset: "Đặt &lại" | "&Reset";
    WatchAdd: "T&hêm" | "&New";
    WatchRemove: "&Xoá" | "De&lete";
    WatchSessions: "Các phiên bấm giờ" | "Stopwatch sessions";
    WatchRunning: "đang chạy" | "running";
    WatchPaused: "tạm dừng" | "paused";
    WatchUnused: "chưa chạy" | "not started";
    LeaveWatch: "Đang bấm giờ. Thoát OKey thì số đã đếm mất.\n\nVẫn thoát?" | "The stopwatch is running. If you exit OKey its time is lost.\n\nExit anyway?";
    WatchInfo: "Vẫn tính khi widget thu gọn. Thoát OKey thì mất." | "Goes on while the widget is collapsed. Lost when OKey exits.";
    LabelTimeUp: "Hết giờ" | "Time up";
    WidgetEmptyTitle: "Chưa có lối tắt nào" | "No shortcuts yet";
    WidgetEmpty: "Bấm dấu + để chọn lối tắt trên máy, hoặc kéo ứng dụng, thư mục, tài liệu vào đây. Với trang web, kéo biểu tượng ở đầu thanh địa chỉ." | "Click + to choose shortcuts on this computer, or drag applications, folders or documents here. For a web page, drag the icon at the start of the address bar.";
    ShortcutOpen: "&Mở" | "&Open";
    ShortcutRename: "Đổi &tên" | "&Rename";
    ShortcutMoveBefore: "Dời &lên trước" | "Move &before";
    ShortcutMoveAfter: "Dời &ra sau" | "Move &after";
    ShortcutDelete: "&Xoá…" | "&Delete…";
    OpenElevated: "OKey đang chạy với quyền quản trị nên không mở lối tắt: ứng dụng được mở sẽ có cùng quyền đó. Hãy mở lại OKey theo cách thường." | "OKey is running as administrator, so it opens no shortcut: the application would get the same rights. Start OKey the normal way.";
    HomePageElevated: "OKey đang chạy với quyền quản trị nên không mở trang GitHub: trình duyệt sẽ có cùng quyền đó. Hãy mở lại OKey theo cách thường." | "OKey is running as administrator, so it does not open the GitHub page: the browser would get the same rights. Start OKey the normal way.";
    // Converting text
    TextToolsTitle: "OKey — Chuyển mã văn bản" | "OKey — Convert text";
    TextToolsFrom: "Từ bảng mã" | "From character set";
    TextToolsTo: "Sang bảng mã" | "To character set";
    TextToolsSource: "&Văn bản nguồn" | "&Source text";
    TextToolsResult: "Kết q&uả" | "&Result";
    TextToolsPaste: "&Dán" | "&Paste";
    TextToolsRemoveMarks: "&Bỏ dấu" | "Remove &marks";
    TextToolsUpper: "CHỮ &HOA" | "&CAPITALS";
    TextToolsLower: "chữ thườ&ng" | "sma&ll letters";
    TextToolsCopy: "Chép &kết quả" | "Cop&y the result";
    TextToolsNote: "OKey chỉ chép chữ, không giữ phông, màu hay định dạng." | "OKey copies the text only, not the font, colors or layout.";
    TextToolsUnsure: "OKey chưa chắc văn bản này dùng bảng mã nào. Kết quả không đúng thì hãy chọn lại ở mục Từ bảng mã." | "OKey is not sure which character set this text uses. If the result is wrong, choose another one under From character set.";
    TextToolsFromTcvn3: "Chữ viết bằng phông chữ hoa như .VnTimeH ra chữ thường; bấm CHỮ HOA nếu cần." | "Text in a font of capitals such as .VnTimeH becomes small letters; press CAPITALS if you need them.";
    TextToolsToTcvn3: "Chỗ dán vào cần phông TCVN3 như .VnTime. Chữ hoa có dấu thanh thành chữ thường, vì TCVN3 không có; muốn hiện chữ hoa thì dùng phông như .VnTimeH." | "Where you paste it, use a TCVN3 font such as .VnTime. Capitals with a tone become small letters, because TCVN3 has none; a font such as .VnTimeH shows capitals.";
    TextToolsToVni: "Chỗ dán vào cần phông VNI như VNI-Times." | "Where you paste it, use a VNI font such as VNI-Times.";
    TextToolsCopied: "Đã chép kết quả." | "The result was copied.";
    TextToolsBusy: "Ứng dụng khác đang dùng clipboard. Hãy thử lại." | "Another application is using the clipboard. Try again.";
    TextToolsNoText: "Trong clipboard không có chữ để dán." | "The clipboard holds no text to paste.";
    TextToolsTooLong: "Văn bản dài quá 1 triệu ký tự nên OKey không đổi. Hãy chia thành nhiều phần." | "The text has more than 1 million characters, so OKey does not convert it. Split it into parts.";
    TextToolsNotOpened: "Không mở được cửa sổ Chuyển mã. Hãy thử lại." | "The window that converts text did not open. Try again.";
    // Messages
    AppName: "OKey" | "OKey";
    SaveFailed: "Chưa lưu được cài đặt. Thay đổi vẫn có hiệu lực tới khi thoát OKey." | "The settings could not be saved. Changes last until OKey exits.";
    ReadOnlySettings: "Cài đặt đang ở chế độ chỉ đọc để không ghi đè file hiện có. Thay đổi có hiệu lực tới khi thoát OKey." | "Settings are read-only so the existing file is not overwritten. Changes last until OKey exits.";
    InputNotRunning: "OKey không nhận được phím. Bấm phải biểu tượng khay và chọn Thử lại." | "OKey is not receiving keys. Right-click the tray icon and choose Try again.";
    AlreadyRunningStuck: "Một bản OKey khác đang chạy nhưng không trả lời. Hãy đóng bản đó bằng Trình quản lý tác vụ rồi mở lại OKey." | "Another copy of OKey is running but does not answer. Close it in Task Manager, then start OKey again.";
    ChordNoModifier: "Phím chuyển phải có Ctrl, Alt hoặc Shift." | "The shortcut needs Ctrl, Alt or Shift.";
    ChordNeedsTwo: "Không chọn phím thì phải giữ ít nhất hai phím trong số Ctrl, Alt, Shift." | "Without a key, choose at least two of Ctrl, Alt and Shift.";
    ChordWindowsKey: "Tổ hợp có phím Windows do hệ thống giữ." | "Shortcuts with the Windows key belong to the system.";
    ChordSystem: "Tổ hợp này là phím tắt quen dùng của Windows hoặc của ứng dụng. Hãy chọn tổ hợp khác." | "This is a common Windows or application shortcut. Choose another one.";
    ChordUtility: "OKey đang dùng tổ hợp này để ẩn, hiện nút nổi và widget." | "OKey uses this shortcut to hide and show the button and the widget.";
    ChordRefused: "Tổ hợp này không dùng được." | "This shortcut cannot be used.";
}

/// The string for `key` in `language`, access-key marks included.
pub fn text(key: TextKey, language: UiLanguage) -> &'static str {
    match language {
        UiLanguage::Vietnamese => vietnamese(key),
        UiLanguage::English => english(key),
    }
}

/// Name of a mode.
pub fn mode_name(mode: InputMode, language: UiLanguage) -> &'static str {
    let key = match mode {
        InputMode::Vietnamese => TextKey::ModeVietnamese,
        InputMode::English => TextKey::ModeEnglish,
    };
    text(key, language)
}

/// Tray tooltip while typing works, also the name of the floating button: the mode and, while
/// Vietnamese is typed, the typing method and the character set.
pub fn tooltip_mode(mode: InputMode, typing: &TypingOptions, language: UiLanguage) -> String {
    let name = mode_name(mode, language);
    if mode == InputMode::English {
        return format!("OKey — {name}");
    }
    let charset = match typing.output_charset {
        OutputCharset::UnicodePrecomposed => TextKey::CharsetUnicode,
        OutputCharset::Tcvn3 => TextKey::CharsetTcvn3,
        OutputCharset::VniWindows => TextKey::CharsetVni,
    };
    format!(
        "OKey — {name} · {} · {}",
        text(method_label(typing.input_method), language),
        text(charset, language).replace('&', "")
    )
}

/// What OKey thinks a text is written in.
pub fn guessed_charset(charset: &str, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => format!(
            "OKey đoán văn bản dùng bảng mã {charset}. Không đúng thì hãy chọn lại ở mục Từ bảng mã."
        ),
        UiLanguage::English => format!(
            "OKey thinks the text is in {charset}. If not, choose another one under From character set."
        ),
    }
}

/// Characters the chosen character set does not have.
pub fn kept_characters(count: usize, charset: &str, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => {
            format!(
                "{count} ký tự không có trong {charset} nên được giữ nguyên, có thể hiện thành chữ khác."
            )
        }
        UiLanguage::English if count == 1 => {
            format!(
                "1 character does not exist in {charset}; it stays and may show as another letter."
            )
        }
        UiLanguage::English => {
            format!(
                "{count} characters do not exist in {charset}; they stay and may show as other letters."
            )
        }
    }
}

/// Label under the floating button while Vietnamese is typed.
pub fn typing_label(typing: &TypingOptions, language: UiLanguage) -> TypingLabel {
    let legacy = match typing.output_charset {
        OutputCharset::UnicodePrecomposed => None,
        OutputCharset::Tcvn3 => Some(TextKey::LabelTcvn3),
        OutputCharset::VniWindows => Some(TextKey::LabelVniWindows),
    };
    TypingLabel {
        text: text(
            legacy.unwrap_or_else(|| method_label(typing.input_method)),
            language,
        ),
        is_warning: legacy.is_some(),
    }
}

fn method_label(method: InputMethod) -> TextKey {
    match method {
        InputMethod::Telex => TextKey::LabelTelex,
        InputMethod::Vni => TextKey::LabelVni,
    }
}

/// Name of a session of the stopwatch, and on a second line what it does. Without its time: a
/// text that changes every second only disturbs.
pub(crate) fn session_row(session: &Session, language: UiLanguage) -> String {
    let (watch, number) = (&session.watch, session.number);
    let does = text(
        match (watch.is_running(), watch.is_unused()) {
            (true, _) => TextKey::WatchRunning,
            (false, true) => TextKey::WatchUnused,
            (false, false) => TextKey::WatchPaused,
        },
        language,
    );
    match language {
        UiLanguage::Vietnamese => format!("Phiên {number}\n{does}"),
        UiLanguage::English => format!("Session {number}\n{does}"),
    }
}

/// The question before leaving while a countdown of `minutes` runs, `sessions` of the
/// stopwatch, or both.
pub(crate) fn leave_timer(minutes: Option<u16>, sessions: usize, language: UiLanguage) -> String {
    let watch = sessions > 0;
    let is_vietnamese = language == UiLanguage::Vietnamese;
    let Some(minutes) = minutes else {
        return match sessions {
            0 | 1 => text(TextKey::LeaveWatch, language).to_owned(),
            _ if is_vietnamese => format!(
                "Đang bấm giờ {sessions} phiên. Thoát OKey thì số đã đếm mất.\n\nVẫn thoát?"
            ),
            _ => format!(
                "{sessions} stopwatch sessions are running. If you exit OKey their times are \
                 lost.\n\nExit anyway?"
            ),
        };
    };
    let counted = match sessions {
        0 | 1 if is_vietnamese => "đang bấm giờ".to_owned(),
        0 | 1 => "the stopwatch".to_owned(),
        _ if is_vietnamese => format!("đang bấm giờ {sessions} phiên"),
        _ => format!("{sessions} stopwatch sessions"),
    };
    match language {
        UiLanguage::Vietnamese if watch => format!(
            "Đang hẹn giờ {minutes} phút và {counted}. Thoát OKey thì hẹn giờ sẽ không báo, số của bấm giờ cũng mất.\n\nVẫn thoát?"
        ),
        UiLanguage::English if watch => format!(
            "A timer of {minutes} min and {counted} are running. If you exit OKey the timer \
             will not ring, and the time of the stopwatch is lost.\n\nExit anyway?"
        ),
        UiLanguage::Vietnamese => format!(
            "Đang hẹn giờ {minutes} phút. Thoát OKey thì hẹn giờ mất và sẽ không báo.\n\nVẫn thoát?"
        ),
        UiLanguage::English => format!(
            "A timer of {minutes} min is running. If you exit OKey it is lost and will not \
             ring.\n\nExit anyway?"
        ),
    }
}

/// Tray tooltip while OKey cannot type into the current window (at most 127 characters, the
/// limit of Windows).
pub fn tooltip_unsupported(reason: UnsupportedReason, language: UiLanguage) -> String {
    let why = match (reason, language) {
        (UnsupportedReason::HigherPrivilege, UiLanguage::Vietnamese) => {
            "ứng dụng đang chạy với quyền quản trị"
        }
        (UnsupportedReason::HigherPrivilege, UiLanguage::English) => {
            "the application runs as administrator"
        }
        (UnsupportedReason::StrategyUnavailable, UiLanguage::Vietnamese) => {
            "ứng dụng không nhận chữ từ OKey"
        }
        (UnsupportedReason::StrategyUnavailable, UiLanguage::English) => {
            "the application does not accept text from OKey"
        }
        (UnsupportedReason::ChannelFailed, _) => return tooltip_failed(language),
    };
    match language {
        UiLanguage::Vietnamese => format!("OKey — không gõ được ở cửa sổ này: {why}"),
        UiLanguage::English => format!("OKey — cannot type in this window: {why}"),
    }
}

/// Tray tooltip while no key is received.
pub fn tooltip_failed(language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => "OKey — không nhận được phím; bấm phải, chọn Thử lại".to_owned(),
        UiLanguage::English => "OKey — not receiving keys; right-click, Try again".to_owned(),
    }
}

/// One line of the remembered-applications list.
pub fn remembered_app(app: &str, mode: InputMode, language: UiLanguage) -> String {
    format!("{app} — {}", mode_name(mode, language))
}

/// Warning about other input methods running.
pub fn other_imes(names: &[&str], language: UiLanguage) -> String {
    let names = names.join(", ");
    match language {
        UiLanguage::Vietnamese => format!(
            "{names} đang chạy cùng OKey. Hai bộ gõ xử lý cùng một phím có thể làm lặp dấu; hãy tắt một trong hai."
        ),
        UiLanguage::English => format!(
            "{names} is running together with OKey. Two input methods handling the same key can double the marks; close one of them."
        ),
    }
}

/// Name and version, the same in every language.
pub fn name_and_version(version: &str) -> String {
    format!("OKey {version}")
}

/// Version and license line.
pub fn about(version: &str, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => {
            format!("OKey {version} — phần mềm tự do, giấy phép GPL-3.0-or-later.")
        }
        UiLanguage::English => {
            format!("OKey {version} — free software, licensed under GPL-3.0-or-later.")
        }
    }
}

/// Why a settings file was not used as it was.
pub fn load_notice(notice: LoadNotice, language: UiLanguage) -> &'static str {
    match (notice, language) {
        (LoadNotice::RecoveredFromBackup, UiLanguage::Vietnamese) => {
            "File cài đặt bị hỏng nên OKey dùng bản lưu trước đó. File hỏng được giữ lại với đuôi .corrupt."
        }
        (LoadNotice::RecoveredFromBackup, UiLanguage::English) => {
            "A settings file was damaged, so OKey used the previous version. The damaged file is kept with the extension .corrupt."
        }
        (LoadNotice::ResetToDefaults, UiLanguage::Vietnamese) => {
            "File cài đặt bị hỏng nên OKey dùng giá trị mặc định. File hỏng được giữ lại với đuôi .corrupt."
        }
        (LoadNotice::ResetToDefaults, UiLanguage::English) => {
            "A settings file was damaged, so OKey used the defaults. The damaged file is kept with the extension .corrupt."
        }
        (LoadNotice::SomeEntriesReset, UiLanguage::Vietnamese) => {
            "Một vài mục trong file cài đặt không đọc được; các mục đó về mặc định."
        }
        (LoadNotice::SomeEntriesReset, UiLanguage::English) => {
            "Some entries of a settings file could not be read; they are back to their defaults."
        }
        (LoadNotice::NewerVersion, UiLanguage::Vietnamese) => {
            "File cài đặt do bản OKey mới hơn tạo ra. OKey dùng giá trị mặc định và không sửa file đó."
        }
        (LoadNotice::NewerVersion, UiLanguage::English) => {
            "A settings file was written by a newer OKey. OKey uses the defaults and leaves that file alone."
        }
        (LoadNotice::Unreadable, UiLanguage::Vietnamese) => {
            "Không đọc được file cài đặt. OKey dùng giá trị mặc định và không ghi gì vào thư mục đó."
        }
        (LoadNotice::Unreadable, UiLanguage::English) => {
            "A settings file could not be read. OKey uses the defaults and writes nothing to that folder."
        }
    }
}

/// Why a toggle chord was refused.
pub fn chord_rejection(reason: ChordRejection, language: UiLanguage) -> &'static str {
    let key = match reason {
        ChordRejection::NoModifier => TextKey::ChordNoModifier,
        ChordRejection::ModifierOnlyNeedsTwo => TextKey::ChordNeedsTwo,
        ChordRejection::WindowsKeyReserved => TextKey::ChordWindowsKey,
        ChordRejection::SystemShortcut => TextKey::ChordSystem,
        ChordRejection::UtilityShortcut => TextKey::ChordUtility,
    };
    text(key, language)
}

/// Why the keys that hide everything do nothing.
pub fn hotkey_trouble(trouble: HotkeyTrouble, language: UiLanguage) -> &'static str {
    let key = match trouble {
        HotkeyTrouble::Taken => TextKey::HotkeyTaken,
        HotkeyTrouble::IsToggle => TextKey::HotkeyIsToggle,
    };
    text(key, language)
}

/// State of a permission.
pub fn permission_state(title: &str, on: bool, language: UiLanguage) -> String {
    let state = match (on, language) {
        (true, UiLanguage::Vietnamese) => "đang bật",
        (false, UiLanguage::Vietnamese) => "đang tắt",
        (true, UiLanguage::English) => "on",
        (false, UiLanguage::English) => "off",
    };
    format!("{title}: {state}")
}

/// The start-up entry belongs to another copy of OKey.
pub fn other_copy(path: &str, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => format!("Windows đang khởi động một bản OKey khác: {path}."),
        UiLanguage::English => format!("Windows starts another copy of OKey: {path}."),
    }
}

/// The same, with what allowing it here does.
pub fn other_copy_replaced(path: &str, language: UiLanguage) -> String {
    let fact = other_copy(path, language);
    match language {
        UiLanguage::Vietnamese => format!("{fact} Cho phép ở đây sẽ thay bản đó bằng bản này."),
        UiLanguage::English => format!("{fact} Allowing it here puts this copy in its place."),
    }
}

/// Everything the user is told before deciding, one line each.
pub fn permission_details(d: &PermissionDescriptor, language: UiLanguage) -> String {
    let names = match language {
        UiLanguage::Vietnamese => ["Làm gì", "Khi nào", "Thay đổi gì", "Gửi gì", "Tắt ở đâu"],
        UiLanguage::English => ["What", "When", "Changes", "Sends", "Switch off"],
    };
    let texts = [d.what, d.when, d.changes, d.sends, d.switch_off];
    let lines = names.iter().zip(texts);
    let lines: Vec<_> = lines
        .map(|(name, text)| format!("{name}: {}", text.get(words(language))))
        .collect();
    lines.join("\n")
}

/// Last line of the log list when there is more than it shows.
pub fn log_more(count: usize, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => format!("… còn {count} mục cũ hơn; xuất ra file để xem đủ"),
        UiLanguage::English => format!("… {count} older entries; save to a file to see them all"),
    }
}

/// Lines of the log file that OKey did not write.
pub fn log_unreadable(count: usize, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => format!("{count} dòng không đọc được"),
        UiLanguage::English => format!("{count} lines could not be read"),
    }
}

/// First lines of the exported log: title and column names.
pub fn log_header(language: UiLanguage) -> &'static str {
    match language {
        UiLanguage::Vietnamese => "Nhật ký hoạt động của OKey\r\n\r\nSố\tThời điểm\tViệc\r\n",
        UiLanguage::English => "Activity log of OKey\r\n\r\nNumber\tTime\tEvent\r\n",
    }
}

/// Longest part of a content shown in the list.
const SHOWN_CONTENT: usize = 80;

/// One line of the macro list. A character that cannot be seen, or that turns the order of the
/// text around, is shown by its number: what is typed into applications must be visible here.
pub fn macro_line(entry: &MacroEntry) -> String {
    let mut content = String::new();
    for c in entry.content().chars().take(SHOWN_CONTENT) {
        // Emoji are made with these two.
        let joins = matches!(c, '\u{200D}' | '\u{FE0F}');
        if is_disguising(c) && !joins {
            content.push_str(&format!("<U+{:04X}>", u32::from(c)));
        } else {
            content.push(c);
        }
    }
    if entry.content().chars().nth(SHOWN_CONTENT).is_some() {
        content.push('…');
    }
    format!("{}  →  {content}", entry.key())
}

/// Why the macro file was not used as it was: macros have no defaults to fall back to.
pub fn macro_load_notice(notice: LoadNotice, language: UiLanguage) -> &'static str {
    match (notice, language) {
        (LoadNotice::RecoveredFromBackup, UiLanguage::Vietnamese) => {
            "File gõ tắt bị hỏng nên OKey dùng bản lưu trước đó. File hỏng được giữ lại với đuôi .corrupt."
        }
        (LoadNotice::RecoveredFromBackup, UiLanguage::English) => {
            "The macro file was damaged, so OKey used the previous version. The damaged file is kept with the extension .corrupt."
        }
        (LoadNotice::ResetToDefaults, UiLanguage::Vietnamese) => {
            "File gõ tắt bị hỏng và không có bản trước, nên danh sách gõ tắt đang trống. File hỏng được giữ lại với đuôi .corrupt."
        }
        (LoadNotice::ResetToDefaults, UiLanguage::English) => {
            "The macro file was damaged and there is no previous version, so the list is empty. The damaged file is kept with the extension .corrupt."
        }
        (LoadNotice::SomeEntriesReset, UiLanguage::Vietnamese) => {
            "Một vài mục trong file gõ tắt không dùng được nên bị bỏ qua. Lần lưu tới, file sẽ không còn các mục đó."
        }
        (LoadNotice::SomeEntriesReset, UiLanguage::English) => {
            "Some entries of the macro file cannot be used and were left out. The next save removes them from the file."
        }
        (LoadNotice::NewerVersion, UiLanguage::Vietnamese) => {
            "File gõ tắt do bản OKey mới hơn tạo ra. OKey không đọc và không sửa file đó, nên danh sách đang trống."
        }
        (LoadNotice::NewerVersion, UiLanguage::English) => {
            "The macro file was written by a newer OKey. OKey leaves it alone, so the list is empty."
        }
        (LoadNotice::Unreadable, UiLanguage::Vietnamese) => {
            "Không đọc được file gõ tắt nên danh sách đang trống. OKey không ghi gì vào file đó."
        }
        (LoadNotice::Unreadable, UiLanguage::English) => {
            "The macro file could not be read, so the list is empty. OKey writes nothing to it."
        }
    }
}

/// Last line of the macro list when there are more.
pub fn macros_more(count: usize, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => format!("… còn {count} mục; gõ vào ô Tìm để thấy"),
        UiLanguage::English => format!("… {count} more; use Find to see them"),
    }
}

/// Asks before a macro is replaced.
pub fn replace_macro(old: &MacroEntry, language: UiLanguage) -> String {
    let line = macro_line(old);
    match language {
        UiLanguage::Vietnamese => {
            format!("Từ khoá này đã có:\n\n{line}\n\nThay bằng nội dung mới?")
        }
        UiLanguage::English => {
            format!("This key exists already:\n\n{line}\n\nReplace it with the new content?")
        }
    }
}

/// Asks before a macro is deleted.
pub fn delete_macro(entry: &MacroEntry, language: UiLanguage) -> String {
    let line = macro_line(entry);
    match language {
        UiLanguage::Vietnamese => format!("Xoá mục gõ tắt này? Không khôi phục được.\n\n{line}"),
        UiLanguage::English => format!("Delete this macro? This cannot be undone.\n\n{line}"),
    }
}

/// Macros of a file shown as examples before it is imported.
const EXAMPLES: usize = 5;

/// What a file would bring. `skipped`: lines that are no macros; `too_many`: macros that were
/// not even read.
pub fn import_summary(
    plan: &ImportPlan,
    skipped: usize,
    too_many: usize,
    language: UiLanguage,
) -> String {
    let (vi, en) = (UiLanguage::Vietnamese, UiLanguage::English);
    let lines = [
        (vi, "Mục mới", plan.new_count()),
        (vi, "Trùng từ khoá, khác nội dung", plan.same_key_count()),
        (vi, "Đã có y như vậy", plan.unchanged),
        (vi, "Lặp lại trong file, chỉ lấy mục đầu", plan.repeated),
        (vi, "Dòng không dùng được, bỏ qua", skipped),
        (
            vi,
            "Không còn chỗ (tối đa 10.000 mục)",
            plan.no_room + too_many,
        ),
        (en, "New macros", plan.new_count()),
        (en, "Same key, other content", plan.same_key_count()),
        (en, "The same already", plan.unchanged),
        (
            en,
            "Repeated in the file, only the first is taken",
            plan.repeated,
        ),
        (en, "Lines that cannot be used, left out", skipped),
        (
            en,
            "No room (at most 10,000 macros)",
            plan.no_room + too_many,
        ),
    ];
    let lines = lines.iter().filter(|(l, _, _)| *l == language).enumerate();
    // The first two always, the rest when there is something to tell.
    let told = lines.filter(|(i, (_, _, count))| *i < 2 || *count > 0);
    let mut out: Vec<_> = told
        .map(|(_, (_, name, n))| format!("{name}: {n}"))
        .collect();
    let examples = plan.new_entries().iter().take(EXAMPLES).map(macro_line);
    let examples: Vec<_> = examples.collect();
    if !examples.is_empty() {
        out.push(match language {
            UiLanguage::Vietnamese => "\nVí dụ:".to_owned(),
            UiLanguage::English => "\nFor example:".to_owned(),
        });
        out.extend(examples);
    }
    out.join("\n")
}

/// Check box of the import: what happens to macros whose key exists.
pub fn import_replace(count: usize, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => {
            format!("&Thay {count} mục đang có bằng mục trong file (không chọn: giữ mục đang có)")
        }
        UiLanguage::English => {
            format!("&Replace {count} existing macros with those of the file (off: keep them)")
        }
    }
}

/// Result of an import.
pub fn import_done(added: usize, replaced: usize, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => format!("Đã nhập: thêm {added} mục, thay {replaced} mục."),
        UiLanguage::English => format!("Imported: {added} added, {replaced} replaced."),
    }
}

/// Nothing in the file can be taken.
pub fn import_nothing(skipped: usize, is_full: bool, language: UiLanguage) -> String {
    match (is_full, language) {
        (true, _) => text(TextKey::MacroFull, language).to_owned(),
        (false, UiLanguage::Vietnamese) => {
            format!("File không có mục mới nào để nhập (bỏ qua {skipped} dòng).")
        }
        (false, UiLanguage::English) => {
            format!("The file has nothing new to import ({skipped} left out).")
        }
    }
}

/// Name of a shortcut together with its state.
pub fn shortcut_caption(
    label: &str,
    health: Option<ShortcutHealth>,
    language: UiLanguage,
) -> String {
    let state = match (health, language) {
        (Some(ShortcutHealth::Broken), UiLanguage::Vietnamese) => "không tìm thấy",
        (Some(ShortcutHealth::Broken), UiLanguage::English) => "not found",
        (Some(ShortcutHealth::NotChecked), UiLanguage::Vietnamese) => "trên mạng, chưa kiểm",
        (Some(ShortcutHealth::NotChecked), UiLanguage::English) => "on the network, not checked",
        (Some(ShortcutHealth::Ok) | None, _) => return label.to_owned(),
    };
    format!("{label} ({state})")
}

/// Result of dropping items that were all accepted.
pub fn shortcuts_added(count: usize, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => format!("Đã thêm {count} lối tắt."),
        UiLanguage::English if count == 1 => "Added 1 shortcut.".to_owned(),
        UiLanguage::English => format!("Added {count} shortcuts."),
    }
}

/// Why a dropped item was not accepted; `others` more were refused as well.
pub fn drop_refused(
    name: Option<&str>,
    reason: DropRejection,
    others: usize,
    language: UiLanguage,
) -> String {
    let why = match (reason, language) {
        (DropRejection::Unsupported, UiLanguage::Vietnamese) => {
            "OKey không hỗ trợ loại mục này".to_owned()
        }
        (DropRejection::Unsupported, UiLanguage::English) => {
            "OKey does not support this kind of item".to_owned()
        }
        (DropRejection::ScriptOrInstaller, UiLanguage::Vietnamese) => {
            "OKey không nhận file script và bộ cài".to_owned()
        }
        (DropRejection::ScriptOrInstaller, UiLanguage::English) => {
            "OKey takes no scripts or installers".to_owned()
        }
        (DropRejection::BadAddress, UiLanguage::Vietnamese) => {
            "chỉ nhận địa chỉ web http hoặc https".to_owned()
        }
        (DropRejection::BadAddress, UiLanguage::English) => {
            "only http and https web addresses are accepted".to_owned()
        }
        (DropRejection::Unreadable, UiLanguage::Vietnamese) => {
            "Không đọc được mục vừa thả".to_owned()
        }
        (DropRejection::Unreadable, UiLanguage::English) => {
            "the dropped item could not be read".to_owned()
        }
        (DropRejection::BoardFull, UiLanguage::Vietnamese) => {
            format!("bảng đã đủ {BOARD_CAPACITY} lối tắt")
        }
        (DropRejection::BoardFull, UiLanguage::English) => {
            format!("the board already has {BOARD_CAPACITY} shortcuts")
        }
    };
    let mut message = match (name, language) {
        (Some(name), UiLanguage::Vietnamese) => format!("Không thêm \"{name}\": {why}."),
        (Some(name), UiLanguage::English) => format!("\"{name}\" was not added: {why}."),
        (None, UiLanguage::Vietnamese) => format!("Không thêm lối tắt: {why}."),
        (None, UiLanguage::English) => format!("No shortcut added: {why}."),
    };
    if others > 0 {
        message.push_str(&match language {
            UiLanguage::Vietnamese => format!(" Còn {others} mục khác cũng không thêm được."),
            UiLanguage::English => format!(" {others} more could not be added either."),
        });
    }
    message
}

/// Question before deleting a shortcut.
pub fn delete_shortcut(label: &str, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => format!(
            "Xoá lối tắt \"{label}\" khỏi widget?\n\nỨng dụng, file hay trang web mà nó trỏ tới không bị xoá."
        ),
        UiLanguage::English => format!(
            "Delete the shortcut \"{label}\" from the widget?\n\nThe application, file or web page it points to is not deleted."
        ),
    }
}

/// Why a shortcut did not open. Without a name for texts that leave OKey.
pub fn open_failed(label: Option<&str>, failure: OpenFailure, language: UiLanguage) -> String {
    let why = match (failure, language) {
        (OpenFailure::NotFound, UiLanguage::Vietnamese) => "mục đó không còn ở chỗ cũ",
        (OpenFailure::NotFound, UiLanguage::English) => "it is no longer where it was",
        (OpenFailure::NoProgram, UiLanguage::Vietnamese) => "chưa có ứng dụng nào mở loại file này",
        (OpenFailure::NoProgram, UiLanguage::English) => "no application opens this kind of file",
        (OpenFailure::Denied, UiLanguage::Vietnamese) => "Windows không cho phép",
        (OpenFailure::Denied, UiLanguage::English) => "Windows did not allow it",
        (OpenFailure::Cancelled | OpenFailure::Other, UiLanguage::Vietnamese) => {
            "Windows báo lỗi không rõ"
        }
        (OpenFailure::Cancelled | OpenFailure::Other, UiLanguage::English) => {
            "Windows reported an unknown error"
        }
    };
    match (label, language) {
        (Some(label), UiLanguage::Vietnamese) => format!("Không mở được \"{label}\": {why}."),
        (Some(label), UiLanguage::English) => format!("\"{label}\" did not open: {why}."),
        (None, UiLanguage::Vietnamese) => format!("Không mở được lối tắt: {why}."),
        (None, UiLanguage::English) => format!("The shortcut did not open: {why}."),
    }
}
