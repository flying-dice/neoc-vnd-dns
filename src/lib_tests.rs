//! Unit tests of the API in lib.rs, run with Luau embedded (`cargo test --lib --no-default-features`); kept out of
//! lib.rs so that coverage measures the module, not its tests. The servers and the table are the process's, so the
//! tests that read answers run one after the other.

use std::net::UdpSocket;
use std::sync::Mutex;
use std::time::Duration;

use neoc_module::mlua::prelude::*;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn call<R: FromLuaMulti>(luau: &str) -> R {
    let lua = neoc_module::testing::lua();
    let exports = crate::dns(&lua).unwrap();
    lua.globals().set("dns", exports).unwrap();
    lua.load(luau).eval().unwrap()
}

/// A query for `name` of `kind` (1 A, 28 AAAA), and what the server at `port` answers: the packet.
fn ask(port: u16, name: &str, kind: u16) -> Vec<u8> {
    let mut query = vec![0x12, 0x34, 0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in name.split('.') {
        query.push(label.len() as u8);
        query.extend_from_slice(label.as_bytes());
    }
    query.extend_from_slice(&[0]);
    query.extend_from_slice(&kind.to_be_bytes());
    query.extend_from_slice(&[0, 1]);
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    socket.send_to(&query, ("127.0.0.1", port)).unwrap();
    let mut packet = [0u8; 512];
    let (len, _) = socket.recv_from(&mut packet).unwrap();
    packet[..len].to_vec()
}

fn serve() -> u16 {
    call::<u16>(r#"return assert(dns.serve({ address = "127.0.0.1", port = 0 }))"#)
}

fn rcode(packet: &[u8]) -> u8 {
    packet[3] & 0x0f
}

fn answers(packet: &[u8]) -> u8 {
    packet[7]
}

/// The table is the process's, and the doc examples (which run beside these tests) replace it: try again if one did.
fn unless_raced(test: fn()) {
    for _ in 0..4 {
        if std::panic::catch_unwind(test).is_ok() {
            return;
        }
    }
    test();
}

#[test]
fn answers_a_and_aaaa_and_nxdomain() {
    unless_raced(check_answers);
}

fn check_answers() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let port = serve();
    call::<()>(
        r#"assert(dns.set_records({
            { name = "App.Home.Arpa.", address = "10.1.2.3" },
            { name = "v6.home.arpa", address = "fd00::1" },
            { name = "wild.home.arpa", address = "10.9.9.9", subdomains = true },
        }))"#,
    );
    let a = ask(port, "app.home.arpa", 1);
    assert_eq!((rcode(&a), answers(&a)), (0, 1));
    assert_eq!(&a[a.len() - 4..], &[10, 1, 2, 3]);
    assert_eq!(&a[a.len() - 10..a.len() - 6], &[0, 0, 0, 30], "TTL 30");
    let six = ask(port, "v6.home.arpa", 28);
    assert_eq!(answers(&six), 1);
    assert_eq!(six[six.len() - 1], 1);
    let none = ask(port, "app.home.arpa", 28);
    assert_eq!(
        (rcode(&none), answers(&none)),
        (0, 0),
        "name exists, no AAAA"
    );
    let sub = ask(port, "x.y.wild.home.arpa", 1);
    assert_eq!(answers(&sub), 1);
    assert_eq!(rcode(&ask(port, "wild.home.arpa", 1)), 0);
    assert_eq!(rcode(&ask(port, "app2.home.arpa", 1)), 3, "NXDOMAIN");
    assert_eq!(
        rcode(&ask(port, "sub.app.home.arpa", 1)),
        3,
        "no wildcard without subdomains"
    );
    call::<()>("assert(dns.set_records({}))");
    assert_eq!(
        rcode(&ask(port, "app.home.arpa", 1)),
        3,
        "replaced as a whole"
    );
}

#[test]
fn a_zone_answers_like_records() {
    unless_raced(check_zone);
}

fn check_zone() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let port = serve();
    call::<()>(
        r#"assert(dns.set_zone("App.Home.Arpa. 10.1.2.3 subdomains\n\nv6.home.arpa fd00::1"))"#,
    );
    assert_eq!(answers(&ask(port, "x.app.home.arpa", 1)), 1);
    assert_eq!(answers(&ask(port, "v6.home.arpa", 28)), 1);
    for (zone, kind) in [
        ("only-a-name", "bad_line"),
        ("a 10.0.0.1 wild", "bad_line"),
        ("a 10.0.0.1 subdomains more", "bad_line"),
        ("a nope", "bad_address"),
    ] {
        let got: String = call(&format!(
            r#"local _, err = dns.set_zone("{zone}"); return err.kind"#
        ));
        assert_eq!(got, kind);
    }
    call::<()>(r#"assert(dns.set_zone(""))"#);
}

#[test]
fn serving_an_address_again_changes_nothing() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let port = serve();
    let again: u16 = call(&format!(
        r#"return assert(dns.serve({{ address = "127.0.0.1", port = {port} }}))"#
    ));
    assert_eq!(again, port);
}

#[test]
fn refuses_what_it_cannot_do() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let kind: String =
        call(r#"local _, err = dns.serve({ address = "not-an-ip", port = 1 }); return err.kind"#);
    assert_eq!(kind, "bind");
    let taken = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    let kind: String = call(&format!(
        r#"local _, err = dns.serve({{ address = "127.0.0.1", port = {port} }}); return err.kind"#
    ));
    assert_eq!(kind, "bind");
    let kind: String = call(
        r#"local _, err = dns.set_records({ { name = "a", address = "nope" } }); return err.kind"#,
    );
    assert_eq!(kind, "bad_address");
}

#[test]
fn ignores_what_is_not_a_query() {
    use crate::wire::reply;
    assert!(reply(&[], &[]).is_none());
    assert!(reply(&[0; 12], &[]).is_none(), "no question");
    let mut response = vec![
        0, 1, 0x80, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, b'a', 0, 0, 1, 0, 1,
    ];
    assert!(reply(&response, &[]).is_none(), "a response");
    response[2] = 0;
    assert!(reply(&response, &[]).is_some());
    response.truncate(response.len() - 1);
    assert!(reply(&response, &[]).is_none(), "cut short");
    let pointer = [0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0xc0, 12, 0, 1, 0, 1];
    assert!(reply(&pointer, &[]).is_none(), "a pointer in a question");
    let unfinished = [0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 5, b'a'];
    assert!(reply(&unfinished, &[]).is_none(), "a label that runs out");
}

#[test]
fn a_packet_that_is_not_a_query_gets_no_reply() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let port = serve();
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket
        .set_read_timeout(Some(Duration::from_millis(300)))
        .unwrap();
    socket.send_to(&[1, 2, 3], ("127.0.0.1", port)).unwrap();
    assert!(socket.recv_from(&mut [0u8; 512]).is_err());
}
