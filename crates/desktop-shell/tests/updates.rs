//! Feature-Test — updates as the user meets them: menu, window, notification, and the first
//! seconds of a new version. Nothing connects; the keys are made for this run.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::disallowed_methods,
    reason = "test"
)]

mod common;

use std::cell::{Cell, RefCell};
use std::io::Cursor;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use common::privacy::Computer;
use common::{Before, World};
use desktop_shell::application::menu::MenuCommand;
use desktop_shell::application::settings_form::{Control, FieldId};
use desktop_shell::application::sheet::{SheetButton, SheetPart, SheetView};
use desktop_shell::application::shell::Effect;
use desktop_shell::application::update_text;
use desktop_shell::application::updates::{Fetched, UpdateTimer, Updates};
use desktop_shell::domain::language::UiLanguage;
use minisign::KeyPair;
use privacy_permissions::application::connections::ConnectionDenied;
use privacy_permissions::application::ports::NotWritten;
use privacy_permissions::domain::admin::AdminPolicy;
use privacy_permissions::domain::connection::{
    ConnectionOutcome, ConnectionPermit, ConnectionReport, HostName, ProgramFile, UpdateAim,
    Version,
};
use privacy_permissions::domain::permission::PermissionKind;
use sha2::Digest;
use software_update::application::center::{CheckResult, Facts, Refused, UpdateProblem};
use software_update::application::change_over::{End, Opening};
use software_update::application::ports::{
    FileFailed, FolderProblem, NotSaved, ProgramFiles, UpdateStore,
};
use software_update::application::verify::InvalidRelease;
use software_update::domain::keys::{KeyState, TrustedKey, TrustedKeySet};
use software_update::domain::release::{FileDescriptor, ReleaseDate, Sha256};
use software_update::domain::state::{NotOffered, UpdateState};
use software_update::domain::transaction::{Step, UpdateTransaction};

const NOW: u64 = 1_800_000_000;
const DAY: Duration = Duration::from_secs(86_400);
const TWO_MINUTES: Duration = Duration::from_secs(120);
const AUTO: PermissionKind = PermissionKind::AutoUpdateCheck;

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

fn key() -> &'static KeyPair {
    static KEY: OnceLock<KeyPair> = OnceLock::new();
    KEY.get_or_init(|| KeyPair::generate_unencrypted_keypair().unwrap())
}

fn content(file: ProgramFile, version: &str) -> Vec<u8> {
    format!("{} {version}", file.name()).into_bytes()
}

fn release(version: &str) -> Vec<u8> {
    let mut text = format!(
        "format = 1\nproduct = \"OKey\"\nversion = \"{version}\"\ndate = \"2027-01-15\"\n\
         [changes]\nvi = \"Gõ nhanh hơn\"\nen = \"Types faster\"\n\
         [privacy]\nvi = \"Không có thay đổi\"\nen = \"Nothing changed\"\n"
    );
    for file in ProgramFile::ALL {
        let content = content(file, version);
        let digest = sha2::Sha256::digest(&content);
        let digest: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        let (name, size) = (file.name(), content.len());
        text.push_str(&format!(
            "[[file]]\nname = \"{name}\"\nsize = {size}\nsha256 = \"{digest}\"\n"
        ));
    }
    let signed = minisign::sign(None, &key().sk, Cursor::new(&text), None, None).unwrap();
    format!("{}\n{text}", signed.to_string().trim_end()).into_bytes()
}

/// `update.toml` in memory.
#[derive(Clone, Default)]
struct Store(Rc<RefCell<UpdateState>>);

impl UpdateStore for Store {
    fn load(&mut self) -> UpdateState {
        self.0.borrow().clone()
    }
    fn save(&mut self, state: &UpdateState) -> Result<(), NotSaved> {
        *self.0.borrow_mut() = state.clone();
        Ok(())
    }
}

/// The program folder: counts what was put next to the files in use.
#[derive(Clone, Default)]
struct Files {
    new: Rc<Cell<usize>>,
    cleaned: Rc<Cell<usize>>,
}

impl ProgramFiles for Files {
    fn place(&self) -> String {
        "here".into()
    }
    fn check_folder(&mut self) -> Result<(), FolderProblem> {
        Ok(())
    }
    fn is_current(&mut self, _: &FileDescriptor) -> bool {
        false
    }
    fn put_new(&mut self, _: &FileDescriptor, _: &[u8]) -> Result<(), FileFailed> {
        self.new.set(self.new.get() + 1);
        Ok(())
    }
    fn swap_in(&mut self, _: ProgramFile) -> Result<(), FileFailed> {
        panic!("only after OKey has left")
    }
    fn put_back(&mut self, _: ProgramFile) -> Result<(), FileFailed> {
        panic!("only before OKey starts")
    }
    fn clean_up(&mut self) -> Result<(), FileFailed> {
        self.new.set(0);
        self.cleaned.set(self.cleaned.get() + 1);
        Ok(())
    }
}

struct Setup {
    computer: Computer,
    store: Store,
    files: Files,
    now: Rc<Cell<u64>>,
}

impl Setup {
    fn new() -> Self {
        Self {
            computer: Computer::answered(),
            store: Store::default(),
            files: Files::default(),
            now: Rc::new(Cell::new(NOW)),
        }
    }

    fn start(&self) -> World {
        self.start_as("0.1.0", Opening::Usual(None))
    }

    fn start_as(&self, version: &str, opening: Opening) -> World {
        let now = self.now.clone();
        let updates = Updates {
            store: Box::new(self.store.clone()),
            files: Box::new(self.files.clone()),
            facts: Facts {
                current: v(version),
                has_source: true,
                keys: TrustedKeySet::new(vec![TrustedKey {
                    public: key().pk.to_base64(),
                    state: KeyState::Active,
                }]),
                elevated: false,
                is_okey_exe: true,
            },
            opening,
            clock: Box::new(move || now.get()),
        };
        World::after(Before {
            computer: self.computer.clone(),
            updates: Some(updates),
            ..Before::default()
        })
    }

    /// The permission is on since before.
    fn allowed(&self) {
        let mut w = self.start();
        w.open_page(5);
        w.press(FieldId::PermissionAction(AUTO));
        w.app.consent_used(SheetButton::Allow, &[]);
    }

    fn log(&self) -> String {
        self.computer.disk.text("activity.log").unwrap_or_default()
    }
}

/// The one permit the shell asked the host to use.
fn permit(w: &mut World) -> Option<ConnectionPermit> {
    let mut permits = w.app.take_effects().into_iter().filter_map(|e| match e {
        Effect::Fetch(permit) => Some(permit),
        _ => None,
    });
    let permit = permits.next();
    assert!(permits.next().is_none(), "one click, one permit");
    permit
}

fn arrives(w: &mut World, permit: ConnectionPermit, contents: Vec<Vec<u8>>) {
    let report = |c: &Vec<u8>| ConnectionReport {
        outcome: ConnectionOutcome::Done,
        hosts: vec![HostName::published("github.com").unwrap()],
        received: c.len() as u64,
    };
    let reports = contents.iter().map(report).collect();
    let receipt = permit.finished(reports);
    w.app.fetched(Fetched { receipt, contents });
}

fn fails(w: &mut World, permit: ConnectionPermit, outcome: ConnectionOutcome) {
    let receipt = permit.finished(vec![ConnectionReport::without_connection(outcome)]);
    let contents = Vec::new();
    w.app.fetched(Fetched { receipt, contents });
}

fn words(view: &SheetView) -> String {
    let parts = view.parts.iter().map(|p| match p {
        SheetPart::Text(t) | SheetPart::Reader(t) => t.clone(),
        SheetPart::Check { label, .. } => label.clone(),
    });
    parts.collect::<Vec<_>>().join("\n")
}

fn buttons(view: &SheetView) -> Vec<SheetButton> {
    view.buttons.iter().map(|(b, _)| *b).collect()
}

/// Checks from the menu and finds `version`.
fn find(w: &mut World, version: &str) {
    w.choose(MenuCommand::CheckForUpdates);
    let permit = permit(w).unwrap();
    arrives(w, permit, vec![release(version)]);
}

#[test]
fn bam_kiem_tra_tu_khay_hay_cai_dat_thi_mot_ket_noi_va_cua_so_bao_dang_hoi() {
    let setup = Setup::new();
    for from_settings in [false, true] {
        let mut w = setup.start();
        if from_settings {
            w.open_page(3);
            w.press(FieldId::UpdateCheck);
        } else {
            w.choose(MenuCommand::CheckForUpdates);
        }
        let view = w.app.update_view().unwrap();
        assert!(words(&view).contains("Đang hỏi GitHub"));
        assert_eq!(buttons(&view), [SheetButton::Leave]);
        // Clicked again meanwhile: nothing more connects.
        w.app.menu_command(MenuCommand::CheckForUpdates);
        let permit = permit(&mut w).unwrap();
        assert_eq!(permit.aim(), UpdateAim::Check);
        arrives(&mut w, permit, vec![release("0.1.0")]);
        let text = words(&w.app.update_view().unwrap());
        assert!(
            text.contains("đang dùng bản mới nhất: OKey 0.1.0"),
            "{text}"
        );
        assert!(
            text.contains("nơi phát hành: 0.1.0, ngày 15/01/2027"),
            "{text}"
        );
        w.app.update_used(SheetButton::Leave);
        assert!(w.app.update_view().is_none());
    }
}

#[test]
fn mat_mang_thi_noi_ro_huy_thi_dung_ket_noi_va_khong_hien_gi_them() {
    let setup = Setup::new();
    let mut w = setup.start();
    w.choose(MenuCommand::CheckForUpdates);
    let first = permit(&mut w).unwrap();
    fails(&mut w, first, ConnectionOutcome::NoConnection);
    let text = words(&w.app.update_view().unwrap());
    assert!(text.contains("Không kết nối được tới GitHub"));
    assert!(permit(&mut w).is_none(), "not tried again");
    w.app.update_used(SheetButton::Leave);

    w.choose(MenuCommand::CheckForUpdates);
    let second = permit(&mut w).unwrap();
    w.app.update_used(SheetButton::Leave);
    assert_eq!(w.app.take_effects(), [Effect::StopFetch]);
    fails(&mut w, second, ConnectionOutcome::Cancelled);
    assert!(w.app.update_view().is_none());
    // It arrived in the moment the user closed the window: not now.
    w.choose(MenuCommand::CheckForUpdates);
    let third = permit(&mut w).unwrap();
    w.app.update_used(SheetButton::Leave);
    arrives(&mut w, third, vec![release("0.2.0")]);
    assert!(w.app.update_view().is_none() && w.notifications().is_empty());
}

#[test]
fn co_ban_moi_thi_xem_duoc_thay_doi_truoc_roi_moi_chon_cap_nhat() {
    let setup = Setup::new();
    let mut w = setup.start();
    find(&mut w, "0.2.0");
    let view = w.app.update_view().unwrap();
    let text = words(&view);
    for part in [
        "Có OKey 0.2.0, phát hành ngày 15/01/2027",
        "Gõ nhanh hơn",
        "THAY ĐỔI VỀ QUYỀN & RIÊNG TƯ\r\nKhông có thay đổi",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    let all = [SheetButton::Allow, SheetButton::Leave, SheetButton::Skip];
    assert_eq!(buttons(&view), all);
    assert!(permit(&mut w).is_none(), "nothing is downloaded yet");
    w.app.update_used(SheetButton::Allow);
    let permit = permit(&mut w).unwrap();
    assert_eq!(permit.aim(), UpdateAim::Download(v("0.2.0")));
    assert_eq!(permit.files(), ProgramFile::ALL);
    let text = words(&w.app.update_view().unwrap());
    assert!(text.contains("Đang tải OKey 0.2.0") && text.contains("chưa gõ được tiếng Việt"));
    let files = ProgramFile::ALL.map(|f| content(f, "0.2.0")).to_vec();
    arrives(&mut w, permit, files);
    assert_eq!(w.app.take_effects(), [Effect::ChangeOver]);
    assert_eq!(setup.files.new.get(), 5);
    let step = setup.store.0.borrow().transaction.as_ref().unwrap().step;
    assert_eq!(step, Step::Verified);
}

#[test]
fn file_tai_ve_khong_dung_thi_bao_khong_doi_ban_va_ban_dang_dung_giu_nguyen() {
    let setup = Setup::new();
    let mut w = setup.start();
    find(&mut w, "0.2.0");
    w.app.update_used(SheetButton::Allow);
    let permit = permit(&mut w).unwrap();
    let mut files = ProgramFile::ALL.map(|f| content(f, "0.2.0")).to_vec();
    files[4][0] ^= 1;
    arrives(&mut w, permit, files);
    let text = words(&w.app.update_view().unwrap());
    assert!(text.contains("không đúng với bản đã được ký") && text.contains("giữ nguyên"));
    assert!(!w.app.take_effects().contains(&Effect::ChangeOver));
    assert_eq!(setup.files.new.get(), 0);
    assert!(setup.log().contains("update\t0.2.0\t\trejected"));
}

#[test]
fn de_sau_thi_dong_lai_bo_qua_thi_khong_de_nghi_ban_do_nua() {
    let setup = Setup::new();
    let mut w = setup.start();
    find(&mut w, "0.2.0");
    w.app.update_used(SheetButton::Leave);
    assert!(w.app.update_view().is_none());
    w.app.notification_clicked();
    assert!(w.app.update_view().is_none(), "later means later");
    find(&mut w, "0.2.0");
    w.app.update_used(SheetButton::Skip);
    assert!(w.app.update_view().is_none());
    find(&mut w, "0.2.0");
    let view = w.app.update_view().unwrap();
    assert!(words(&view).contains("đã chọn bỏ qua"));
    assert_eq!(buttons(&view), [SheetButton::Leave]);
    // A button that is not there does nothing.
    w.app.update_used(SheetButton::Allow);
    assert!(w.app.update_view().is_some());
}

#[test]
fn chua_cap_quyen_thi_khong_hen_gio_nao_cap_roi_thi_mot_hen_gio_thu_hoi_thi_het() {
    let setup = Setup::new();
    let mut w = setup.start();
    let timers = |w: &mut World| -> Vec<_> {
        let effects = w.app.take_effects().into_iter();
        effects
            .filter_map(|e| match e {
                Effect::UpdateTimer(timer, after) => Some((timer, after)),
                _ => None,
            })
            .collect()
    };
    assert!(timers(&mut w).is_empty());
    w.open_page(5);
    w.press(FieldId::PermissionAction(AUTO));
    w.app.consent_used(SheetButton::Allow, &[]);
    assert_eq!(timers(&mut w), [(UpdateTimer::Check, Some(TWO_MINUTES))]);
    w.press(FieldId::PermissionAction(AUTO));
    assert_eq!(timers(&mut w), [(UpdateTimer::Check, None)]);
    // One that was on its way finds nothing to do.
    w.app.update_timer(UpdateTimer::Check);
    assert!(w.app.take_effects().is_empty());
}

#[test]
fn tu_kiem_tra_thay_ban_moi_thi_chi_mot_thong_bao_bam_vao_thi_xem_thay_doi() {
    let setup = Setup::new();
    setup.allowed();
    let mut w = setup.start();
    let planned = Effect::UpdateTimer(UpdateTimer::Check, Some(TWO_MINUTES));
    assert_eq!(w.app.take_effects(), [planned]);
    w.app.update_timer(UpdateTimer::Check);
    let effects = w.app.take_effects();
    let next = Effect::UpdateTimer(UpdateTimer::Check, Some(DAY));
    assert!(effects.contains(&next), "{effects:?}");
    let [Effect::Fetch(permit), _] = <[Effect; 2]>::try_from(effects).unwrap() else {
        panic!("a permit first");
    };
    assert!(w.app.update_view().is_none(), "no window by itself");
    arrives(&mut w, permit, vec![release("0.2.0")]);
    assert!(w.app.update_view().is_none());
    let told = w.notifications();
    assert_eq!(told.len(), 1);
    assert!(told[0].contains("Có OKey 0.2.0") && told[0].contains("chưa tải gì"));
    w.app.notification_clicked();
    assert!(words(&w.app.update_view().unwrap()).contains("Gõ nhanh hơn"));
}

#[test]
fn dang_toan_man_hinh_thi_thong_bao_cho_toi_khi_thoat_ra() {
    let setup = Setup::new();
    setup.allowed();
    let mut w = setup.start();
    w.app.update_timer(UpdateTimer::Check);
    let permit = permit(&mut w).unwrap();
    w.app.full_screen_changed(true);
    arrives(&mut w, permit, vec![release("0.2.0")]);
    assert!(w.notifications().is_empty());
    w.app.full_screen_changed(false);
    assert_eq!(w.notifications().len(), 1);
    w.app.full_screen_changed(false);
    assert!(w.notifications().is_empty(), "once");
}

#[test]
fn tu_kiem_tra_that_bai_hoac_khong_co_gi_moi_thi_im_lang_con_dang_hoi_ma_bam_thi_thay_ket_qua() {
    let setup = Setup::new();
    setup.allowed();
    let mut w = setup.start();
    w.app.update_timer(UpdateTimer::Check);
    let first = permit(&mut w).unwrap();
    fails(&mut w, first, ConnectionOutcome::NoConnection);
    assert!(w.app.update_view().is_none() && w.notifications().is_empty());
    assert!(setup.log().contains("no-connection"), "the log knows");
    setup.now.set(NOW + 86_400);
    w.app.update_timer(UpdateTimer::Check);
    let second = permit(&mut w).unwrap();
    w.choose(MenuCommand::CheckForUpdates);
    assert!(
        permit(&mut w).is_none(),
        "the same connection serves the user"
    );
    arrives(&mut w, second, vec![release("0.1.0")]);
    assert!(words(&w.app.update_view().unwrap()).contains("bản mới nhất"));
}

#[test]
fn trang_chung_noi_ro_trang_thai_va_nut_bat_mo_dung_hop_xin_quyen_do() {
    let setup = Setup::new();
    let mut w = setup.start();
    w.open_page(3);
    assert!(w.note(FieldId::UpdateNote).unwrap().contains("khi bạn bấm"));
    w.press(FieldId::UpdateDaily);
    let request = w.app.consent_view().unwrap();
    let text = words(&request);
    assert!(text.contains("Tự kiểm tra cập nhật") && text.contains("địa chỉ IP"));
    assert!(!text.contains("Khởi động cùng Windows"));
    w.app.consent_used(SheetButton::Allow, &[]);
    assert!(
        w.note(FieldId::UpdateNote)
            .unwrap()
            .contains("mỗi ngày một lần")
    );
    assert!(w.field(FieldId::UpdateDaily).is_none());
    let field = w.field(FieldId::UpdateCheck).unwrap();
    assert!(field.enabled && matches!(field.control, Control::Button { .. }));
}

#[test]
fn quan_tri_vien_cam_thi_trang_chung_va_cua_so_deu_noi_ly_do_va_khong_ket_noi() {
    let setup = Setup::new();
    setup.allowed();
    let forbidden = AdminPolicy::NONE.without_updates();
    setup.computer.windows.borrow_mut().admin = forbidden;
    let mut w = setup.start();
    assert!(w.app.take_effects().is_empty(), "no timer");
    w.open_page(3);
    assert!(
        w.note(FieldId::UpdateNote)
            .unwrap()
            .contains("Quản trị viên")
    );
    assert!(w.field(FieldId::UpdateDaily).is_none());
    w.press(FieldId::UpdateCheck);
    assert!(permit(&mut w).is_none());
    assert!(words(&w.app.update_view().unwrap()).contains("Quản trị viên của máy đã tắt"));
}

#[test]
fn chua_co_noi_cap_nhat_thi_muc_van_co_va_noi_ro_khong_ket_noi() {
    let mut w = World::new();
    w.open_page(3);
    assert!(
        w.note(FieldId::UpdateNote)
            .unwrap()
            .contains("chưa có nơi cập nhật")
    );
    w.press(FieldId::UpdateCheck);
    assert!(permit(&mut w).is_none());
    assert!(words(&w.app.update_view().unwrap()).contains("không kết nối đi đâu"));
}

#[test]
fn mo_lai_sau_cap_nhat_thi_noi_ket_qua_mot_lan_va_ghi_nhat_ky() {
    for (version, end, told, logged) in [
        (
            "0.2.0",
            End::Installed(v("0.2.0")),
            "Đã cập nhật lên OKey 0.2.0",
            "installed",
        ),
        (
            "0.1.0",
            End::RolledBack(v("0.2.0")),
            "đã quay về 0.1.0",
            "rolled-back",
        ),
        (
            "0.1.0",
            End::NotInstalled(v("0.2.0")),
            "vẫn đang dùng OKey 0.1.0",
            "failed",
        ),
    ] {
        let setup = Setup::new();
        let mut w = setup.start_as(version, Opening::Usual(Some(end)));
        let notes = w.notifications();
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains(told), "{notes:?}");
        assert!(setup.log().contains(&format!("update\t0.2.0\t\t{logged}")));
    }
}

/// `update.toml` as the previous version leaves it.
fn awaiting(setup: &Setup, starts: u32) {
    let files = vec![ProgramFile::Okey];
    let mut tx = UpdateTransaction::begin(v("0.2.0"), v("0.1.0"), "here".into(), files).unwrap();
    tx.step = Step::Awaiting { starts };
    setup.store.0.borrow_mut().transaction = Some(tx);
}

#[test]
fn ban_moi_bao_san_sang_khi_nhan_duoc_phim_va_hien_bieu_tuong_roi_cho_ban_cu_dong_y() {
    let setup = Setup::new();
    awaiting(&setup, 0);
    let mut w = setup.start_as("0.2.0", Opening::UnderWatch);
    w.app.icon_shown(false);
    assert!(w.app.take_effects().is_empty(), "no icon yet");
    w.app.icon_shown(true);
    w.app.icon_shown(true);
    assert_eq!(w.app.take_effects(), [Effect::SayReady], "said once");
    w.app.menu_command(MenuCommand::CheckForUpdates);
    assert!(permit(&mut w).is_none(), "the last update first");
    assert!(w.app.leaves_in_order(), "closed now, that is no failure");
    w.app.watcher_said(true);
    let clean_up = Effect::UpdateTimer(UpdateTimer::CleanUp, Some(Duration::from_secs(3)));
    let effects = w.app.take_effects();
    assert!(
        effects.contains(&clean_up) && effects.len() == 2,
        "{effects:?}"
    );
    assert_eq!(
        setup.files.cleaned.get(),
        0,
        "the previous version still runs"
    );
    w.app.update_timer(UpdateTimer::CleanUp);
    assert_eq!(setup.files.cleaned.get(), 1);
    assert_eq!(setup.store.0.borrow().transaction, None);
    w.app.watcher_said(false);
    assert!(w.app.take_effects().is_empty() && !w.app.leaves_in_order());
}

#[test]
fn ban_moi_khong_nhan_duoc_phim_thi_khong_bao_san_sang() {
    let setup = Setup::new();
    awaiting(&setup, 0);
    let w = setup.start_as("0.2.0", Opening::UnderWatch);
    w.input.borrow_mut().cannot_start = true;
    let mut w = {
        let mut before = Before {
            cannot_start: true,
            computer: setup.computer.clone(),
            ..Before::default()
        };
        before.updates = Some(Updates {
            opening: Opening::UnderWatch,
            store: Box::new(setup.store.clone()),
            ..Updates::impossible(v("0.2.0"))
        });
        World::after(before)
    };
    w.app.take_effects();
    w.app.icon_shown(true);
    assert!(w.app.take_effects().is_empty());
    assert!(!w.app.leaves_in_order());
}

#[test]
fn khong_ai_canh_thi_ban_moi_tu_canh_minh_khong_on_thi_mo_lai_de_quay_ve() {
    let ready_within = Effect::UpdateTimer(UpdateTimer::Settle, Some(Duration::from_secs(15)));
    let then_runs = Effect::UpdateTimer(UpdateTimer::Settle, Some(Duration::from_secs(10)));
    let setup = Setup::new();
    awaiting(&setup, 1);
    let mut w = setup.start_as("0.2.0", Opening::WatchItself);
    assert_eq!(w.app.take_effects(), [ready_within]);
    // It never gets its icon.
    w.app.update_timer(UpdateTimer::Settle);
    assert_eq!(w.app.take_effects(), [Effect::StartAgain]);
    w.app.icon_shown(true);
    assert_eq!(w.app.take_effects(), [then_runs]);
    w.app.update_timer(UpdateTimer::Settle);
    assert!(w.notifications()[0].contains("Đã cập nhật lên OKey 0.2.0"));
    let step = setup.store.0.borrow().transaction.as_ref().unwrap().step;
    assert_eq!(step, Step::Completed);

    // The previous version ended without a word; the user closes the new one in good order.
    awaiting(&setup, 0);
    let mut w = setup.start_as("0.2.0", Opening::UnderWatch);
    w.app.watcher_said(false);
    let ready_within = Effect::UpdateTimer(UpdateTimer::Settle, Some(Duration::from_secs(15)));
    assert_eq!(w.app.take_effects(), [ready_within]);
    let step = || setup.store.0.borrow().transaction.as_ref().unwrap().step;
    assert_eq!(step(), Step::Awaiting { starts: 1 });
    w.app.icon_shown(true);
    assert!(!w.app.leaves_in_order(), "nobody to tell");
    assert_eq!(step(), Step::Completed);
}

#[test]
fn go_okey_thi_dung_ket_noi_va_khong_kiem_tra_nua() {
    let setup = Setup::new();
    setup.allowed();
    let mut w = setup.start();
    w.app.update_timer(UpdateTimer::Check);
    w.open_page(5);
    w.press(FieldId::RemoveOpen);
    w.app.take_effects();
    w.app.removal_used(SheetButton::Allow, &[false]);
    let effects = w.app.take_effects();
    assert!(effects.contains(&Effect::StopFetch));
    assert!(effects.contains(&Effect::UpdateTimer(UpdateTimer::Check, None)));
    setup.now.set(NOW + 10 * 86_400);
    w.app.update_timer(UpdateTimer::Check);
    w.app.menu_command(MenuCommand::CheckForUpdates);
    w.app.notification_clicked();
    assert!(w.app.take_effects().is_empty() && w.app.update_view().is_none());
}

#[test]
fn go_okey_kem_du_lieu_khi_dang_ket_noi_thi_ket_qua_den_muon_khong_ghi_lai_gi() {
    for download in [false, true] {
        let setup = Setup::new();
        let mut w = setup.start();
        w.choose(MenuCommand::CheckForUpdates);
        let mut late = permit(&mut w).unwrap();
        if download {
            arrives(&mut w, late, vec![release("0.2.0")]);
            w.app.update_used(SheetButton::Allow);
            late = permit(&mut w).unwrap();
        }
        w.open_page(5);
        w.press(FieldId::RemoveOpen);
        w.app.removal_used(SheetButton::Allow, &[true]);
        w.app.take_effects();
        let files = ProgramFile::ALL.map(|f| content(f, "0.2.0")).to_vec();
        arrives(&mut w, late, files);
        assert!(w.app.take_effects().is_empty(), "no new version either");
        assert!(!w.app.leaves_in_order());
        let left = setup.computer.disk.names();
        assert!(left.is_empty(), "{left:?}");
    }
}

#[test]
fn dang_doc_thay_doi_ma_okey_tu_kiem_tra_that_bai_thi_cua_so_giu_nguyen() {
    let setup = Setup::new();
    setup.allowed();
    let mut w = setup.start();
    find(&mut w, "0.2.0");
    let reading = w.app.update_view();
    w.app.update_timer(UpdateTimer::Check);
    let by_itself = permit(&mut w).unwrap();
    fails(&mut w, by_itself, ConnectionOutcome::NoConnection);
    assert_eq!(w.app.update_view(), reading);
    assert!(!w.app.take_effects().contains(&Effect::RaiseUpdate));
}

#[test]
fn may_vua_thuc_day_thi_hen_gio_lai_theo_thoi_gian_con_lai() {
    let setup = Setup::new();
    let mut w = setup.start();
    w.app.woke_up();
    assert!(w.app.take_effects().is_empty(), "not allowed: no timer");
    setup.allowed();
    let mut w = setup.start();
    w.app.update_timer(UpdateTimer::Check);
    w.app.take_effects();
    setup.now.set(NOW + 86_400 - 3_600);
    w.app.woke_up();
    let hour = Some(Duration::from_secs(3_600));
    assert_eq!(
        w.app.take_effects(),
        [Effect::UpdateTimer(UpdateTimer::Check, hour)]
    );
}

#[test]
fn moi_ly_do_deu_co_loi_giai_thich_rieng_trong_ca_hai_ngon_ngu() {
    let refused = [
        Refused::NoSource,
        Refused::Busy,
        Refused::OtherCopy,
        Refused::NotOffered,
        Refused::Elevated,
        Refused::Renamed,
        Refused::NotSaved(NotSaved),
        Refused::Folder(FolderProblem::NotWritable),
        Refused::Folder(FolderProblem::CannotReplace),
        Refused::Folder(FolderProblem::NameTaken),
        Refused::Denied(ConnectionDenied::ByAdministrator),
        Refused::Denied(ConnectionDenied::NotPermitted),
    ];
    let same = Refused::Denied(ConnectionDenied::NotRecorded(NotWritten));
    let date = ReleaseDate::parse("2027-01-15").unwrap();
    let not_offered = |why| CheckResult::NotOffered {
        newest: v("0.2.0"),
        date,
        why,
    };
    let reasons = [
        NotOffered::Outdated,
        NotOffered::NotNewer,
        NotOffered::Skipped,
        NotOffered::Blocked,
    ];
    let failed = ConnectionOutcome::ALL.map(CheckResult::Failed);
    let mut all = Vec::new();
    for language in UiLanguage::ALL {
        all.extend(refused.map(|r| update_text::refused(r, language)));
        assert!(all.contains(&update_text::refused(same, language)));
        for result in reasons.map(not_offered).into_iter().chain(failed) {
            all.push(update_text::check_result(result, v("0.1.0"), language));
        }
        let invalid = CheckResult::Invalid(InvalidRelease::BadSignature);
        all.push(update_text::check_result(invalid, v("0.1.0"), language));
        for problem in [UpdateProblem::Rejected, UpdateProblem::NotWritten] {
            all.push(update_text::problem(problem, language));
        }
    }
    let count = all.len();
    all.sort();
    all.dedup();
    // "Done", "not made" and "cancelled" say the same.
    assert_eq!(all.len(), count - 2 * 2);
    assert!(all.iter().all(|t| t.chars().count() > 20));
}

#[test]
fn cua_so_cap_nhat_dung_duoc_bang_ban_phim_trong_ca_hai_ngon_ngu() {
    for language in UiLanguage::ALL {
        let setup = Setup::new();
        let mut w = setup.start();
        w.open_page(3);
        let index = UiLanguage::ALL.iter().position(|l| *l == language).unwrap();
        w.select(FieldId::Language, index);
        find(&mut w, "0.2.0");
        let view = w.app.update_view().unwrap();
        let labels: Vec<_> = view.buttons.iter().map(|(_, l)| *l).collect();
        let mut keys: Vec<_> = labels.iter().map(|l| common::access_key(l)).collect();
        keys.sort_unstable();
        keys.dedup();
        assert!(
            keys.len() == 3 && keys.iter().all(Option::is_some),
            "{labels:?}"
        );
        let expected = ["Types faster", "Gõ nhanh hơn"];
        assert!(expected.iter().any(|t| words(&view).contains(t)));
    }
}

#[test]
fn chi_mot_file_bien_lan_bam_cua_nguoi_dung_thanh_giay_phep() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut folders: Vec<_> = std::fs::read_dir(root)
        .unwrap()
        .map(|e| e.unwrap().path().join("src"))
        .filter(|p| p.is_dir())
        .collect();
    let mut users = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                folders.push(path);
            } else if !name.ends_with("_tests.rs") {
                let source = std::fs::read_to_string(&path).unwrap();
                // Test code sits at the end of each file.
                let product = source.split("#[cfg(test)]").next().unwrap();
                if product.contains("::from_click(") {
                    users.push(name);
                }
            }
        }
    }
    users.sort();
    // The other one shows in its documentation that a click cannot be used twice.
    assert_eq!(users, ["connection.rs", "update_part.rs"]);
}

#[test]
fn khong_biet_thu_muc_cua_minh_thi_khong_doc_khong_ghi_khong_thay_gi() {
    let mut nowhere = Updates::impossible(v("0.1.0"));
    assert!(!nowhere.facts.has_source && nowhere.facts.keys.active() == 0);
    assert_eq!(nowhere.store.load(), UpdateState::default());
    assert_eq!(nowhere.store.save(&UpdateState::default()), Err(NotSaved));
    let files = &mut nowhere.files;
    assert_eq!(files.check_folder(), Err(FolderProblem::NotWritable));
    let file = FileDescriptor {
        file: ProgramFile::Okey,
        size: 1,
        sha256: Sha256([0; 32]),
    };
    assert!(!files.is_current(&file) && files.put_new(&file, b"x").is_err());
    assert!(files.swap_in(ProgramFile::Okey).is_err());
    assert!(files.put_back(ProgramFile::Okey).is_err());
    assert!(files.clean_up().is_ok(), "nothing is there");
    assert_eq!((files.place(), (nowhere.clock)()), (String::new(), 0));
}

#[test]
fn ten_viec_giao_cho_cua_so_khong_lo_noi_dung_trong_ban_ghi_loi() {
    let secret = || String::from("bí mật");
    let setup = Setup::new();
    let mut w = setup.start();
    w.choose(MenuCommand::CheckForUpdates);
    let fetch = Effect::Fetch(permit(&mut w).unwrap());
    let day = Effect::UpdateTimer(UpdateTimer::Check, Some(DAY));
    for (effect, name) in [
        (Effect::Notify(secret()), "Notify"),
        (Effect::ExportMacros(secret()), "ExportMacros"),
        (Effect::ExportLog(secret()), "ExportLog"),
        (Effect::ExportCrash(secret()), "ExportCrash"),
        (Effect::RaiseCrash(false), "RaiseCrash"),
        (Effect::Goodbye(secret()), "Goodbye"),
        (Effect::StartSaveTimer, "StartSaveTimer"),
        (Effect::RaiseConsent(true), "RaiseConsent"),
        (Effect::PickMacroFile, "PickMacroFile"),
        (Effect::Quit, "Quit"),
        (fetch, "Fetch"),
        (day, "UpdateTimer"),
        (Effect::StopFetch, "StopFetch"),
        (Effect::RaiseUpdate, "RaiseUpdate"),
        (Effect::SayReady, "SayReady"),
        (Effect::ChangeOver, "ChangeOver"),
        (Effect::StartAgain, "StartAgain"),
    ] {
        assert_eq!(format!("{effect:?}"), name);
    }
}
