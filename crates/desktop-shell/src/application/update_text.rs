//! Texts about updates.

use privacy_permissions::application::connections::ConnectionDenied;
use privacy_permissions::domain::connection::{ConnectionOutcome, Version};
use software_update::application::center::{CheckResult, Refused, UpdateProblem};
use software_update::application::change_over::End;
use software_update::application::ports::FolderProblem;
use software_update::domain::release::ReleaseInfo;
use software_update::domain::state::NotOffered;

use crate::domain::language::UiLanguage;

fn pick(language: UiLanguage, vi: &str, en: &str) -> String {
    match language {
        UiLanguage::Vietnamese => vi,
        UiLanguage::English => en,
    }
    .to_owned()
}

const RELEASE_BY_HAND_VI: &str = "Bạn vẫn có thể tải bản mới bằng tay và giải nén đè lên.";
const RELEASE_BY_HAND_EN: &str =
    "You can still download the new version yourself and extract it over this one.";

/// While OKey asks.
pub fn checking(language: UiLanguage) -> String {
    pick(
        language,
        "Đang hỏi GitHub xem có bản mới không…",
        "Asking GitHub whether there is a new version…",
    )
}

/// While OKey downloads. Says what comes next: Vietnamese typing pauses.
pub fn downloading(version: Version, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => format!(
            "Đang tải OKey {version}…\n\nTải xong, OKey kiểm chữ ký rồi tự mở lại. Trong khoảng một giây đó bạn chưa gõ được tiếng Việt; phím vẫn tới ứng dụng."
        ),
        UiLanguage::English => format!(
            "Downloading OKey {version}…\n\nThen OKey checks the signature and restarts itself. For about a second Vietnamese typing is off; your keys still reach the application."
        ),
    }
}

/// Introduction of an offer.
pub fn offer(release: &ReleaseInfo, current: Version, language: UiLanguage) -> String {
    let (version, date) = (release.version, release.date.short());
    match language {
        UiLanguage::Vietnamese => {
            format!("Có OKey {version}, phát hành ngày {date}. Bạn đang dùng {current}.")
        }
        UiLanguage::English => {
            format!("OKey {version} is available, released on {date}. You use {current}.")
        }
    }
}

/// What changed, with permissions and privacy in a part of their own.
pub fn changes(release: &ReleaseInfo, language: UiLanguage) -> String {
    let (title, changes, privacy_title, privacy) = match language {
        UiLanguage::Vietnamese => (
            "THAY ĐỔI",
            &release.changes.vi,
            "THAY ĐỔI VỀ QUYỀN & RIÊNG TƯ",
            &release.privacy.vi,
        ),
        UiLanguage::English => (
            "CHANGES",
            &release.changes.en,
            "CHANGES TO PERMISSIONS & PRIVACY",
            &release.privacy.en,
        ),
    };
    let text = format!("{title}\n{changes}\n\n{privacy_title}\n{privacy}\n");
    text.replace('\n', "\r\n")
}

/// Notification about a new version.
pub fn offered(version: Version, language: UiLanguage) -> String {
    match language {
        UiLanguage::Vietnamese => {
            format!("Có OKey {version}. Bấm vào đây để xem thay đổi. OKey chưa tải gì.")
        }
        UiLanguage::English => {
            format!(
                "OKey {version} is available. Click here to see what changed. Nothing was downloaded."
            )
        }
    }
}

/// How a connection failed.
fn connection(outcome: ConnectionOutcome, language: UiLanguage) -> String {
    let p = |vi, en| pick(language, vi, en);
    match outcome {
        ConnectionOutcome::Done | ConnectionOutcome::NotMade | ConnectionOutcome::Cancelled => p(
            "Đã dừng, không có gì thay đổi.",
            "Stopped; nothing changed.",
        ),
        ConnectionOutcome::NoConnection => p(
            "Không kết nối được tới GitHub. Hãy kiểm tra mạng rồi thử lại.",
            "GitHub could not be reached. Check your network and try again.",
        ),
        ConnectionOutcome::NotThere => p(
            "GitHub không có file cần tìm. Hãy thử lại sau.",
            "GitHub does not have the file. Try again later.",
        ),
        ConnectionOutcome::Blocked => p(
            "GitHub chuyển tới một nơi không có trong danh sách OKey được phép kết nối, nên OKey đã dừng.",
            "GitHub led to a place that is not on the list OKey may connect to, so OKey stopped.",
        ),
        ConnectionOutcome::TooLarge => p(
            "Dữ liệu nhận được lớn bất thường, nên OKey đã dừng.",
            "Far more data arrived than there should be, so OKey stopped.",
        ),
        ConnectionOutcome::TimedOut => p(
            "Mạng quá chậm hoặc không trả lời, nên OKey đã dừng. OKey không tự thử lại.",
            "The network is too slow or does not answer, so OKey stopped. It does not try again by itself.",
        ),
        ConnectionOutcome::NoProgram => p(
            "Không chạy được okey-net.exe, phần kết nối mạng của OKey. Nếu bạn đã xoá file này để OKey không ra mạng thì mọi thứ đang đúng như bạn muốn. Nếu không, có thể phần mềm diệt virus đã chặn nó.",
            "okey-net.exe, the part of OKey that connects, did not start. If you deleted it to keep OKey off the network, everything is as you want it. If not, security software may have blocked it.",
        ),
    }
}

/// Result of a check without an offer.
pub fn check_result(result: CheckResult, current: Version, language: UiLanguage) -> String {
    match result {
        // Shown as an offer.
        CheckResult::Available(version) => offered(version, language),
        CheckResult::Failed(outcome) => connection(outcome, language),
        CheckResult::Invalid(_) => pick(
            language,
            "Thông tin về bản mới không có chữ ký đúng của người làm ra OKey, hoặc bị thiếu, nên OKey không dùng. Bản bạn đang dùng không bị ảnh hưởng.",
            "The information about the new version is not rightly signed by the makers of OKey, or not complete, so OKey does not use it. The version you have is not affected.",
        ),
        CheckResult::NotOffered { newest, date, why } => {
            let date = date.short();
            let newest = match language {
                UiLanguage::Vietnamese => {
                    format!("Bản mới nhất ở nơi phát hành: {newest}, ngày {date}.")
                }
                UiLanguage::English => format!("Newest released version: {newest}, {date}."),
            };
            let first = match (why, language) {
                (NotOffered::NotNewer, UiLanguage::Vietnamese) => {
                    format!("Bạn đang dùng bản mới nhất: OKey {current}.")
                }
                (NotOffered::NotNewer, UiLanguage::English) => {
                    format!("You are using the newest version: OKey {current}.")
                }
                (NotOffered::Skipped, UiLanguage::Vietnamese) => {
                    format!("Bạn đã chọn bỏ qua bản mới này. Bạn đang dùng OKey {current}.")
                }
                (NotOffered::Skipped, UiLanguage::English) => {
                    format!("You chose to skip this new version. You use OKey {current}.")
                }
                (NotOffered::Outdated, UiLanguage::Vietnamese) => format!(
                    "Nơi phát hành đang đưa ra một bản cũ hơn bản OKey từng thấy ở đó, nên OKey không đề nghị. Bạn đang dùng OKey {current}."
                ),
                (NotOffered::Outdated, UiLanguage::English) => format!(
                    "The place of release now has an older version than OKey has seen there before, so OKey does not offer it. You use OKey {current}."
                ),
                (NotOffered::Blocked, UiLanguage::Vietnamese) => format!(
                    "Bản mới này đã chạy không ổn trên máy bạn, nên OKey không đề nghị lại; hãy chờ bản sau. Bạn đang dùng OKey {current}."
                ),
                (NotOffered::Blocked, UiLanguage::English) => format!(
                    "This new version did not work on your computer, so OKey does not offer it again; wait for the next one. You use OKey {current}."
                ),
            };
            format!("{first}\n\n{newest}")
        }
    }
}

/// Why nothing was begun.
pub fn refused(why: Refused, language: UiLanguage) -> String {
    let p = |vi, en| pick(language, vi, en);
    match why {
        Refused::NoSource => p(
            "Bản OKey này chưa có nơi cập nhật, nên OKey không kết nối đi đâu.",
            "This copy of OKey has no place to update from yet, so it does not connect.",
        ),
        Refused::Denied(ConnectionDenied::ByAdministrator) => p(
            "Quản trị viên của máy đã tắt cập nhật, nên OKey không kết nối.",
            "The administrator of this computer has switched updates off, so OKey does not connect.",
        ),
        Refused::Denied(ConnectionDenied::NotPermitted) => p(
            "Quyền tự kiểm tra cập nhật đang tắt.",
            "The permission to check for updates is off.",
        ),
        Refused::Denied(ConnectionDenied::NotRecorded(_)) | Refused::NotSaved(_) => p(
            "OKey không ghi được vào thư mục dữ liệu. Việc gì không ghi lại được thì OKey không làm, nên OKey không kết nối.",
            "OKey cannot write to its data folder. What cannot be recorded is not done, so OKey does not connect.",
        ),
        Refused::Busy | Refused::NotDue => {
            let first = p(
                "OKey đang hoàn tất lần cập nhật trước. Hãy thử lại sau ít phút, hoặc thoát rồi mở lại OKey. Nếu vẫn vậy, có file trong thư mục OKey không thay được.",
                "OKey is still finishing the last update. Try again in a few minutes, or restart OKey. If that does not help, a file in the OKey folder cannot be replaced.",
            );
            format!("{first}\n\n{}", p(RELEASE_BY_HAND_VI, RELEASE_BY_HAND_EN))
        }
        Refused::OtherCopy => p(
            "Một bản OKey ở thư mục khác đang cập nhật dở. Hãy mở bản đó một lần để nó hoàn tất, rồi thử lại.",
            "A copy of OKey in another folder has an unfinished update. Open that copy once so that it can finish, then try again.",
        ),
        Refused::NotOffered => p(
            "Bản này không còn được đề nghị. Hãy kiểm tra cập nhật lại.",
            "This version is no longer offered. Check for updates again.",
        ),
        Refused::Elevated => p(
            "OKey đang chạy với quyền quản trị nên không cập nhật. Hãy mở lại OKey theo cách thường.",
            "OKey is running as administrator, so it does not update. Start OKey the usual way.",
        ),
        Refused::Renamed => p(
            "File chương trình đã được đổi tên nên OKey không tự thay được. Hãy đặt lại tên okey.exe.",
            "The program file has another name, so OKey cannot replace it. Name it okey.exe again.",
        ),
        Refused::Folder(problem) => {
            let first = match problem {
                FolderProblem::NotWritable => p(
                    "OKey không ghi được vào thư mục chương trình, và không xin quyền quản trị để làm việc này. Hãy dời thư mục OKey sang chỗ khác, ví dụ trong Documents.",
                    "OKey cannot write to its program folder, and does not ask for administrator rights to do so. Move the OKey folder somewhere else, for example into Documents.",
                ),
                FolderProblem::CannotReplace => p(
                    "Ổ này (thường là USB) không cho thay một chương trình đang chạy, nên OKey không tự cập nhật được ở đây. OKey chưa tải gì.",
                    "This drive (usually a USB stick) does not let a running program be replaced, so OKey cannot update itself here. Nothing was downloaded.",
                ),
                FolderProblem::NameTaken => p(
                    "Trong thư mục OKey có file mang tên mà việc cập nhật cần dùng, ví dụ okey.old.exe hoặc okey.exe.new. OKey không xoá file nó không chắc là của mình; hãy dời các file đó đi.",
                    "The OKey folder has a file with a name an update needs, such as okey.old.exe or okey.exe.new. OKey does not delete files it is not sure about; move them away.",
                ),
            };
            format!("{first}\n\n{}", p(RELEASE_BY_HAND_VI, RELEASE_BY_HAND_EN))
        }
    }
}

/// Why an update ended before anything was replaced.
pub fn problem(problem: UpdateProblem, language: UiLanguage) -> String {
    let p = |vi, en| pick(language, vi, en);
    let first = match problem {
        UpdateProblem::Connection(outcome) => connection(outcome, language),
        UpdateProblem::Rejected => p(
            "File tải về không đúng với bản đã được ký, nên OKey đã xoá và không cài.",
            "A downloaded file is not the one that was signed, so OKey deleted it and installed nothing.",
        ),
        UpdateProblem::NotWritten => p(
            "OKey không ghi được file mới. Có thể ổ đĩa đầy, hoặc phần mềm diệt virus đã chặn.",
            "OKey could not write the new files. The disk may be full, or security software may have blocked it.",
        ),
    };
    let kept = p(
        "Bản bạn đang dùng giữ nguyên.",
        "The version you use has not changed.",
    );
    format!("{first}\n\n{kept}")
}

/// How the last update ended.
pub fn end(end: End, current: Version, language: UiLanguage) -> String {
    match (end, language) {
        (End::Installed(v), UiLanguage::Vietnamese) => format!("Đã cập nhật lên OKey {v}."),
        (End::Installed(v), UiLanguage::English) => format!("OKey was updated to {v}."),
        (End::RolledBack(v), UiLanguage::Vietnamese) => {
            format!("Bản {v} không chạy ổn trên máy này, nên OKey đã quay về {current}.")
        }
        (End::RolledBack(v), UiLanguage::English) => {
            format!("Version {v} did not work on this computer, so OKey went back to {current}.")
        }
        (End::NotInstalled(v), UiLanguage::Vietnamese) => {
            format!("Chưa cập nhật được lên {v}. Bạn vẫn đang dùng OKey {current}.")
        }
        (End::NotInstalled(v), UiLanguage::English) => {
            format!("The update to {v} did not finish. You still use OKey {current}.")
        }
    }
}

/// State of updates on the page "General".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdateStatus {
    /// There is no place to update from.
    #[default]
    NoSource,
    /// The administrator forbids it.
    Forbidden,
    /// OKey looks once a day.
    ByItself,
    /// OKey looks only when the user clicks.
    OnClick,
}

/// The state in words.
pub fn status(status: UpdateStatus, language: UiLanguage) -> String {
    let p = |vi, en| pick(language, vi, en);
    match status {
        UpdateStatus::NoSource => refused(Refused::NoSource, language),
        UpdateStatus::Forbidden => {
            refused(Refused::Denied(ConnectionDenied::ByAdministrator), language)
        }
        UpdateStatus::ByItself => p(
            "OKey tự kiểm tra cập nhật mỗi ngày một lần, và chỉ báo cho bạn biết. Tắt ở trang Quyền & riêng tư.",
            "OKey checks for updates once a day, and only tells you. Switch it off on the page Permissions & privacy.",
        ),
        UpdateStatus::OnClick => p(
            "OKey chỉ kiểm tra cập nhật khi bạn bấm.",
            "OKey only checks for updates when you click.",
        ),
    }
}
