//! What makes a double click enough: finding a free port, noticing that the engine already runs, and opening the browser.
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::time::Duration;

/// The usual port, and the ones to try after it when another program has taken it.
pub const PORTS: std::ops::RangeInclusive<u16> = 8765..=8768;

/// 127.0.0.1 means that only this computer can connect.
fn address(port: u16) -> SocketAddr {
    ([127, 0, 0, 1], port).into()
}

/// The first of these ports that no other program uses.
pub fn listen(ports: impl Iterator<Item = u16>) -> std::io::Result<TcpListener> {
    let addresses: Vec<SocketAddr> = ports.map(address).collect();
    TcpListener::bind(&addresses[..])
}

/// Whether this simulator already runs on that port. A second one would write to the same saved run.
pub fn already_runs(port: u16) -> bool {
    let ask = || -> std::io::Result<String> {
        let mut stream = TcpStream::connect_timeout(&address(port), Duration::from_millis(200))?;
        stream.set_read_timeout(Some(Duration::from_secs(1)))?;
        stream.write_all(b"GET /version.js HTTP/1.1\r\n\r\n")?;
        let mut answer = String::new();
        stream.take(10_000).read_to_string(&mut answer)?;
        Ok(answer)
    };
    ask().is_ok_and(|answer| answer.contains("APP_VERSION"))
}

/// Shows the page in the browser that this person normally uses. Without one, the link in the terminal has to do.
pub fn open_browser(url: &str) {
    let program = match std::env::consts::OS {
        "windows" => "explorer",
        "macos" => "open",
        _ => "xdg-open",
    };
    let _ = Command::new(program).arg(url).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_in_use_is_skipped() {
        let other = TcpListener::bind(address(0)).unwrap();
        let taken = other.local_addr().unwrap().port();
        assert!(listen([taken].into_iter()).is_err());
        assert!(listen([taken, 0].into_iter()).unwrap().local_addr().unwrap().port() != taken);
    }
}
