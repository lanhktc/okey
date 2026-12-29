//! Texts about removing OKey from this computer.

use super::text::other_copy;
use crate::domain::language::UiLanguage;

/// What removing OKey does. `has_entry`: there is something to take back in Windows.
pub fn steps(has_entry: bool, language: UiLanguage) -> &'static str {
    match (has_entry, language) {
        (true, UiLanguage::Vietnamese) => {
            "OKey sẽ gỡ mục khởi động cùng Windows, rồi thoát. OKey không sửa gì khác trong Windows."
        }
        (true, UiLanguage::English) => {
            "OKey will take back its start-up entry and exit. It changed nothing else in Windows."
        }
        (false, UiLanguage::Vietnamese) => {
            "OKey sẽ thoát. Bản này không có mục nào đang khởi động cùng Windows."
        }
        (false, UiLanguage::English) => {
            "OKey will exit. Windows does not start this copy by itself."
        }
    }
}

/// What the check box about data means.
pub fn data(dir: &str, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => format!(
            "Cài đặt, gõ tắt, lối tắt, chế độ đã nhớ, quyền và nhật ký, ở:\n{dir}\nXoá rồi thì không khôi phục được. Không chọn thì các file này được giữ lại."
        ),
        UiLanguage::English => format!(
            "Settings, macros, shortcuts, remembered modes, permissions and log, in:\n{dir}\nThis cannot be undone. When it is not checked, these files stay."
        ),
    }
}

/// What the user does afterwards: OKey cannot delete the program that is running, and does not
/// know what else is in its folder.
pub fn folder(dir: &str, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => format!(
            "Sau đó bạn tự xoá okey.exe, okey-net.exe và các file đi kèm ở:\n{dir}\nCửa sổ Chuyển mã còn mở thì đóng trước. Trong đó có file của riêng bạn thì đừng xoá cả thư mục."
        ),
        UiLanguage::English => format!(
            "Afterwards, delete okey.exe, okey-net.exe and the files that came with them, in:\n{dir}\nClose the window that converts text first, if it is open. If there are files of your own, do not delete the whole folder."
        ),
    }
}

/// An entry Windows has for another path: another copy, or this one before it was moved. It is
/// not touched.
pub fn other_entry(path: &str, language: UiLanguage) -> String {
    let fact = other_copy(path, language);
    match language {
        UiLanguage::Vietnamese => format!(
            "{fact} OKey không gỡ mục này vì không phải của bản đang chạy. Nếu không dùng bản đó nữa, hãy tắt mục OKey trong Task Manager, phần ứng dụng khởi động."
        ),
        UiLanguage::English => format!(
            "{fact} This entry is not of the copy that is running, so it stays. If you do not use that copy any more, switch OKey off in Task Manager, start-up apps."
        ),
    }
}

/// What could not be done; nothing more was done after that.
pub fn failed(left: &[String], language: UiLanguage) -> String {
    let title = match language {
        UiLanguage::Vietnamese => "Chưa gỡ xong. Còn lại:",
        UiLanguage::English => "Not finished. Still there:",
    };
    let lines = left.iter().map(|l| format!("•  {l}"));
    let lines: Vec<_> = std::iter::once(title.to_owned()).chain(lines).collect();
    lines.join("\n")
}

/// What is left of the data folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataLeft {
    /// The user kept the data.
    Kept,
    /// The data is deleted, but something that is not of OKey is in the folder.
    OnlyOthers,
}

/// What the last message tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Done<'a> {
    /// Folder of the program.
    pub program: Option<&'a str>,
    /// The data folder when it is still there.
    pub data: Option<(&'a str, DataLeft)>,
    /// Program of an entry in Windows that was not touched.
    pub other_entry: Option<&'a str>,
}

/// The last message.
pub fn done(about: Done<'_>, language: UiLanguage) -> String {
    let title = match language {
        UiLanguage::Vietnamese => "OKey đã gỡ xong và sẽ thoát.",
        UiLanguage::English => "OKey is removed and will exit now.",
    };
    let mut out = vec![title.to_owned()];
    // First what the user must not lose, then what they may delete.
    out.extend(about.data.map(|(dir, left)| match (left, language) {
        (DataLeft::Kept, UiLanguage::Vietnamese) => {
            format!("Dữ liệu của bạn được giữ ở:\n{dir}\nMuốn dùng lại thì chép ra chỗ khác.")
        }
        (DataLeft::Kept, UiLanguage::English) => {
            format!("Your data is kept in:\n{dir}\nTo use it again, copy it somewhere else.")
        }
        (DataLeft::OnlyOthers, UiLanguage::Vietnamese) => {
            format!(
                "Dữ liệu của OKey đã xoá. Còn file không phải của OKey, được giữ nguyên, ở:\n{dir}"
            )
        }
        (DataLeft::OnlyOthers, UiLanguage::English) => {
            format!(
                "The data of OKey is deleted. Files that are not of OKey were left alone in:\n{dir}"
            )
        }
    }));
    out.extend(about.program.map(|dir| folder(dir, language)));
    out.extend(about.other_entry.map(|path| other_entry(path, language)));
    out.join("\n\n")
}
