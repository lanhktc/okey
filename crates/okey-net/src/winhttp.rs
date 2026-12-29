//! WinHTTP, the HTTPS library of Windows: the only place of OKey that connects, and the only
//! one of this crate with `unsafe`.

#![allow(
    unsafe_code,
    clippy::disallowed_types,
    reason = "FFI boundary of the crate; keeps its own time limit"
)]

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use privacy_permissions::domain::connection::ConnectionOutcome;
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Networking::WinHttp::{
    ERROR_WINHTTP_TIMEOUT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_DISABLE_AUTHENTICATION,
    WINHTTP_DISABLE_COOKIES, WINHTTP_DISABLE_REDIRECTS, WINHTTP_FLAG_SECURE,
    WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
    WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_QUERY_CONTENT_LENGTH,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
    WinHttpSetTimeouts,
};

use crate::address::Address;
use crate::fetch::{Answer, Transport};

const HTTPS_PORT: u16 = 443;
/// Longest silence of the other side at any one step.
const SILENCE: Duration = Duration::from_secs(15);
/// Read at once.
const PART: usize = 32 * 1024;
/// Longest header read, for the address of a redirect, in UTF-16 units.
const MAX_HEADER: usize = 5000;
const OK: u32 = 200;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The last error of WinHTTP as something to tell.
fn failure() -> ConnectionOutcome {
    // SAFETY: no arguments; called right after the call that failed.
    match unsafe { GetLastError() } {
        ERROR_WINHTTP_TIMEOUT => ConnectionOutcome::TimedOut,
        _ => ConnectionOutcome::NoConnection,
    }
}

/// `Ok` when a call of WinHTTP succeeded.
fn check(result: i32) -> Result<(), ConnectionOutcome> {
    if result == 0 { Err(failure()) } else { Ok(()) }
}

/// A handle of WinHTTP, closed once.
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, ConnectionOutcome> {
        if raw.is_null() {
            Err(failure())
        } else {
            Ok(Self(raw))
        }
    }

    fn set(&self, option: u32, value: u32) -> Result<(), ConnectionOutcome> {
        let size = u32::try_from(size_of::<u32>()).unwrap_or(0);
        // SAFETY: the handle is open; the option is a DWORD that is read during the call.
        check(unsafe { WinHttpSetOption(self.0, option, (&raw const value).cast(), size) })
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened by WinHTTP, checked not to be null, closed only here.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Host, port and whether the connection is encrypted. Outside of the tests of this file only
/// [`Transport::get`] makes one: encrypted, port 443.
struct Endpoint<'a> {
    host: &'a str,
    port: u16,
    encrypted: bool,
}

/// Connections through WinHTTP, with the proxy set in Windows.
pub struct WinHttp {
    session: Handle,
    /// When everything has to be over.
    end: Instant,
}

impl WinHttp {
    /// Opens the library; does not connect. `time`: for everything fetched with it. The
    /// program ends by itself then, also when nobody waits for it any more.
    ///
    /// # Errors
    ///
    /// [`ConnectionOutcome::NoConnection`] when Windows refuses.
    #[allow(clippy::disallowed_methods, reason = "keeps its own time limit")]
    pub fn new(time: Duration) -> Result<Self, ConnectionOutcome> {
        let end = Instant::now() + time;
        // SAFETY: a null name of the program is allowed and means that none is sent; the
        // proxy names have to be null for this kind of access.
        let session = Handle::new(unsafe {
            WinHttpOpen(
                null(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            )
        })?;
        let both = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3;
        // Windows 10 does not know TLS 1.3 here and refuses the pair.
        session
            .set(WINHTTP_OPTION_SECURE_PROTOCOLS, both)
            .or_else(|_| {
                session.set(
                    WINHTTP_OPTION_SECURE_PROTOCOLS,
                    WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2,
                )
            })?;
        let silence = i32::try_from(SILENCE.as_millis()).unwrap_or(i32::MAX);
        // SAFETY: the handle is open; plain values.
        check(unsafe { WinHttpSetTimeouts(session.0, silence, silence, silence, silence) })?;
        Ok(Self { session, end })
    }

    fn get_from(
        &self,
        endpoint: &Endpoint<'_>,
        path: &str,
        limit: u64,
    ) -> Result<Answer, ConnectionOutcome> {
        let (host, path, verb) = (wide(endpoint.host), wide(path), wide("GET"));
        // SAFETY: the session is open; NUL-terminated name that outlives the call.
        let connection = Handle::new(unsafe {
            WinHttpConnect(self.session.0, host.as_ptr(), endpoint.port, 0)
        })?;
        let flags = if endpoint.encrypted {
            WINHTTP_FLAG_SECURE
        } else {
            0
        };
        // SAFETY: the connection is open; NUL-terminated texts that outlive the call; null
        // means HTTP/1.1, no referrer and no list of accepted types.
        let request = Handle::new(unsafe {
            WinHttpOpenRequest(
                connection.0,
                verb.as_ptr(),
                path.as_ptr(),
                null(),
                null(),
                null(),
                flags,
            )
        })?;
        let nothing_of_the_user =
            WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_REDIRECTS;
        request.set(WINHTTP_OPTION_DISABLE_FEATURE, nothing_of_the_user)?;
        // SAFETY: the request is open; no additional header and no content.
        check(unsafe { WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) })?;
        // SAFETY: the request was sent; the reserved parameter is null.
        check(unsafe { WinHttpReceiveResponse(request.0, null_mut()) })?;
        match status(&request)? {
            OK => content(&request, limit, self.end).map(Answer::Content),
            301 | 302 | 303 | 307 | 308 => {
                Ok(header(&request, WINHTTP_QUERY_LOCATION)
                    .map_or(Answer::Nothing, Answer::Redirect))
            }
            _ => Ok(Answer::Nothing),
        }
    }
}

impl Transport for WinHttp {
    fn get(&mut self, address: &Address, limit: u64) -> Result<Answer, ConnectionOutcome> {
        let endpoint = Endpoint {
            host: address.host().as_str(),
            port: HTTPS_PORT,
            encrypted: true,
        };
        self.get_from(&endpoint, address.path(), limit)
    }
}

fn status(request: &Handle) -> Result<u32, ConnectionOutcome> {
    let mut value = 0_u32;
    let mut size = u32::try_from(size_of::<u32>()).unwrap_or(0);
    // SAFETY: the answer has arrived; `value` is valid for `size` bytes; no index is used.
    check(unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut value).cast(),
            &mut size,
            null_mut(),
        )
    })?;
    Ok(value)
}

/// A header of the answer; `None` when it is missing, or longer than any real one.
fn header(request: &Handle, which: u32) -> Option<String> {
    let mut text = vec![0_u16; MAX_HEADER];
    let mut size = u32::try_from(size_of_val(text.as_slice())).ok()?;
    // SAFETY: the answer has arrived; `text` is valid for `size` bytes; no index is used.
    let found = unsafe {
        WinHttpQueryHeaders(
            request.0,
            which,
            null(),
            text.as_mut_ptr().cast(),
            &mut size,
            null_mut(),
        )
    };
    // The size comes back in bytes, without the end mark.
    let length = usize::try_from(size).ok()? / size_of::<u16>();
    let text = text.get(..length).filter(|_| found != 0)?;
    String::from_utf16(text).ok()
}

/// Reads the content; one byte too many ends it.
#[allow(clippy::disallowed_methods, reason = "keeps its own time limit")]
fn content(request: &Handle, limit: u64, end: Instant) -> Result<Vec<u8>, ConnectionOutcome> {
    let announced = header(request, WINHTTP_QUERY_CONTENT_LENGTH);
    let announced = announced.and_then(|n| n.trim().parse::<u64>().ok());
    if announced.is_some_and(|n| n > limit) {
        return Err(ConnectionOutcome::TooLarge);
    }
    let mut out = Vec::new();
    let mut part = vec![0_u8; PART];
    let room = u32::try_from(part.len()).unwrap_or(0);
    loop {
        // A server that sends a byte now and then must not keep the program alive.
        if Instant::now() >= end {
            return Err(ConnectionOutcome::TimedOut);
        }
        let mut read = 0_u32;
        // SAFETY: the answer has arrived; `part` is valid for `room` bytes, `read` for one
        // number.
        check(unsafe { WinHttpReadData(request.0, part.as_mut_ptr().cast(), room, &mut read) })?;
        let read = usize::try_from(read).ok().and_then(|n| part.get(..n));
        match read {
            None => return Err(ConnectionOutcome::NoConnection),
            Some([]) => break,
            Some(bytes) => out.extend_from_slice(bytes),
        }
        if u64::try_from(out.len()).unwrap_or(u64::MAX) > limit {
            return Err(ConnectionOutcome::TooLarge);
        }
    }
    // WHY: when the connection breaks, WinHTTP reports the end as if everything had arrived.
    let arrived = u64::try_from(out.len()).ok();
    if announced.is_some() && announced != arrived {
        return Err(ConnectionOutcome::NoConnection);
    }
    Ok(out)
}

#[cfg(test)]
#[path = "winhttp_tests.rs"]
mod tests;
