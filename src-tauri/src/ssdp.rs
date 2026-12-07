//! Looks for network players (UPnP/DLNA MediaRenderers) with an SSDP M-SEARCH.
//! Returns their description URLs; the rest (reading descriptions, sending commands) is done in JavaScript.

use std::collections::BTreeSet;
use std::net::UdpSocket;
use std::time::{Duration, Instant};

const SEARCH: &str = "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: urn:schemas-upnp-org:device:MediaRenderer:1\r\n\r\n";

/// The LOCATION header of an SSDP answer.
pub fn location(answer: &str) -> Option<String> {
    answer.lines().find_map(|l| {
        let (name, value) = l.split_once(':')?;
        name.trim().eq_ignore_ascii_case("location").then(|| value.trim().to_string())
    })
}

pub fn search(timeout: Duration) -> Vec<String> {
    let mut found = BTreeSet::new();
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else { return vec![] };
    let _ = sock.set_read_timeout(Some(Duration::from_millis(200)));
    let target = "239.255.255.250:1900";
    let _ = sock.send_to(SEARCH.as_bytes(), target);
    let start = Instant::now();
    let mut resent = false;
    let mut buf = [0u8; 4096];
    while start.elapsed() < timeout {
        if !resent && start.elapsed() > Duration::from_millis(500) {
            let _ = sock.send_to(SEARCH.as_bytes(), target); // UDP may drop the first one
            resent = true;
        }
        if let Ok((n, _)) = sock.recv_from(&mut buf) {
            if let Some(loc) = location(&String::from_utf8_lossy(&buf[..n])) {
                if loc.starts_with("http://") || loc.starts_with("https://") {
                    found.insert(loc);
                }
            }
        }
    }
    found.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_location_header_in_any_case() {
        let a = "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nLocation: http://10.10.1.16:8080/description.xml\r\nST: x\r\n\r\n";
        assert_eq!(location(a).as_deref(), Some("http://10.10.1.16:8080/description.xml"));
        assert_eq!(location("HTTP/1.1 200 OK\r\nST: x\r\n"), None);
    }
}
