//! Fetching one file: every hop is checked before it is made.

use privacy_permissions::domain::connection::{ConnectionOutcome, HostName, MAX_HOSTS};

use crate::address::Address;

/// Most redirects followed.
pub const MAX_REDIRECTS: usize = MAX_HOSTS - 1;

/// What a host answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The content.
    Content(Vec<u8>),
    /// It is somewhere else.
    Redirect(String),
    /// Anything else, for example "not found".
    Nothing,
}

/// Makes one request: no name of the program, no cookies, no sign-in, no redirect by itself.
pub trait Transport {
    /// Asks for the address and reads at most `limit` bytes.
    ///
    /// # Errors
    ///
    /// The [`ConnectionOutcome`] when there is no answer that can be used.
    fn get(&mut self, address: &Address, limit: u64) -> Result<Answer, ConnectionOutcome>;
}

/// The result with every host that was contacted, each once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    /// The content; or how it ended without one.
    pub content: Result<Vec<u8>, ConnectionOutcome>,
    /// Hosts.
    pub hosts: Vec<HostName>,
}

/// Fetches one file.
pub fn fetch(transport: &mut dyn Transport, start: Address, limit: u64) -> Fetched {
    let mut hosts = Vec::new();
    let mut address = start;
    for _ in 0..=MAX_REDIRECTS {
        if !hosts.contains(address.host()) {
            hosts.push(address.host().clone());
        }
        let content = match transport.get(&address, limit) {
            Ok(Answer::Content(content)) => Ok(content),
            Ok(Answer::Nothing) => Err(ConnectionOutcome::NotThere),
            Err(outcome) => Err(outcome),
            Ok(Answer::Redirect(location)) => match address.follow(&location) {
                Some(next) => {
                    address = next;
                    continue;
                }
                None => Err(ConnectionOutcome::Blocked),
            },
        };
        return Fetched { content, hosts };
    }
    let content = Err(ConnectionOutcome::Blocked);
    Fetched { content, hosts }
}
