//! The DNS wire format, as little as a resolver of A and AAAA needs: one question in, the answer table out.

use std::net::IpAddr;

/// The TTL of every answer, in seconds.
pub const TTL: u32 = 30;

/// One name this server answers for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Lower case, without a trailing dot.
    pub name: String,
    pub address: IpAddr,
    /// Also answers for every name under `name`.
    pub subdomains: bool,
}

const A: u16 = 1;
const AAAA: u16 = 28;
const IN: u16 = 1;

/// The name of the question (lower case, without a trailing dot), its type and the offset where the question ends.
fn question(packet: &[u8]) -> Option<(String, u16, usize)> {
    if packet.len() < 12 || packet[2] & 0x80 != 0 || packet[4..6] != [0, 1] {
        return None;
    }
    let (mut at, mut name) = (12, String::new());
    loop {
        let len = *packet.get(at)? as usize;
        at += 1;
        if len == 0 {
            break;
        }
        if len > 63 {
            return None; // a compression pointer has no place in a question
        }
        if !name.is_empty() {
            name.push('.');
        }
        name.push_str(&String::from_utf8_lossy(packet.get(at..at + len)?).to_lowercase());
        at += len;
    }
    let kind = u16::from_be_bytes([*packet.get(at)?, *packet.get(at + 1)?]);
    Some((name, kind, at + 4)).filter(|(_, _, end)| *end <= packet.len())
}

/// The reply to a query packet, or `None` for what is not a query with one question.
pub fn reply(packet: &[u8], table: &[Entry]) -> Option<Vec<u8>> {
    let (name, kind, end) = question(packet)?;
    let hits: Vec<&Entry> = table
        .iter()
        .filter(|e| name == e.name || (e.subdomains && name.ends_with(&format!(".{}", e.name))))
        .collect();
    let answers: Vec<&&Entry> = hits
        .iter()
        .filter(|e| {
            matches!(
                (kind, e.address),
                (A, IpAddr::V4(_)) | (AAAA, IpAddr::V6(_))
            )
        })
        .collect();
    let mut out = packet[..end].to_vec();
    out[2] = 0x80 | (packet[2] & 0x79); // a response, the query's opcode and RD
    out[3] = if hits.is_empty() { 3 } else { 0 }; // NXDOMAIN, else no error
    out[6..12].copy_from_slice(&[0, answers.len() as u8, 0, 0, 0, 0]);
    for entry in answers {
        out.extend_from_slice(&[0xc0, 0x0c]);
        out.extend_from_slice(&kind.to_be_bytes());
        out.extend_from_slice(&IN.to_be_bytes());
        out.extend_from_slice(&TTL.to_be_bytes());
        match entry.address {
            IpAddr::V4(ip) => {
                out.extend_from_slice(&4u16.to_be_bytes());
                out.extend_from_slice(&ip.octets());
            }
            IpAddr::V6(ip) => {
                out.extend_from_slice(&16u16.to_be_bytes());
                out.extend_from_slice(&ip.octets());
            }
        }
    }
    Some(out)
}
