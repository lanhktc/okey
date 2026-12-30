//! Work that may take long (a slow disk, a network, a question of Windows) runs on
//! short-lived threads; results come back as a message. No thread stays when there is nothing to do.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use privacy_permissions::domain::connection::ConnectionPermit;
use windows_input_integration::application::Waker;

use super::drop_target::RawItem;
use super::net_process::{self, Connection};
use super::{link_reader, opener, system, update_run};
use crate::application::launching::{OpenFailure, OpenRequest, home_page};
use crate::application::updates::Fetched;
use crate::application::widget::DroppedItem;
use crate::domain::launcher::ShortcutId;
use crate::domain::macro_file::{MacroFile, read_macro_file};
use crate::domain::shortcut::{ShortcutHealth, ShortcutTarget};

/// A finished job.
pub(super) enum Done {
    /// Dropped items were looked at.
    Looked(Vec<DroppedItem>),
    /// The user chose files for shortcuts, and they were looked at.
    Picked(Result<Vec<DroppedItem>, OpenFailure>),
    /// Targets were checked.
    Checked(Vec<(ShortcutId, ShortcutHealth)>),
    /// A shortcut was opened, or not.
    Opened(ShortcutId, Result<(), OpenFailure>),
    /// The page of OKey was opened, or not.
    HomePage(Result<(), OpenFailure>),
    /// The process with the window that converts text was started, or not.
    TextTools(Result<(), OpenFailure>),
    /// The activity log was saved, or not.
    Exported(Result<(), OpenFailure>),
    /// The failure report was saved, or not.
    CrashSaved(Result<(), OpenFailure>),
    /// The macros were saved, or not.
    MacrosExported(Result<(), OpenFailure>),
    /// What is in the macro file the user picked.
    MacroFile(Result<MacroFile, OpenFailure>),
    /// What `okey-net.exe` brought.
    Fetched(Fetched),
    /// The previous version agreed to this one, or ended without a word.
    PreviousSaid(bool),
}

/// Starts jobs and collects their results.
pub(super) struct Jobs {
    results: Receiver<Done>,
    sender: Sender<Done>,
    waker: Arc<dyn Waker>,
}

impl Jobs {
    /// Jobs that call `waker` when a result is ready.
    pub(super) fn new(waker: Arc<dyn Waker>) -> Self {
        let (sender, results) = mpsc::channel();
        Self {
            results,
            sender,
            waker,
        }
    }

    /// Runs a job on its own thread; `false` when there is none to be had.
    #[allow(
        clippy::disallowed_types,
        reason = "infrastructure::win32 owns the short-lived threads"
    )]
    fn start_maybe(&self, job: impl FnOnce() -> Option<Done> + Send + 'static) -> bool {
        let (sender, waker) = (self.sender.clone(), Arc::clone(&self.waker));
        std::thread::Builder::new()
            .name("okey-job".into())
            .spawn(move || {
                if job().is_some_and(|done| sender.send(done).is_ok()) {
                    waker.wake();
                }
            })
            .is_ok()
    }

    /// The same for a job that always has a result.
    fn start(&self, job: impl FnOnce() -> Done + Send + 'static) -> bool {
        self.start_maybe(|| Some(job()))
    }

    /// Looks at dropped items.
    pub(super) fn look_at(&self, items: Vec<RawItem>) {
        // Without a thread nothing is added; dropping again tries again.
        self.start(move || Done::Looked(link_reader::look_at(items, opener::pictures_of)));
    }

    /// Lets the user choose files for shortcuts and looks at them like dropped ones.
    pub(super) fn pick_shortcuts(&self) {
        let failed = Done::Picked(Err(OpenFailure::Other));
        self.start_or(failed, || {
            Done::Picked(opener::pick_shortcuts().map(|paths| {
                let items = paths.into_iter().map(RawItem::Path).collect();
                link_reader::look_at(items, opener::pictures_of)
            }))
        });
    }

    /// Checks whether targets exist.
    pub(super) fn check(&self, targets: Vec<(ShortcutId, ShortcutTarget)>) {
        self.start(move || {
            let health = |t: &ShortcutTarget| system::target_health(t.location());
            Done::Checked(targets.iter().map(|(id, t)| (*id, health(t))).collect())
        });
    }

    /// Opens a shortcut the user asked for.
    pub(super) fn open(&self, request: OpenRequest) {
        let id = request.id();
        let failed = Done::Opened(id, Err(OpenFailure::Other));
        self.start_or(failed, move || {
            Done::Opened(id, opener::open(request.target()))
        });
    }

    /// Opens the page of OKey in the browser.
    pub(super) fn open_home_page(&self) {
        self.start_or(Done::HomePage(Err(OpenFailure::Other)), || {
            let page = home_page().ok_or(OpenFailure::Other);
            Done::HomePage(page.and_then(|p| opener::open(&p)))
        });
    }

    /// Starts the process with the window that converts text.
    pub(super) fn open_text_tools(&self) {
        let failed = Done::TextTools(Err(OpenFailure::Other));
        self.start_or(failed, || Done::TextTools(opener::open_text_tools()));
    }

    /// Saves the activity log where the user says.
    pub(super) fn export(&self, text: String) {
        let failed = Done::Exported(Err(OpenFailure::Other));
        self.start_or(failed, move || Done::Exported(opener::export_log(&text)));
    }

    /// Saves the failure report where the user says.
    pub(super) fn export_crash(&self, text: String) {
        let failed = Done::CrashSaved(Err(OpenFailure::Other));
        self.start_or(failed, move || {
            Done::CrashSaved(opener::export_crash(&text))
        });
    }

    /// Saves the macros where the user says.
    pub(super) fn export_macros(&self, text: String) {
        let failed = Done::MacrosExported(Err(OpenFailure::Other));
        self.start_or(failed, move || {
            Done::MacrosExported(opener::export_macros(&text))
        });
    }

    /// Lets the user pick a macro file and reads it.
    pub(super) fn pick_macro_file(&self) {
        let failed = Done::MacroFile(Err(OpenFailure::Other));
        // Read here: a large file takes a while.
        self.start_or(failed, || {
            Done::MacroFile(opener::pick_macro_file().map(|bytes| read_macro_file(&bytes)))
        });
    }

    /// Lets `okey-net.exe` connect as the permit says.
    pub(super) fn fetch(&self, permit: ConnectionPermit, connection: Arc<Connection>) {
        // The permit goes with the job. Without a thread it comes back unused, so that the
        // log tells it and the update centre is free again.
        let (sender, permits) = mpsc::channel();
        let sent = sender.send(permit).is_ok();
        let permits = Arc::new(std::sync::Mutex::new(permits));
        let take = |permits: &std::sync::Mutex<Receiver<ConnectionPermit>>| {
            permits.lock().ok().and_then(|p| p.try_recv().ok())
        };
        let for_job = Arc::clone(&permits);
        let started = sent
            && self.start_maybe(move || {
                let permit = take(&for_job)?;
                let folder = system::exe_dir();
                let fetched = net_process::fetch(folder.as_deref(), permit, &connection);
                Some(Done::Fetched(fetched))
            });
        if !started && let Some(permit) = take(&permits) {
            let unused = Fetched {
                receipt: permit.finished(Vec::new()),
                contents: Vec::new(),
            };
            if self.sender.send(Done::Fetched(unused)).is_ok() {
                self.waker.wake();
            }
        }
    }

    /// Waits for the word of the previous version. Without a thread it is as if it had ended.
    pub(super) fn listen_to_previous(&self) {
        self.start_or(Done::PreviousSaid(false), || {
            Done::PreviousSaid(update_run::previous_agrees())
        });
    }

    /// Runs a job; without a thread the result is `failed`.
    fn start_or(&self, failed: Done, job: impl FnOnce() -> Done + Send + 'static) {
        if !self.start(job) && self.sender.send(failed).is_ok() {
            self.waker.wake();
        }
    }

    /// Next result, without waiting.
    pub(super) fn next(&self) -> Option<Done> {
        self.results.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    struct Bell(Sender<()>);

    impl Waker for Bell {
        fn wake(&self) {
            self.0.send(()).unwrap();
        }
    }

    /// Next to a test program there is no `okey-net.exe`.
    #[test]
    fn a_connection_without_the_program_that_connects_comes_back_with_its_receipt() {
        use privacy_permissions::application::center::PrivacyCenter;
        use privacy_permissions::domain::connection::{
            ConnectionBasis, ConnectionOutcome, UpdateAim, UserActionToken,
        };
        use privacy_permissions::domain::permission::StoredLedger;

        use crate::infrastructure::win32::startup::tests::{TestKey, World};

        let answered = StoredLedger::Known(Vec::new());
        let world = World::new(&TestKey::new(), "C:/okey.exe", answered);
        let mut center = PrivacyCenter::start(world.parts());
        let click = UserActionToken::from_click(UpdateAim::Check);
        let permit = center.allow_connection(ConnectionBasis::UserAction(click), &[]);
        let (sender, rings) = mpsc::channel();
        let jobs = Jobs::new(Arc::new(Bell(sender)));
        jobs.fetch(permit.unwrap(), Arc::default());
        rings.recv_timeout(Duration::from_secs(20)).unwrap();
        let Some(Done::Fetched(fetched)) = jobs.next() else {
            panic!("a receipt");
        };
        assert_eq!(fetched.receipt.outcome(), ConnectionOutcome::NoProgram);
    }

    /// Under test the helper is this test program, which does not know the argument and ends
    /// with an error: no dialog opens.
    #[test]
    fn a_helper_that_fails_is_reported_and_the_host_is_woken() {
        let (sender, rings) = mpsc::channel();
        let jobs = Jobs::new(Arc::new(Bell(sender)));
        jobs.export("text".to_owned());
        rings.recv_timeout(Duration::from_secs(20)).unwrap();
        let done = jobs.next();
        assert!(matches!(
            done,
            Some(Done::Exported(Err(OpenFailure::Other)))
        ));
        // Started and left alone: this test program ends at once with that argument.
        jobs.open_text_tools();
        rings.recv_timeout(Duration::from_secs(20)).unwrap();
        assert!(matches!(jobs.next(), Some(Done::TextTools(Ok(())))));
        jobs.export_crash("text".to_owned());
        rings.recv_timeout(Duration::from_secs(20)).unwrap();
        let done = jobs.next();
        assert!(matches!(
            done,
            Some(Done::CrashSaved(Err(OpenFailure::Other)))
        ));
        jobs.export_macros("text".to_owned());
        rings.recv_timeout(Duration::from_secs(20)).unwrap();
        let done = jobs.next();
        assert!(matches!(
            done,
            Some(Done::MacrosExported(Err(OpenFailure::Other)))
        ));
        jobs.pick_shortcuts();
        rings.recv_timeout(Duration::from_secs(20)).unwrap();
        let done = jobs.next();
        assert!(matches!(done, Some(Done::Picked(Err(OpenFailure::Other)))));
        jobs.pick_macro_file();
        rings.recv_timeout(Duration::from_secs(20)).unwrap();
        let done = jobs.next();
        assert!(matches!(
            done,
            Some(Done::MacroFile(Err(OpenFailure::Other)))
        ));
        assert!(jobs.next().is_none());
    }
}
