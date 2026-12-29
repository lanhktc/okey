//! Addresses. There are only addresses of published hosts, always `https`, always port 443:
//! anything else cannot be expressed.

use privacy_permissions::domain::connection::HostName;
use privacy_permissions::domain::net_protocol::{Fetch, RELEASE_INFO_NAME};

const SCHEME: &str = "https://";
const PORT: &str = "443";
/// Longest path with its query; the signed ones of GitHub have about 900 characters.
const MAX_PATH: usize = 4096;
/// The place of release has to be exactly here; from there it may lead to other hosts.
const HOME: &str = "github.com";

/// Where one request goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    host: HostName,
    path: String,
}

fn is_path(path: &str) -> bool {
    let printable = path.bytes().all(|b| (0x21..0x7F).contains(&b));
    path.starts_with('/') && path.len() <= MAX_PATH && printable
}

impl Address {
    /// Reads an address. `None` for another scheme or port, a user name, a host that is not
    /// published, or characters that do not belong there.
    pub fn parse(text: &str) -> Option<Self> {
        let rest = text.strip_prefix(SCHEME)?;
        // The part behind `#` is for browsers and is never sent.
        let rest = rest.split('#').next()?;
        let at = rest.find(['/', '?', '\\']).unwrap_or(rest.len());
        let (host, path) = rest.split_at_checked(at)?;
        let host = match host.split_once(':') {
            Some((host, PORT)) => host,
            Some(_) => return None,
            None => host,
        };
        let path = if path.is_empty() { "/" } else { path };
        is_path(path).then_some(Self {
            host: HostName::published(host)?,
            path: path.to_owned(),
        })
    }

    /// Where a redirect from here leads: a full address, or a path on the same host.
    pub fn follow(&self, location: &str) -> Option<Self> {
        // `//host/path` is another host with the scheme left out.
        if location.starts_with('/') && !location.starts_with("//") {
            let path = location.split('#').next()?;
            return is_path(path).then(|| Self {
                host: self.host.clone(),
                path: path.to_owned(),
            });
        }
        Self::parse(location)
    }

    /// Where something is released. `source`: public address of the source code,
    /// `https://github.com/<owner>/<project>`.
    pub fn of_release(source: &str, fetch: Fetch) -> Option<Self> {
        let source = Self::parse(source)?;
        let mut parts = source.path.split('/').skip(1);
        let is_name = |part: &str| {
            let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.".contains(&b);
            !part.is_empty() && !part.starts_with('.') && part.bytes().all(plain)
        };
        let named = parts.next().is_some_and(is_name) && parts.next().is_some_and(is_name);
        if source.host.as_str() != HOME || !named || parts.next().is_some() {
            return None;
        }
        let project = &source.path;
        let path = match fetch {
            Fetch::ReleaseInfo => format!("{project}/releases/latest/download/{RELEASE_INFO_NAME}"),
            Fetch::File(version, file) => {
                format!("{project}/releases/download/v{version}/{}", file.name())
            }
        };
        Some(Self {
            host: source.host,
            path,
        })
    }

    /// The host.
    pub fn host(&self) -> &HostName {
        &self.host
    }

    /// Path and query.
    pub fn path(&self) -> &str {
        &self.path
    }
}
