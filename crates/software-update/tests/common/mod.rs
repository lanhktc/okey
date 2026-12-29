//! A computer with OKey in a real folder, a place of release without a network, and keys made
//! for this test run only.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "each test file uses a part; works in a folder of its own that it deletes"
)]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use minisign::KeyPair;
use privacy_permissions::application::center::{Parts, PrivacyCenter};
use privacy_permissions::application::ports::{
    Actual, ChangeStore, LedgerStore, LogStore, NotWritten, SystemChanges,
};
use privacy_permissions::domain::admin::AdminPolicy;
use privacy_permissions::domain::change::{SystemChange, SystemChangeKind, SystemChangeRegistry};
use privacy_permissions::domain::connection::{
    ConnectionOutcome, ConnectionPermit, ConnectionReceipt, ConnectionReport, HostName,
    ProgramFile, UpdateAim, UserActionToken, Version,
};
use privacy_permissions::domain::gate::{Receipt, SystemChangePermit};
use privacy_permissions::domain::language::Language;
use privacy_permissions::domain::log::LogEntry;
use privacy_permissions::domain::net_protocol::Fetch;
use privacy_permissions::domain::permission::{
    ConsentBasis, Decision, PermissionKind, StoredLedger,
};
use privacy_permissions::domain::time::LocalTime;
use sha2::Digest;
use software_update::application::center::{CheckResult, Facts, Refused, UpdateCenter};
use software_update::application::change_over::{After, Opening, change_over, recover};
use software_update::application::ports::{Launcher, Watched};
use software_update::domain::keys::{KeyState, TrustedKey, TrustedKeySet};
use software_update::domain::recovery::Started;
use software_update::infrastructure::disk::{Disk, RealDisk};
use software_update::infrastructure::program_folder::ProgramFolder;
use software_update::infrastructure::state_file::StateFile;

pub const NOW: u64 = 1_800_000_000;
pub const DAY: u64 = 24 * 60 * 60;

pub fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

// ---- Keys and releases ----------------------------------------------------------------------

/// Two keys, made once per run and never stored.
pub fn keys() -> &'static [KeyPair; 2] {
    static KEYS: OnceLock<[KeyPair; 2]> = OnceLock::new();
    KEYS.get_or_init(|| [(); 2].map(|()| KeyPair::generate_unencrypted_keypair().unwrap()))
}

pub fn trusted(states: &[KeyState]) -> TrustedKeySet {
    let key = |(pair, state): (&KeyPair, &KeyState)| TrustedKey {
        public: pair.pk.to_base64(),
        state: *state,
    };
    TrustedKeySet::new(keys().iter().zip(states).map(key).collect())
}

pub fn sign(content: &str, key: usize) -> Vec<u8> {
    let signature = minisign::sign(
        None,
        &keys()[key].sk,
        Cursor::new(content),
        Some("okey-update.txt"),
        None,
    );
    let mut out = signature.unwrap().to_string();
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(content);
    out.into_bytes()
}

/// Content of a file in a version. For `okey.exe` it also says how that version behaves.
pub fn content(version: &str, file: ProgramFile, manner: &str) -> Vec<u8> {
    format!("{} {version} {manner}", file.name()).into_bytes()
}

/// A release: five files and the signed information about them.
#[derive(Clone)]
pub struct Release {
    pub version: String,
    pub date: String,
    pub files: BTreeMap<ProgramFile, Vec<u8>>,
    pub key: usize,
}

impl Release {
    pub fn new(version: &str, manner: &str) -> Self {
        let file = |f: ProgramFile| (f, content(version, f, manner));
        Self {
            version: version.into(),
            date: "2027-01-15".into(),
            files: ProgramFile::ALL.map(file).into(),
            key: 0,
        }
    }

    pub fn text(&self) -> String {
        let Self { version, date, .. } = self;
        let mut out = format!(
            "format = 1\nproduct = \"OKey\"\nversion = \"{version}\"\ndate = \"{date}\"\n\
             [changes]\nvi = \"Sửa lỗi gõ trong Word\"\nen = \"Fixes typing in Word\"\n\
             [privacy]\nvi = \"Không có thay đổi\"\nen = \"Nothing changed\"\n"
        );
        for (file, content) in &self.files {
            let digest = sha2::Sha256::digest(content);
            let digest: String = digest.iter().map(|b| format!("{b:02x}")).collect();
            let (name, size) = (file.name(), content.len());
            out.push_str(&format!(
                "[[file]]\nname = \"{name}\"\nsize = {size}\nsha256 = \"{digest}\"\n"
            ));
        }
        out
    }

    pub fn signed(&self) -> Vec<u8> {
        sign(&self.text(), self.key)
    }
}

/// The place of release, with what it answers.
#[derive(Default)]
pub struct Server {
    pub info: Vec<u8>,
    pub files: BTreeMap<ProgramFile, Vec<u8>>,
    pub fails: Option<ConnectionOutcome>,
    /// Everything that was asked for.
    pub asked: Vec<Fetch>,
}

// ---- Computer ----------------------------------------------------------------------------------

/// Records of the privacy centre, in memory.
#[derive(Default)]
pub struct Records {
    pub ledger: Vec<(PermissionKind, Decision)>,
    pub log: Vec<String>,
    pub log_fails: bool,
    pub admin: AdminPolicy,
}

#[derive(Clone, Default)]
pub struct Shared(pub Rc<RefCell<Records>>);

impl LedgerStore for Shared {
    fn load(&mut self) -> StoredLedger {
        StoredLedger::Known(self.0.borrow().ledger.clone())
    }
    fn save(&mut self, decisions: &[(PermissionKind, Decision)]) -> Result<(), NotWritten> {
        self.0.borrow_mut().ledger = decisions.to_vec();
        Ok(())
    }
}
impl ChangeStore for Shared {
    fn load(&mut self) -> SystemChangeRegistry {
        SystemChangeRegistry::default()
    }
    fn save(&mut self, _: &[SystemChange]) -> Result<(), NotWritten> {
        Ok(())
    }
}
impl LogStore for Shared {
    fn lines(&mut self) -> Vec<String> {
        self.0.borrow().log.clone()
    }
    fn size(&mut self) -> u64 {
        0
    }
    fn append(&mut self, line: &str) -> Result<(), NotWritten> {
        let mut records = self.0.borrow_mut();
        if records.log_fails {
            return Err(NotWritten);
        }
        records.log.push(line.into());
        Ok(())
    }
    fn roll(&mut self) -> Result<(), NotWritten> {
        Ok(())
    }
    fn clear(&mut self) -> Result<(), NotWritten> {
        Ok(())
    }
}
impl SystemChanges for Shared {
    fn perform(&mut self, _: SystemChangePermit) -> Receipt {
        panic!("updating changes nothing in Windows")
    }
    fn actual(&self, _: SystemChangeKind) -> Actual {
        Actual::Absent
    }
    fn admin_policy(&self) -> AdminPolicy {
        self.0.borrow().admin
    }
    fn now(&self) -> LocalTime {
        LocalTime::parse("2027-01-15T09:00:00+07:00").unwrap()
    }
}

/// The disk of the computer. The power can be cut before any change. It does not wait for the
/// real disk, which is slow; the real one is used in `tests/running_program.rs`.
#[derive(Clone, Default)]
pub struct CutDisk {
    /// Changes still possible; `None`: no cut.
    pub left: Rc<Cell<Option<u32>>>,
}

impl CutDisk {
    fn change<T>(&self, f: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
        match self.left.get() {
            Some(0) => return Err(io::Error::other("the power is off")),
            Some(n) => self.left.set(Some(n - 1)),
            None => {}
        }
        f()
    }

    pub fn is_off(&self) -> bool {
        self.left.get() == Some(0)
    }
}

impl Disk for CutDisk {
    fn read(&self, path: &Path, limit: u64) -> io::Result<Vec<u8>> {
        RealDisk.read(path, limit)
    }
    fn exists(&self, path: &Path) -> bool {
        RealDisk.exists(path)
    }
    fn create_dir_all(&self, dir: &Path) -> io::Result<()> {
        RealDisk.create_dir_all(dir)
    }
    fn write_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.change(|| {
            RealDisk.remove(path)?;
            std::fs::write(path, bytes)
        })
    }
    fn add_name(&self, path: &Path, second: &Path) -> io::Result<()> {
        self.change(|| RealDisk.add_name(path, second))
    }
    fn put_in_place(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.change(|| std::fs::rename(from, to))
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        if !RealDisk.exists(path) {
            return Ok(());
        }
        self.change(|| RealDisk.remove(path))
    }
}

/// A computer with OKey 0.1.0 in a portable folder.
pub struct Computer {
    pub folder: PathBuf,
    pub disk: CutDisk,
    pub records: Shared,
    pub server: Server,
    pub trusted: TrustedKeySet,
    /// Programs that were started, as the content of their file.
    pub started: Rc<RefCell<Vec<String>>>,
    pub facts: Facts,
}

impl Drop for Computer {
    fn drop(&mut self) {
        // Its own folder below the temporary one.
        let _nothing_else_is_in_it = std::fs::remove_dir_all(&self.folder);
    }
}

pub fn click(aim: UpdateAim) -> UserActionToken {
    UserActionToken::from_click(aim)
}

impl Computer {
    pub fn new() -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("okey-update-test-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir_all(folder.join("data")).unwrap();
        for file in ProgramFile::ALL {
            std::fs::write(folder.join(file.name()), content("0.1.0", file, "good")).unwrap();
        }
        std::fs::write(folder.join("okey.portable"), "marker").unwrap();
        std::fs::write(folder.join("data/settings.toml"), "of the user").unwrap();
        std::fs::write(folder.join("ghi-chu.txt"), "of the user too").unwrap();
        let trusted = trusted(&[KeyState::Active, KeyState::Active]);
        Self {
            folder,
            disk: CutDisk::default(),
            records: Shared::default(),
            server: Server::default(),
            facts: Facts {
                current: v("0.1.0"),
                has_source: true,
                keys: trusted.clone(),
                elevated: false,
                is_okey_exe: true,
            },
            trusted,
            started: Rc::default(),
        }
    }

    pub fn with_release(version: &str, manner: &str) -> Self {
        let mut this = Self::new();
        this.publish(&Release::new(version, manner));
        this
    }

    pub fn publish(&mut self, release: &Release) {
        self.server.info = release.signed();
        self.server.files = release.files.clone();
    }

    pub fn read(&self, name: &str) -> String {
        let bytes = std::fs::read(self.folder.join(name));
        bytes.map_or_else(|_| "-".into(), |b| String::from_utf8(b).unwrap())
    }

    /// Every file in the folder and its content.
    pub fn everything(&self) -> BTreeMap<String, String> {
        fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, root, out);
                } else {
                    let name = path.strip_prefix(root).unwrap().display().to_string();
                    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
                    out.insert(name.replace('\\', "/"), text);
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(&self.folder, &self.folder, &mut out);
        out
    }

    /// Everything but the state of the update.
    pub fn program_and_data(&self) -> BTreeMap<String, String> {
        let mut all = self.everything();
        all.retain(|name, _| !name.starts_with("data/update.toml"));
        all
    }

    pub fn program_and_data_names(&self) -> Vec<String> {
        self.program_and_data().into_keys().collect()
    }

    pub fn store(&self) -> StateFile<CutDisk> {
        StateFile::new(self.disk.clone(), Some(self.folder.join("data")))
    }

    pub fn files(&self) -> ProgramFolder<CutDisk> {
        self.files_with_state_in(&self.folder.join("data"))
    }

    pub fn files_with_state_in(&self, data: &Path) -> ProgramFolder<CutDisk> {
        ProgramFolder::new(self.disk.clone(), self.folder.clone(), Some(data))
    }

    pub fn privacy(&self) -> PrivacyCenter {
        let shared = || self.records.clone();
        PrivacyCenter::start(Parts {
            ledger: Box::new(shared()),
            changes: Box::new(shared()),
            log: Box::new(shared()),
            system: Box::new(shared()),
        })
    }

    /// The user switched the permission on.
    pub fn allow_checks(&self) {
        let auto = PermissionKind::AutoUpdateCheck;
        let basis = ConsentBasis::PermissionsPage;
        self.privacy().grant(auto, basis).unwrap();
    }

    pub fn center(&self, opening: Opening) -> UpdateCenter {
        let (store, files) = (Box::new(self.store()), Box::new(self.files()));
        UpdateCenter::new(store, files, self.facts.clone(), opening)
    }

    /// The activity log, in Vietnamese.
    pub fn log(&self) -> Vec<String> {
        let records = self.records.0.borrow();
        let entries = records.log.iter().map(|l| LogEntry::parse(l).unwrap());
        entries
            .map(|e| e.event.describe(Language::Vietnamese))
            .collect()
    }

    /// What `desktop-shell` does with a permit: one connection after the other, none after a
    /// failure.
    pub fn fetch(&mut self, permit: ConnectionPermit) -> (ConnectionReceipt, Vec<Vec<u8>>) {
        let fetches: Vec<_> = match permit.aim() {
            UpdateAim::Check => vec![Fetch::ReleaseInfo],
            UpdateAim::Download(version) => {
                let files = permit.files().iter();
                files.map(|f| Fetch::File(version, *f)).collect()
            }
        };
        let (mut reports, mut contents) = (Vec::new(), Vec::new());
        for fetch in fetches {
            self.server.asked.push(fetch);
            if let Some(outcome) = self.server.fails {
                reports.push(ConnectionReport::without_connection(outcome));
                break;
            }
            let content = match fetch {
                Fetch::ReleaseInfo => self.server.info.clone(),
                Fetch::File(_, file) => self.server.files.get(&file).cloned().unwrap_or_default(),
            };
            reports.push(ConnectionReport {
                outcome: ConnectionOutcome::Done,
                hosts: vec![HostName::published("github.com").unwrap()],
                received: content.len() as u64,
            });
            contents.push(content);
        }
        (permit.finished(reports), contents)
    }

    /// The user clicks "check".
    pub fn check(
        &mut self,
        center: &mut UpdateCenter,
        privacy: &mut PrivacyCenter,
    ) -> Result<CheckResult, Refused> {
        let permit = center.begin_check(privacy, Some(click(UpdateAim::Check)), NOW)?;
        let (receipt, contents) = self.fetch(permit);
        Ok(center.check_ended(privacy, receipt, &contents.concat()))
    }

    /// Clicks "check", then "update": everything is next to the files in use afterwards.
    pub fn download(&mut self) -> UpdateCenter {
        let (mut center, mut privacy) = (self.center(Opening::Usual(None)), self.privacy());
        let found = self.check(&mut center, &mut privacy).unwrap();
        let CheckResult::Available(version) = found else {
            panic!("{found:?}");
        };
        let aim = UpdateAim::Download(version);
        let permit = center.begin_update(&mut privacy, click(aim)).unwrap();
        let (receipt, contents) = self.fetch(permit);
        center
            .update_ended(&mut privacy, receipt, &contents)
            .unwrap();
        center
    }

    pub fn change_over(&self) -> After {
        change_over(&mut self.store(), &mut self.files(), &mut self.launcher())
    }

    pub fn launcher(&self) -> Programs {
        Programs {
            folder: self.folder.clone(),
            started: self.started.clone(),
            disk: self.disk.clone(),
        }
    }

    /// Somebody starts a program file of the folder; what that copy does first.
    pub fn open(&self, name: &str) -> (Version, Opening) {
        let text = self.read(name);
        let version = v(text.split(' ').nth(1).unwrap());
        let started = Started {
            version,
            as_old_file: name == "okey.old.exe",
            watched: false,
        };
        let opening = recover(&mut self.store(), &mut self.files(), started);
        (version, opening)
    }

    /// Starts OKey as often as it asks for; the version that runs in the end, and what it told.
    pub fn open_until_it_runs(&self, name: &str) -> (Version, Opening) {
        let mut result = self.open(name);
        for _ in 0..3 {
            if result.1 != Opening::StartAgain {
                return result;
            }
            result = self.open("okey.exe");
        }
        panic!("starts again and again");
    }
}

/// Starts programs that only exist as a text.
pub struct Programs {
    folder: PathBuf,
    started: Rc<RefCell<Vec<String>>>,
    disk: CutDisk,
}

/// A program as its file describes it.
struct Running {
    manner: String,
}

impl Launcher for Programs {
    fn start_watched(&mut self) -> Option<Box<dyn Watched>> {
        let text = std::fs::read_to_string(self.folder.join("okey.exe")).unwrap();
        self.started.borrow_mut().push(text.clone());
        let manner = text.rsplit(' ').next().unwrap().to_owned();
        // Windows refuses a file that is no program.
        (manner != "broken" && !self.disk.is_off()).then(|| Box::new(Running { manner }) as _)
    }
    fn start(&mut self) -> bool {
        let text = std::fs::read_to_string(self.folder.join("okey.exe")).unwrap();
        self.started.borrow_mut().push(text);
        true
    }
}

impl Watched for Running {
    fn is_ready_within(&mut self, limit: Duration) -> bool {
        assert_eq!(limit, Duration::from_secs(15));
        !matches!(self.manner.as_str(), "crashes" | "hangs")
    }
    fn runs_for(&mut self, time: Duration) -> bool {
        assert_eq!(time, Duration::from_secs(10));
        self.manner != "crashes-later"
    }
    fn confirm(&mut self) {}
    fn stop(&mut self) {}
}
