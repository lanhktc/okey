//! For trying a computer or a drive; not part of the product. Double click: makes a folder of
//! its own next to itself, starts a copy of itself there, and replaces and restores that
//! running copy with the very code OKey updates itself with. Says what happened and deletes
//! the folder. Connects nowhere and touches nothing else.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::disallowed_macros,
    clippy::print_stdout,
    reason = "a command line tool that works in a folder of its own"
)]

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use privacy_permissions::domain::connection::ProgramFile;
use software_update::application::ports::{FolderProblem, ProgramFiles};
use software_update::infrastructure::disk::RealDisk;
use software_update::infrastructure::program_folder::ProgramFolder;

const FOLDER: &str = "okey-thu-may";
const WAIT: &str = "wait";

fn start(folder: &Path) -> std::io::Result<Child> {
    let mut command = Command::new(folder.join("okey.exe"));
    command.arg(WAIT).stdin(Stdio::null()).stdout(Stdio::null());
    let child = command.spawn()?;
    std::thread::sleep(Duration::from_millis(500));
    Ok(child)
}

fn told(what: &str, good: bool) -> bool {
    println!("{} {what}", if good { "[ĐẠT]  " } else { "[HỎNG] " });
    good
}

fn try_here(folder: &Path) -> std::io::Result<bool> {
    let me = std::fs::read(std::env::current_exe()?)?;
    std::fs::write(folder.join("okey.exe"), &me)?;
    let mut files = ProgramFolder::new(RealDisk, folder.to_owned(), None);
    match files.check_folder() {
        Ok(()) => {}
        Err(FolderProblem::CannotReplace) => {
            println!("Ổ này không có liên kết cứng: OKey sẽ báo là không tự cập nhật được ở đây.");
            // Is that right? The other way: the only name of a running program.
            let mut running = start(folder)?;
            std::fs::write(folder.join("moi"), &me)?;
            let replaced = std::fs::rename(folder.join("moi"), folder.join("okey.exe"));
            running.kill()?;
            running.wait()?;
            println!("       Thử thay thẳng chương trình đang chạy: {replaced:?}");
            return Ok(told("OKey dừng đúng, trước khi tải gì", replaced.is_err()));
        }
        Err(problem) => {
            println!("Không thử được ở đây: {problem}");
            return Ok(false);
        }
    }
    // Bytes behind the end of a program change nothing about it.
    let new = [&me[..], b"new"].concat();
    std::fs::write(folder.join("okey.exe.new"), &new)?;
    let now = |name: &str| std::fs::read(folder.join(name)).unwrap_or_default();
    let mut previous = start(folder)?;
    let mut good = told(
        "Thay chương trình đang chạy bằng bản mới",
        files.swap_in(ProgramFile::Okey).is_ok() && now("okey.exe") == new,
    );
    let mut next = start(folder)?;
    good &= told("Chạy bản mới", next.try_wait()?.is_none());
    good &= told(
        "Đặt lại bản cũ trong lúc bản mới đang chạy",
        files.put_back(ProgramFile::Okey).is_ok() && now("okey.exe") == me,
    );
    for child in [&mut previous, &mut next] {
        child.kill()?;
        child.wait()?;
    }
    std::thread::sleep(Duration::from_millis(500));
    good &= told("Dọn file phụ sau khi thoát", files.clean_up().is_ok());
    Ok(good)
}

fn main() -> std::io::Result<()> {
    if std::env::args().nth(1).as_deref() == Some(WAIT) {
        std::thread::sleep(Duration::from_secs(20));
        return Ok(());
    }
    let here = std::env::current_exe()?;
    let folder = here.parent().unwrap_or(Path::new(".")).join(FOLDER);
    println!("Thử cách OKey tự thay bản mới, ở {}", folder.display());
    // Fails when something of this name is there: it is not ours then.
    std::fs::create_dir(&folder)?;
    let result = try_here(&folder);
    std::fs::remove_dir_all(&folder)?;
    let good = result?;
    println!("\nKẾT QUẢ: {}", if good { "ĐẠT" } else { "CHƯA ĐẠT" });
    println!("Chụp màn hình này gửi lại. Bấm Enter để đóng.");
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    Ok(())
}
