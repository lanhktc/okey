//! Feature-Test — what really goes out, seen by a server on this very computer. It is here
//! and not in `tests/` because the product cannot be told another host, not even by a test.
#![allow(
    clippy::disallowed_types,
    clippy::disallowed_methods,
    reason = "a server for the test, on the loopback address only"
)]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread::JoinHandle;

use super::*;

/// Answers one request with `answer`, then `endless` times 64 KB; returns the request.
fn server(answer: String, endless: usize) -> (u16, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let serve = move || {
        let (mut stream, _) = listener.accept().unwrap();
        let request = request_of(&mut stream);
        stream.write_all(answer.as_bytes()).unwrap();
        for _ in 0..endless {
            // The other side hangs up when it has enough.
            if stream.write_all(&[b'x'; 65536]).is_err() {
                break;
            }
        }
        request
    };
    (port, std::thread::spawn(serve))
}

fn request_of(stream: &mut TcpStream) -> String {
    let mut request = Vec::new();
    let mut byte = [0];
    while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap() == 1 {
        request.push(byte[0]);
    }
    String::from_utf8(request).unwrap()
}

fn get(port: u16, limit: u64) -> Result<Answer, ConnectionOutcome> {
    let endpoint = Endpoint {
        host: "127.0.0.1",
        port,
        encrypted: false,
    };
    WinHttp::new(Duration::from_secs(60))?.get_from(&endpoint, "/okey-update.txt", limit)
}

fn answer(status: &str, headers: &str, content: &str) -> String {
    let length = content.len();
    format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\n{headers}\r\n{content}")
}

#[test]
fn yeu_cau_gui_di_chi_co_nhung_gi_giao_thuc_bat_buoc() {
    // Cookies of an answer are not kept for the next request either.
    for _ in 0..2 {
        let (port, server) = server(answer("200 OK", "Set-Cookie: id=1; Path=/\r\n", "abc"), 0);
        assert_eq!(get(port, 100), Ok(Answer::Content(b"abc".to_vec())));
        let expected = format!(
            "GET /okey-update.txt HTTP/1.1\r\nConnection: Keep-Alive\r\nHost: 127.0.0.1:{port}\r\n\r\n"
        );
        assert_eq!(server.join().unwrap(), expected);
    }
}

#[test]
fn chuyen_huong_duoc_tra_ve_de_kiem_chu_khong_tu_di_theo() {
    for status in [
        "301 Moved",
        "302 Found",
        "303 See",
        "307 Temporary",
        "308 Permanent",
    ] {
        let to = "Location: https://evil.example/x?y=z\r\n";
        let (port, server) = server(answer(status, to, ""), 0);
        let expected = Answer::Redirect("https://evil.example/x?y=z".into());
        assert_eq!(get(port, 100), Ok(expected));
        server.join().unwrap();
    }
    let (port, server) = server(answer("302 Found", "", ""), 0);
    assert_eq!(get(port, 100), Ok(Answer::Nothing), "without a place");
    server.join().unwrap();
}

#[test]
fn may_chu_doi_dang_nhap_hoac_bao_loi_thi_khong_gui_gi_them() {
    for (status, headers) in [
        (
            "401 Unauthorized",
            "WWW-Authenticate: Negotiate\r\nWWW-Authenticate: NTLM\r\n",
        ),
        ("407 Proxy", "Proxy-Authenticate: NTLM\r\n"),
        ("404 Not Found", ""),
        ("500 Error", ""),
        ("206 Partial", ""),
    ] {
        let (port, server) = server(answer(status, headers, "sign in"), 0);
        assert_eq!(get(port, 100), Ok(Answer::Nothing), "{status}");
        assert!(!server.join().unwrap().contains("Authorization"));
    }
}

#[test]
fn du_lieu_vo_tan_hoac_qua_lon_thi_dung_lai() {
    let (port, server) = server("HTTP/1.1 200 OK\r\n\r\n".into(), 2000);
    assert_eq!(get(port, 100_000), Err(ConnectionOutcome::TooLarge));
    server.join().unwrap();
    for (limit, fits) in [(4, false), (5, true)] {
        let (port, server) = self::server(answer("200 OK", "", "12345"), 0);
        assert_eq!(get(port, limit).is_ok(), fits);
        server.join().unwrap();
    }
}

#[test]
fn het_gio_thi_tu_dung_du_may_chu_van_con_gui() {
    let (port, server) = server("HTTP/1.1 200 OK\r\n\r\n".into(), 1);
    let endpoint = Endpoint {
        host: "127.0.0.1",
        port,
        encrypted: false,
    };
    let no_time = WinHttp::new(Duration::ZERO).unwrap();
    let result = no_time.get_from(&endpoint, "/x", 1_000_000);
    assert_eq!(result, Err(ConnectionOutcome::TimedOut));
    server.join().unwrap();
}

#[test]
fn khong_ai_tra_loi_hoac_dut_giua_chung_thi_la_khong_ket_noi_duoc() {
    let closed = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = closed.local_addr().unwrap().port();
    drop(closed);
    assert_eq!(get(port, 100), Err(ConnectionOutcome::NoConnection));
    let short = "HTTP/1.1 200 OK\r\nContent-Length: 50\r\n\r\nabc";
    let (port, server) = server(short.into(), 0);
    assert_eq!(get(port, 100), Err(ConnectionOutcome::NoConnection));
    server.join().unwrap();
}
