//! `require("dns")`: a DNS server for names a script owns. It answers A and AAAA from a table the script replaces
//! as a whole, NXDOMAIN for every other name, with a TTL of 30 seconds.
//!
//! The servers and the table are the process's: a script that serves an address already served finds it up and
//! changes nothing, so many scripts of one process may each ask for the same server. A server runs on a thread of its
//! own and lives as long as the process.

use std::collections::HashSet;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::{Arc, LazyLock};

use neoc_module::mlua_ir;
use parking_lot::{Mutex, RwLock};

mod wire;

static SERVERS: LazyLock<Mutex<HashSet<SocketAddr>>> = LazyLock::new(Default::default);
static TABLE: LazyLock<RwLock<Arc<Vec<wire::Entry>>>> = LazyLock::new(Default::default);

/// A DNS server for A and AAAA records.
#[mlua_ir::module("dns")]
mod api {
    use super::{Arc, IpAddr, SERVERS, SocketAddr, TABLE, UdpSocket, mlua_ir, wire};
    use mlua_ir::{LuaError, Shape};
    use serde::{Deserialize, Serialize};

    /// Why a call was refused.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum Error {
        /// The address or port is not one to listen on, or the system refused to bind it.
        #[error("cannot listen on {address}:{port}: {reason}")]
        Bind {
            /// The address asked for.
            address: String,
            /// The port asked for.
            port: u16,
            /// What the system said.
            reason: String,
        },
        /// A record's address is not an IPv4 or IPv6 address.
        #[error("{address:?} is not an IP address")]
        BadAddress {
            /// The text given.
            address: String,
        },
        /// A line of a zone is not `name address` or `name address subdomains`.
        #[error("{line:?} is not `name address [subdomains]`")]
        BadLine {
            /// The line given.
            line: String,
        },
    }

    /// Where to listen.
    #[derive(Debug, Clone, Shape, Serialize, Deserialize)]
    pub struct Listen {
        /// An IPv4 or IPv6 address, such as `127.0.0.1`.
        pub address: String,
        /// A UDP port.
        pub port: u16,
    }

    /// A name and what it answers with.
    #[derive(Debug, Clone, Shape, Serialize, Deserialize)]
    pub struct Record {
        /// The name, such as `app.home.arpa`; case and a trailing dot do not matter.
        pub name: String,
        /// An IPv4 address (answers `A`) or IPv6 address (answers `AAAA`).
        pub address: String,
        /// `true` also answers for every name under `name`.
        pub subdomains: Option<bool>,
    }

    /// Serve DNS on a UDP address and port, if it is not served already: a second call for the same address and port
    /// does nothing, and succeeds. Returns the port served (port 0 asks the system for a free one).
    ///
    /// ```luau
    /// local port = assert(dns.serve({ address = "127.0.0.1", port = 0 }))
    /// assert(port > 0)
    /// assert(dns.serve({ address = "127.0.0.1", port = port }) == port)
    /// ```
    pub fn serve(listen: Listen) -> Result<u16, Error> {
        let bind = |reason: String| Error::Bind {
            address: listen.address.clone(),
            port: listen.port,
            reason,
        };
        let ip: IpAddr = listen
            .address
            .parse()
            .map_err(|e: std::net::AddrParseError| bind(e.to_string()))?;
        let want = SocketAddr::new(ip, listen.port);
        let mut servers = SERVERS.lock();
        if listen.port != 0 && servers.contains(&want) {
            return Ok(listen.port);
        }
        let socket = UdpSocket::bind(want).map_err(|e| bind(e.to_string()))?;
        // A bound socket always has an address; `want` is only the fallback.
        let served = socket.local_addr().unwrap_or(want);
        servers.insert(served);
        std::thread::spawn(move || {
            let mut packet = [0u8; 512];
            while let Ok((len, from)) = socket.recv_from(&mut packet) {
                let table = Arc::clone(&TABLE.read());
                if let Some(answer) = wire::reply(&packet[..len], &table) {
                    let _ = socket.send_to(&answer, from);
                }
            }
        });
        Ok(served.port())
    }

    /// Replace every record the servers answer from, all at once.
    ///
    /// ```luau
    /// assert(dns.set_records({ { name = "app.home.arpa", address = "10.0.0.2", subdomains = true } }))
    /// ```
    pub fn set_records(records: Vec<Record>) -> Result<(), Error> {
        let mut table = Vec::with_capacity(records.len());
        for record in records {
            let address = record.address.parse().map_err(|_| Error::BadAddress {
                address: record.address.clone(),
            })?;
            table.push(wire::Entry {
                name: record.name.trim_end_matches('.').to_lowercase(),
                address,
                subdomains: record.subdomains.unwrap_or(false),
            });
        }
        *TABLE.write() = Arc::new(table);
        Ok(())
    }

    /// Replace every record like `set_records`, from one string with a record per line: `name address`, or
    /// `name address subdomains` to also answer for every name under `name`. Blank lines are skipped. One string
    /// crosses into Rust in one copy, where a list of tables costs a copy per field.
    ///
    /// ```luau
    /// assert(dns.set_zone("app.home.arpa 10.0.0.2 subdomains\nv6.home.arpa fd00::1"))
    /// ```
    pub fn set_zone(zone: String) -> Result<(), Error> {
        let mut table = Vec::new();
        for line in zone.lines().filter(|l| !l.trim().is_empty()) {
            let bad = || Error::BadLine {
                line: line.to_string(),
            };
            let mut words = line.split_whitespace();
            let (name, address) = (words.next().ok_or_else(bad)?, words.next().ok_or_else(bad)?);
            let subdomains = match words.next() {
                None => false,
                Some("subdomains") => true,
                Some(_) => return Err(bad()),
            };
            if words.next().is_some() {
                return Err(bad());
            }
            let address = address.parse().map_err(|_| Error::BadAddress {
                address: address.to_string(),
            })?;
            table.push(wire::Entry {
                name: name.trim_end_matches('.').to_lowercase(),
                address,
                subdomains,
            });
        }
        *TABLE.write() = Arc::new(table);
        Ok(())
    }
}

neoc_module::module!(dns, api);

#[cfg(all(test, not(feature = "module")))]
#[path = "lib_tests.rs"]
mod tests;
