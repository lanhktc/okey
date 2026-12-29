//! The privacy policy, readable without a network, and the lists other parts are checked
//! against: files on the disk, published destinations, things OKey never does.
//!
//! The wording is reviewed by the owner of the project; a change of meaning raises
//! [`POLICY_VERSION`].

use super::change::SystemChangeKind;
use super::connection::{Destination, PUBLISHED_DESTINATIONS};
use super::language::{Language, Text};

/// Version of the policy.
pub const POLICY_VERSION: u32 = 1;

/// Public address of the source code; `None` until there is one (checked before a release).
/// New versions are released at the same place, so `okey-net.exe` builds its addresses from it:
/// without one OKey does not connect at all.
pub const SOURCE_ADDRESS: Option<&str> = None;

/// A file OKey writes into its data folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoredFile {
    /// Name.
    pub name: &'static str,
    /// What it holds.
    pub content: Text,
}

/// Every file in the data folder. Copies with an added `.bak`, `.tmp` or `.corrupt` hold the
/// same kind of content.
pub const STORED_FILES: &[StoredFile] = &[
    StoredFile {
        name: "settings.toml",
        content: Text {
            vi: "cài đặt của bạn: kiểu gõ, bảng mã, phím chuyển, vị trí nút nổi, tên các game không tự chuyển tiếng Anh, tên các ứng dụng không tự viết hoa",
            en: "your settings: typing method, character set, switch key, place of the floating button, names of games that keep their mode and of applications without automatic capitals",
        },
    },
    StoredFile {
        name: "app-modes.toml",
        content: Text {
            vi: "tên file chạy của ứng dụng (ví dụ code.exe) và chế độ Việt/Anh bạn chọn ở đó",
            en: "program file names of applications (such as code.exe) and the mode you chose there",
        },
    },
    StoredFile {
        name: "macros.toml",
        content: Text {
            vi: "gõ tắt: từ khoá và nội dung đúng như bạn lưu, đọc được bằng mắt; đừng lưu mật khẩu ở đây",
            en: "macros: keys and contents exactly as you saved them, readable by anyone who opens the file; do not keep passwords here",
        },
    },
    StoredFile {
        name: "launcher.toml",
        content: Text {
            vi: "lối tắt trong widget: tên và đường dẫn hoặc địa chỉ web",
            en: "shortcuts of the widget: name and path or web address",
        },
    },
    StoredFile {
        name: "permissions.toml",
        content: Text {
            vi: "quyền nào đang bật hoặc tắt, và bạn chọn lúc nào",
            en: "which permissions are on or off, and when you chose that",
        },
    },
    StoredFile {
        name: "system-changes.toml",
        content: Text {
            vi: "những gì OKey đã thay đổi trong Windows, để gỡ lại được",
            en: "what OKey changed in Windows, so that it can be taken back",
        },
    },
    StoredFile {
        name: "activity.log",
        content: Text {
            vi: "nhật ký hoạt động",
            en: "activity log",
        },
    },
    StoredFile {
        name: "activity.old.log",
        content: Text {
            vi: "phần cũ hơn của nhật ký hoạt động",
            en: "older part of the activity log",
        },
    },
    StoredFile {
        name: "update.toml",
        content: Text {
            vi: "lần tự kiểm tra cập nhật gần nhất, phiên bản mới nhất đã thấy, phiên bản bạn bỏ qua hoặc đã chạy lỗi, và lần cập nhật đang làm dở",
            en: "when OKey last checked for updates by itself, the newest version it has seen, versions you skipped or that did not work, and an update in progress",
        },
    },
    StoredFile {
        name: "crash.txt",
        content: Text {
            vi: "lần gần nhất OKey bị lỗi và dừng: phiên bản OKey, thời điểm, loại lỗi và chỗ lỗi trong mã chương trình; bị xoá khi bạn đã chọn lưu hoặc bỏ",
            en: "the last time OKey failed and stopped: version of OKey, time, kind of failure and where in the program; deleted once you chose to save or discard it",
        },
    },
];

/// What OKey does not do, shown on the permissions page.
pub const ABSENT: &[Text] = &[
    Text {
        vi: "Không ghi lại hay gửi đi phím bạn gõ",
        en: "Does not record or send what you type",
    },
    Text {
        vi: "Không theo dõi clipboard: chỉ đọc khi bạn dán, chỉ ghi khi bạn chép",
        en: "Does not watch the clipboard: reads it only when you paste, writes to it only when you copy",
    },
    Text {
        vi: "Không thống kê, không theo dõi cách bạn dùng",
        en: "No statistics, no tracking of how you use it",
    },
    Text {
        vi: "Không đồng bộ lên đám mây, không cần tài khoản",
        en: "No cloud sync, no account",
    },
    Text {
        vi: "Nội dung nhà tài trợ nằm sẵn trong bản cài, không theo dõi, không kết nối mạng",
        en: "Sponsor content is part of the program: no tracking, no connection",
    },
    Text {
        vi: "Không tự mở lối tắt nào; chỉ mở khi bạn bấm, bằng quyền của bạn",
        en: "Never opens a shortcut by itself: only when you do, with your own rights",
    },
];

/// Introduction of the window of the first start.
pub const WELCOME: &[Text] = &[
    Text {
        vi: "OKey nhận phím bạn gõ để thêm dấu tiếng Việt. Phím gõ chỉ nằm trong bộ nhớ cho tới hết từ, không ghi ra đĩa và không gửi đi đâu.",
        en: "OKey receives the keys you type to add Vietnamese accents. They stay in memory until the word is finished, are not written to the disk and are not sent anywhere.",
    },
    Text {
        vi: "OKey miễn phí và là mã nguồn mở (GPL-3.0-or-later). Trong cửa sổ của OKey có thể có một ô nhà tài trợ nhỏ, nằm sẵn trong bản cài, không theo dõi bạn. Trên màn hình có một nút nổi, tắt được trong cài đặt.",
        en: "OKey is free and open source (GPL-3.0-or-later). Its windows may show a small sponsor area that is part of the program and does not track you. There is a floating button on the screen; you can switch it off in the settings.",
    },
];

/// A part of the policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// Heading.
    pub heading: &'static str,
    /// Paragraphs; list items start with a dash.
    pub paragraphs: Vec<String>,
}

fn one(language: Language, vi: &'static str, en: &'static str) -> String {
    Text { vi, en }.get(language).to_owned()
}

fn list(texts: impl Iterator<Item = String>) -> Vec<String> {
    texts.map(|t| format!("- {t}")).collect()
}

/// What OKey connects to, when, and what others see then.
fn network_policy(language: Language) -> Vec<String> {
    let t = |vi, en| one(language, vi, en);
    let mut out = vec![t(
        "OKey chỉ kết nối mạng để tìm và tải bản cập nhật của chính nó: khi bạn bấm, hoặc mỗi ngày một lần nếu bạn đã bật \"Tự kiểm tra cập nhật\". OKey chỉ kết nối tới:",
        "OKey connects to a network only to find and download new versions of itself: when you click, or once a day if you switched on \"Update checks\". It only connects to:",
    )];
    let places = PUBLISHED_DESTINATIONS.iter().map(|d| match d {
        Destination::Host(host) => (*host).to_owned(),
        Destination::HostsBelow(domain) => format!(
            "{} {domain}{}",
            t("các máy chủ thuộc", "hosts below"),
            t(
                ", nơi GitHub để file tải về",
                ", where GitHub keeps files to download",
            )
        ),
    });
    out.extend(list(places));
    out.extend([
        t(
            "Phần kết nối nằm trong một chương trình riêng, okey-net.exe. okey.exe, chương trình nhận phím bạn gõ, không có mã nào để ra mạng. Xoá okey-net.exe thì OKey không kết nối được nữa, mọi thứ khác vẫn chạy.",
            "The part that connects is a program of its own, okey-net.exe. okey.exe, the program that receives your keys, has no code to reach a network. Delete okey-net.exe and OKey cannot connect any more; everything else keeps working.",
        ),
        t(
            "OKey không gửi mã nhận dạng, cài đặt hay phiên bản bạn đang dùng. GitHub thấy địa chỉ IP, thời điểm, và file nào được tải. Khi lập kết nối an toàn, Windows có thể tự liên hệ proxy của mạng bạn đang dùng hoặc máy chủ kiểm chứng chỉ.",
            "OKey sends no identifier, no settings and not the version you use. GitHub sees your IP address, the time, and which files are downloaded. To set up a secure connection, Windows itself may contact the proxy of your network or a server that checks certificates.",
        ),
        t(
            "Mỗi kết nối có một dòng trong nhật ký hoạt động, ghi trước khi kết nối. OKey chỉ dùng bản mới khi chữ ký của người làm ra OKey đúng.",
            "Every connection has a line in the activity log, written before it is made. A new version is only used when the signature of the makers of OKey is right.",
        ),
    ]);
    out
}

/// When OKey touches the clipboard, and what becomes of a text to convert.
///
/// The second paragraph names the other boxes on purpose: pasting there is done by Windows, but
/// inside the program that receives keys.
fn clipboard_policy(language: Language) -> Vec<String> {
    let t = |vi, en| one(language, vi, en);
    vec![
        t(
            "OKey không theo dõi clipboard. OKey chỉ đọc clipboard khi bạn dán và chỉ ghi vào đó khi bạn chép, trong cửa sổ Chuyển mã. Văn bản trong đó chỉ nằm trong bộ nhớ cho tới khi bạn đóng cửa sổ: OKey không ghi ra đĩa, không đưa vào nhật ký hay báo lỗi và không gửi đi đâu.",
            "OKey does not watch the clipboard. It reads the clipboard only when you paste and writes to it only when you copy, in the window that converts text. The text in it stays in memory until you close the window: OKey does not write it to the disk, does not put it into the log or a failure report, and sends it nowhere.",
        ),
        t(
            "Mã đọc và ghi clipboard nằm trong okey.exe nhưng chỉ chạy ở tiến trình riêng của cửa sổ Chuyển mã. Tiến trình nhận phím bạn gõ không dùng mã đó. Ở các ô chữ khác của OKey, ví dụ nội dung gõ tắt, bạn vẫn dán và chép được như ở mọi ứng dụng: Windows làm việc đó, đúng lúc bạn bấm.",
            "The code that reads and writes the clipboard is in okey.exe, but only runs in the separate process of the window that converts text. The process that receives your keys does not use it. In the other text boxes of OKey, such as the content of a macro, you can paste and copy as in any application: Windows does that, at the moment you ask for it.",
        ),
        t(
            "Chữ bạn đã chép nằm trong clipboard của Windows như khi chép ở ứng dụng khác: các ứng dụng khác đọc được, và Windows có thể giữ lại hoặc đồng bộ nếu bạn bật lịch sử clipboard.",
            "What you copied is in the clipboard of Windows, as when you copy in any other application: other applications can read it, and Windows may keep or sync it if you switched on the clipboard history.",
        ),
    ]
}

/// The policy in one language.
pub fn policy(language: Language) -> Vec<Section> {
    let t = |vi, en| one(language, vi, en);
    let heading = |vi, en| Text { vi, en }.get(language);
    let mut out = vec![Section {
        heading: heading("Phím bạn gõ", "What you type"),
        paragraphs: vec![
            t(
                "OKey cần nhận phím để thêm dấu tiếng Việt. Từ đang gõ chỉ nằm trong bộ nhớ và bị xoá khi hết từ, khi bạn chuyển cửa sổ hoặc bấm chuột. OKey không ghi phím ra đĩa, không đưa vào nhật ký và không gửi đi đâu.",
                "OKey has to receive keys to add Vietnamese accents. The word being typed is kept in memory only and is wiped when it ends, when you change windows or click. OKey writes no keys to the disk or the log and sends them nowhere.",
            ),
            t(
                "Ở ô mật khẩu mà OKey nhận ra được, phím đi thẳng tới ứng dụng và OKey không giữ lại gì. OKey không nhận ra được ô mật khẩu bên trong Remote Desktop và ở dấu nhắc của cửa sổ dòng lệnh: hãy chuyển sang tiếng Anh trước khi gõ mật khẩu ở đó.",
                "In password fields OKey recognizes, keys go straight to the application and OKey keeps nothing. It cannot recognize password fields inside Remote Desktop or at the prompt of a command line window: switch to English before typing a password there.",
            ),
            t(
                "Để làm việc này, OKey đọc tên file chạy của ứng dụng bạn đang dùng, loại ô nhập, con trỏ có đang ở cuối ô hay không và cửa sổ có đang toàn màn hình hay không. Khi khởi động và khi mở Cài đặt, OKey còn xem tên các chương trình đang chạy để báo nếu có bộ gõ khác; danh sách này không được lưu. OKey không đọc tiêu đề cửa sổ hay nội dung trong ô.",
                "To do this, OKey reads the program file name of the application you use, the kind of input field, whether the cursor is at its end and whether the window is full screen. When it starts and when you open the settings, it also looks at the names of running programs to tell you about other input methods; that list is not stored. It reads no window titles and no field contents.",
            ),
        ],
    }];
    out.push(Section {
        heading: heading("Dán và chép", "Paste and copy"),
        paragraphs: clipboard_policy(language),
    });
    let files = STORED_FILES
        .iter()
        .map(|f| format!("{}: {}", f.name, f.content.get(language)));
    let mut stored = vec![t(
        "Mọi dữ liệu nằm trong thư mục dữ liệu của OKey trên máy bạn (xem ở Cài đặt → Chung). Đó là các file văn bản, bạn tự mở xem được:",
        "All data is in the data folder of OKey on your computer (see Settings → General), in text files you can open yourself:",
    )];
    stored.extend(list(files));
    stored.push(t(
        "Khi thay một file, OKey giữ lại bản trước đó với đuôi .bak; nhật ký, file cập nhật và báo lỗi thì không. File bị hỏng được để riêng với đuôi .corrupt, không bị xoá; riêng crash.txt bị hỏng thì xoá luôn.",
        "When OKey replaces a file it keeps the previous version with the ending .bak, except for the log, the file about updates and the failure report. A damaged file is set aside with the ending .corrupt, not deleted; only a damaged crash.txt is deleted.",
    ));
    out.push(Section {
        heading: heading("Dữ liệu lưu trên máy", "Data on your computer"),
        paragraphs: stored,
    });
    let mut network = network_policy(language);
    network.push(t(
        "Khi bạn mở một lối tắt web, trình duyệt của bạn kết nối, không phải OKey. Lối tắt nằm trên ổ mạng chỉ được chạm tới khi bạn thả nó vào widget hoặc mở nó. Khi bạn chọn một file hoặc nơi lưu, hộp chọn file của Windows có thể kết nối tới ổ mạng mà bạn mở ra ở đó.",
        "When you open a web shortcut, your browser connects, not OKey. A shortcut on a network drive is only touched when you drop it on the widget or open it. When you pick a file or a place to save, the file dialog of Windows may connect to a network drive you open there.",
    ));
    out.push(Section {
        heading: heading("Khi OKey bị lỗi", "When OKey fails"),
        paragraphs: vec![t(
            "OKey ngăn Windows lưu bộ nhớ của nó khi bị lỗi và dừng đột ngột. Thay vào đó, OKey tự ghi vài dòng vào crash.txt, trừ khi không kịp, ví dụ lúc hết bộ nhớ. Trong đó không có phím bạn gõ, nội dung bạn đã sao chép, tên bạn hay đường dẫn nào trên máy bạn. Khi mở lại, OKey cho bạn xem toàn bộ, kèm số bản dựng Windows; bạn chọn lưu ra file hoặc bỏ. OKey chỉ giữ lần lỗi gần nhất và không gửi báo lỗi đi đâu. Cửa sổ Chuyển mã không ghi gì khi bị lỗi.",
            "OKey keeps Windows from saving its memory when it fails and stops unexpectedly. Instead, it writes a few lines to crash.txt, unless there is no way to, for example when memory has run out. They hold nothing you typed or copied, not your name and no path on your computer. When it is started again, OKey shows you all of it, with the build number of Windows, and you choose to save it to a file or discard it. OKey keeps only the latest failure and sends failure reports nowhere. The window that converts text writes nothing when it fails.",
        )],
    });
    out.push(Section {
        heading: heading("Kết nối mạng", "Network"),
        paragraphs: network,
    });
    let changing = SystemChangeKind::ALL.map(SystemChangeKind::permission);
    let changes = changing.iter().map(|k| {
        let d = k.descriptor();
        format!("{}: {}", d.title.get(language), d.changes.get(language))
    });
    let mut system = vec![t(
        "OKey chỉ thay đổi Windows khi bạn cho phép, hoặc khi quản trị viên của máy đặt như vậy:",
        "OKey changes Windows only when you allow it, or when the administrator of the computer decided so:",
    )];
    system.extend(list(changes));
    system.push(t(
        "Tắt quyền thì thay đổi đó được gỡ. Mọi lần cho phép và thay đổi đều có trong nhật ký hoạt động. Nút \"Gỡ OKey khỏi máy này\" ở trang Quyền & riêng tư gỡ hết các thay đổi, và xoá dữ liệu của bạn nếu bạn chọn.",
        "Switching the permission off takes the change back. Every permission and change is in the activity log. \"Remove OKey from this computer\" on the page Permissions & privacy takes everything back, and deletes your data if you want that.",
    ));
    out.push(Section {
        heading: heading("Thay đổi trong Windows", "Changes in Windows"),
        paragraphs: system,
    });
    out.push(Section {
        heading: heading("OKey không làm", "What OKey does not do"),
        paragraphs: list(ABSENT.iter().map(|a| a.get(language).to_owned())),
    });
    out.push(Section {
        heading: heading("Nhà tài trợ", "Sponsors"),
        paragraphs: vec![t(
            "Nội dung nhà tài trợ, nếu có, nằm sẵn trong bản cài và chỉ hiện trong cửa sổ của OKey. Khi bạn bấm vào, trình duyệt của bạn mở một địa chỉ đã công bố; địa chỉ đó chuyển tiếp tới nhà tài trợ. OKey không biết và không ghi lại việc bạn có bấm hay không.",
            "Sponsor content, if any, is part of the program and only shown in the windows of OKey. When you click it, your browser opens a published address that forwards to the sponsor. OKey does not know or record whether you clicked.",
        )],
    });
    out.push(Section {
        heading: heading("Giới hạn bạn nên biết", "Limits you should know"),
        paragraphs: vec![
            t(
                "Nhật ký hoạt động giúp bạn theo dõi OKey, nhưng không phải bằng chứng chống giả mạo: chương trình khác chạy bằng tài khoản của bạn vẫn sửa được các file này.",
                "The activity log helps you follow what OKey does, but it is no proof against tampering: another program running under your account can change these files.",
            ),
            t(
                "OKey không ngăn được Windows ghi bộ nhớ của cả máy ra đĩa, ví dụ khi ngủ đông, hay chương trình có quyền quản trị đọc bộ nhớ của nó. Khi bạn buộc đóng một cửa sổ đang treo, Windows có thể tự lập báo cáo; chưa kiểm được báo cáo đó có kèm nội dung trong bộ nhớ hay không.",
                "OKey cannot keep Windows from writing the memory of the whole computer to the disk, for example when hibernating, or a program with administrator rights from reading the memory of OKey. When you force a window that hangs to close, Windows may write a report of its own; whether that holds contents of the memory has not been checked.",
            ),
        ],
    });
    let source = match SOURCE_ADDRESS {
        Some(address) => format!(
            "{} {address}",
            t(
                "Bạn hoặc người bạn tin tưởng có thể đọc mã nguồn để kiểm lại mọi điều ở đây:",
                "You or someone you trust can read the source code to check everything said here:",
            )
        ),
        None => t(
            "OKey là mã nguồn mở theo giấy phép GPL-3.0-or-later, nên mọi điều ở đây đều kiểm lại được.",
            "OKey is open source under the GPL-3.0-or-later, so everything said here can be checked.",
        ),
    };
    out.push(Section {
        heading: heading("Mã nguồn và thay đổi", "Source code and changes"),
        paragraphs: vec![
            source,
            format!(
                "{} {POLICY_VERSION}{}",
                t("Đây là phiên bản chính sách", "This is version"),
                t(
                    ". Khi ý nghĩa thay đổi, thay đổi đó được nêu trong phần giới thiệu bản mới, và quyền liên quan được hỏi lại.",
                    " of this policy. When its meaning changes, the notes of the new version say so, and the permission concerned is asked for again.",
                )
            ),
        ],
    });
    out
}

/// The policy as plain text, with Windows line ends.
pub fn policy_text(language: Language) -> String {
    let title = Text {
        vi: "Chính sách riêng tư của OKey",
        en: "Privacy policy of OKey",
    };
    let mut out = format!("{}\r\n", title.get(language));
    for section in policy(language) {
        out.push_str(&format!("\r\n{}\r\n", section.heading.to_uppercase()));
        for paragraph in section.paragraphs {
            out.push_str(&format!("{paragraph}\r\n"));
        }
    }
    out
}
