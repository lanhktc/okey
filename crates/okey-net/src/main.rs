//! `okey-net.exe check` or `okey-net.exe file <version> <name>`: fetches that one file, writes
//! it to the standard output, names the hosts on the error output, and ends. Reads and writes
//! no file and no registry. Where to is part of the program; nobody can tell it another place.

// No console window appears when `okey.exe` starts it.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
#[allow(
    clippy::disallowed_methods,
    reason = "a program gets its arguments and answers through its outputs and exit code"
)]
fn main() {
    use std::io::Write;

    use okey_net::address::Address;
    use okey_net::fetch::{Fetched, fetch};
    use okey_net::winhttp::WinHttp;
    use privacy_permissions::domain::connection::ConnectionOutcome;
    use privacy_permissions::domain::net_protocol::{Fetch, encode_hosts, exit_code};
    use privacy_permissions::domain::policy::SOURCE_ADDRESS;

    let arguments: Vec<_> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let fetched = || -> Result<Fetched, ConnectionOutcome> {
        let what = Fetch::from_arguments(&arguments).ok_or(ConnectionOutcome::NotMade)?;
        let address = SOURCE_ADDRESS.and_then(|source| Address::of_release(source, what));
        let address = address.ok_or(ConnectionOutcome::NotMade)?;
        Ok(fetch(
            &mut WinHttp::new(what.time_limit())?,
            address,
            what.limit(),
        ))
    };
    let result = fetched().and_then(|fetched| {
        // Nobody may be listening any more; the exit code tells the rest.
        let hosts = encode_hosts(&fetched.hosts);
        let _told = std::io::stderr().write_all(hosts.as_bytes());
        let content = fetched.content?;
        let mut out = std::io::stdout().lock();
        out.write_all(&content)
            .and_then(|()| out.flush())
            .map_err(|_| ConnectionOutcome::NoConnection)
    });
    let outcome = result.err().unwrap_or(ConnectionOutcome::Done);
    std::process::exit(exit_code(outcome));
}

#[cfg(not(windows))]
fn main() {
    // OKey runs on Windows; the rest of this crate is tested on every system.
}
