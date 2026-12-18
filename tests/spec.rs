//! The executable spec: the Gherkin features in `features/`, plus the standard ones neoc-module-spec ships (require,
//! types, performance), run against the built module as a black box by the neoc module kit (`neoc-kit spec`).
//!
//! What answers on the wire is asked by the steps below: a script serves, a Rust thread sends real UDP queries.

use std::net::UdpSocket;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use neoc_module_spec::Spec;

/// A script that serves for a while, and what its server last answered.
#[derive(Default)]
struct Server {
    port: u16,
    script: Option<JoinHandle<std::process::Output>>,
    reply: Option<Vec<u8>>,
}

/// A query for `name` of record type `kind`, id 0x1234, recursion desired.
fn query(name: &str, kind: u16) -> Vec<u8> {
    let mut packet = vec![0x12, 0x34, 0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in name.split('.') {
        packet.push(label.len() as u8);
        packet.extend_from_slice(label.as_bytes());
    }
    packet.extend_from_slice(&[0, (kind >> 8) as u8, kind as u8, 0, 1]);
    packet
}

/// Sends `packet` to the script's server, retrying while it starts, and keeps what comes back (nothing, when
/// nothing does).
fn ask(world: &mut Spec, packet: &[u8], patience: Duration) {
    let server = world.state::<Server>();
    let socket = UdpSocket::bind("127.0.0.1:0").expect("a socket");
    socket
        .set_read_timeout(Some(Duration::from_millis(200)))
        .expect("a timeout");
    let until = Instant::now() + patience;
    let mut buffer = [0u8; 512];
    server.reply = None;
    while Instant::now() < until {
        socket
            .send_to(packet, ("127.0.0.1", server.port))
            .expect("send");
        if let Ok((len, _)) = socket.recv_from(&mut buffer) {
            server.reply = Some(buffer[..len].to_vec());
            return;
        }
    }
}

/// The script: records set, a server on `port`, then alive for 2 s (neoc scripts get no sleep, so it spins on the
/// clock) while the steps query it.
#[given(regex = r"^a script serves (\S+) as (\S+) with subdomains and (\S+) as (\S+)$")]
fn serving(world: &mut Spec, name: String, address: String, name6: String, address6: String) {
    let port = UdpSocket::bind("127.0.0.1:0")
        .expect("a free port")
        .local_addr()
        .expect("its address")
        .port();
    let script = format!(
        "local dns = require(\"dns\")\n\
         assert(dns.set_records({{ {{ name = \"{name}\", address = \"{address}\", subdomains = true }}, \
         {{ name = \"{name6}\", address = \"{address6}\" }} }}))\n\
         assert(dns.serve({{ address = \"127.0.0.1\", port = {port} }}))\n\
         local deadline = os.clock() + 2\nwhile os.clock() < deadline do end\n"
    );
    let handle = std::thread::spawn(move || neoc_module_spec::run_script(&script));
    let server = world.state::<Server>();
    server.port = port;
    server.script = Some(handle);
}

#[when(regex = r"^I ask for (A|AAAA) of (\S+)$")]
fn ask_for(world: &mut Spec, kind: String, name: String) {
    ask(
        world,
        &query(&name, if kind == "A" { 1 } else { 28 }),
        Duration::from_secs(2),
    );
    assert!(
        world.state::<Server>().reply.is_some(),
        "no reply for {kind} {name}"
    );
}

#[when(regex = r"^I send a malformed packet$")]
fn malformed(world: &mut Spec) {
    // Wait for the server to be up first, with a good query, then send what is not one.
    ask(world, &query("app.home.arpa", 1), Duration::from_secs(2));
    ask(world, &[1, 2, 3], Duration::from_millis(600));
}

#[when(regex = r"^I send a question with a compression pointer$")]
fn pointer(world: &mut Spec) {
    let mut packet = query("app.home.arpa", 1);
    packet[12] = 0xc0; // the first label's length byte becomes a pointer, which a question never has
    ask(world, &packet, Duration::from_millis(600));
}

#[then(regex = r"^the answer is (\S+)$")]
fn answer(world: &mut Spec, expected: String) {
    let reply = world.state::<Server>().reply.clone().expect("a reply");
    let (rcode, count) = (reply[3] & 15, reply[7]);
    match expected.as_str() {
        "NXDOMAIN" => assert_eq!(rcode, 3),
        "empty" => assert_eq!((rcode, count), (0, 0)),
        address => {
            assert_eq!((rcode, count), (0, 1));
            let want: std::net::IpAddr = address.parse().expect("an address");
            let size = if want.is_ipv4() { 4 } else { 16 };
            let data = &reply[reply.len() - size..];
            let got: std::net::IpAddr = if size == 4 {
                <[u8; 4]>::try_from(data).expect("4 bytes").into()
            } else {
                <[u8; 16]>::try_from(data).expect("16 bytes").into()
            };
            assert_eq!(got.to_string(), address);
        }
    }
}

#[then(regex = r"^there is no reply$")]
fn no_reply(world: &mut Spec) {
    assert_eq!(world.state::<Server>().reply, None);
}

#[then(regex = r"^the script ends$")]
fn ends(world: &mut Spec) {
    let output = world
        .state::<Server>()
        .script
        .take()
        .expect("a script")
        .join()
        .expect("the thread");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The call of a scenario: the Luau its step wrote.
#[when(regex = r"^I run$")]
fn run(world: &mut Spec, step: &Step) {
    world.call = Some(format!(
        "(function()\n{}\nend)()",
        step.docstring
            .clone()
            .expect("the step has a docstring of Luau")
    ));
}

#[when(regex = r"^I get the error kind of (.+)$")]
fn error_kind(world: &mut Spec, expression: String) {
    world.call = Some(format!(
        "(function()\nlocal ok, err = {expression}\n\
         if ok ~= nil or err == nil then return \"no error\" end\n\
         return err.kind\nend)()"
    ));
}

fn main() {
    neoc_module_spec::run(env!("CARGO_MANIFEST_DIR"));
}
