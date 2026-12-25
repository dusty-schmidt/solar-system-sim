//! Sends the page and the pictures to browsers. Everyone sees the same run. A browser on this computer can control it,
//! and so can the owner's other devices, which come in through Tailscale.
//!
//! Every connection has a thread of its own. Most just ask for a file; a page then opens one more connection, a "web socket",
//! that stays open and carries messages both ways.
use crate::page;
use crate::picture::{Screen, differences};
use crate::settings;
use crate::show::{Message, Request};
use serde_json::json;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};
use tungstenite::protocol::{Role, WebSocketConfig};
use tungstenite::{Error, WebSocket, handshake::derive_accept_key};

const LONGEST_REQUEST: u64 = 16 * 1024;
/// Other devices get at most 5 pictures a second and move the bodies in between by themselves (page/js/motion.js). They may
/// be on mobile internet, which can be slow and cost money. Pictures of many bodies are large, so those come less often.
const PAUSE_FOR_OTHERS: Duration = Duration::from_millis(200);
const BYTES_PER_SECOND: f64 = 200e3;
/// Pictures on their way to a viewer. With more, a slow connection would fill up with old ones, and the viewer fall behind.
const ON_THEIR_WAY: usize = 2;
const LARGEST_RUN: usize = 256 * 1024 * 1024; // a saved run sent by the page, in bytes

#[derive(Clone)]
pub struct Server {
    pub page: Option<PathBuf>, // a folder with the files of the page, instead of the copies in the program
    pub screen: Arc<Screen>,
    pub show: Sender<Message>,
}

struct Ask {
    path: String,
    headers: HashMap<String, String>, // names in small letters
}

impl Server {
    pub fn run(self, listener: TcpListener) {
        for (viewer, stream) in listener.incoming().enumerate() {
            let Ok(stream) = stream else { continue };
            let server = self.clone();
            std::thread::spawn(move || {
                // Connections break all the time, for example when a phone goes to sleep. The page opens a new one.
                let _ = server.answer(stream, viewer);
            });
        }
    }

    fn answer(&self, mut stream: TcpStream, viewer: usize) -> std::io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        stream.set_write_timeout(Some(Duration::from_secs(30)))?;
        let Some(ask) = read_request(&stream)? else {
            return respond(&mut stream, "400 Bad Request", "text/plain", b"");
        };
        if ask.path == "/live" {
            return self.watch(stream, &ask, viewer);
        }
        if ask.path == "/settings.json" {
            return respond(&mut stream, "200 OK", "application/json", settings::LIST.as_bytes());
        }
        match page::read(self.page.as_deref(), &ask.path) {
            Some((kind, content)) => respond(&mut stream, "200 OK", kind, &content),
            None => respond(&mut stream, "404 Not Found", "text/plain", b"Not found"),
        }
    }

    /// Sends pictures until the viewer leaves.
    fn watch(&self, mut stream: TcpStream, ask: &Ask, viewer: usize) -> std::io::Result<()> {
        let Some(key) = ask.headers.get("sec-websocket-key").filter(|_| ask.from_our_page()) else {
            return respond(&mut stream, "403 Forbidden", "text/plain", b"");
        };
        let accept = derive_accept_key(key.as_bytes());
        write!(
            stream,
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
        )?;
        stream.set_read_timeout(Some(Duration::from_millis(1)))?;
        stream.set_nodelay(true)?;
        let limits = WebSocketConfig::default().max_message_size(Some(LARGEST_RUN)).max_frame_size(Some(LARGEST_RUN));
        let mut socket = WebSocket::from_raw_socket(stream, Role::Server, Some(limits));

        let here = ask.from_this_computer();
        let control = here || ask.from_tailscale();
        let (answer, answers) = channel::<String>();
        let ended = |e: Error| std::io::Error::other(e);
        socket.send(json!({ "type": "hello", "here": here, "control": control }).to_string().into()).map_err(ended)?;
        let (mut seen, mut on_their_way, mut last, mut pause) = (0, 0, None::<Instant>, Duration::ZERO);
        let mut known = Arc::default(); // the bodies that the viewer knows about
        loop {
            // Wait for a new picture, but not for long: the viewer may have something to say.
            let ready = on_their_way < ON_THEIR_WAY && last.is_none_or(|sent| sent.elapsed() >= pause);
            let patience = Duration::from_millis(if ready { 50 } else { 5 });
            let newest = self.screen.picture.lock().unwrap();
            let wait = self.screen.bell.wait_timeout_while(newest, patience, |p| !ready || p.number == seen).unwrap();
            let picture = wait.0.clone();
            drop(wait);
            if ready && picture.number != seen {
                if !Arc::ptr_eq(&picture.bodies, &known) {
                    socket.send(differences(&known, &picture.bodies).into()).map_err(ended)?;
                    known = picture.bodies.clone();
                }
                if !here {
                    pause = PAUSE_FOR_OTHERS.max(Duration::from_secs_f64(picture.frame.len() as f64 / BYTES_PER_SECOND));
                }
                socket.send(picture.frame.clone().into()).map_err(ended)?;
                seen = picture.number;
                on_their_way += 1;
                last = Some(Instant::now());
            }
            for text in answers.try_iter() {
                socket.send(text.into()).map_err(ended)?;
            }
            // Listen until the viewer is silent, but not for long: someone who keeps moving a slider is never silent.
            let since = Instant::now();
            while since.elapsed() < Duration::from_millis(20) {
                match socket.read() {
                    Ok(tungstenite::Message::Text(text)) => match serde_json::from_str::<Request>(&text) {
                        Ok(Request::Arrived) => on_their_way = on_their_way.saturating_sub(1),
                        Ok(request) if control || matches!(request, Request::Select { .. }) => {
                            let _ = self.show.send(Message { viewer, request, answer: answer.clone() });
                        }
                        Ok(_) => {}
                        Err(e) => {
                            let _ = answer.send(json!({ "type": "error", "message": e.to_string() }).to_string());
                        }
                    },
                    Ok(_) => {}
                    Err(Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => break,
                    Err(e) => return Err(ended(e)),
                }
            }
        }
    }
}

impl Ask {
    fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", |v| v)
    }

    /// Browsers say which page opened the connection. Other websites must not get in, not even through a browser on this computer.
    fn from_our_page(&self) -> bool {
        self.header("origin").split_once("://").is_some_and(|(_, host)| host == self.header("host"))
    }

    /// Visitors from other devices come in through Tailscale, which passes them on under another name and adds a header.
    fn from_this_computer(&self) -> bool {
        let name = self.header("host").rsplit_once(':').map_or(self.header("host"), |(name, _)| name);
        matches!(name, "localhost" | "127.0.0.1") && !self.headers.contains_key("x-forwarded-for")
    }

    /// `tailscale serve` says who is asking, and removes this header if a visitor made it up. It leaves it out for visitors from
    /// the public internet. Nobody can go around Tailscale, because the engine only listens to this computer (launch.rs).
    /// See https://tailscale.com/kb/1312/serve#identity-headers
    fn from_tailscale(&self) -> bool {
        !self.header("tailscale-user-login").is_empty()
    }
}

fn read_request(stream: &TcpStream) -> std::io::Result<Option<Ask>> {
    let mut lines = BufReader::new(stream.take(LONGEST_REQUEST)).lines();
    let first = lines.next().transpose()?.unwrap_or_default();
    let Some(path) = first.strip_prefix("GET ").and_then(|rest| rest.split([' ', '?']).next()) else { return Ok(None) };
    let mut headers = HashMap::new();
    for line in lines {
        let line = line?;
        if line.is_empty() {
            return Ok(Some(Ask { path: path.to_string(), headers }));
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.to_lowercase(), value.trim().to_string());
        }
    }
    Ok(None)
}

fn respond(stream: &mut TcpStream, status: &str, kind: &str, content: &[u8]) -> std::io::Result<()> {
    // no-cache: the browser asks again every time, so that after an update it does not mix old files with new ones.
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
        content.len()
    )?;
    stream.write_all(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(host: &str, origin: &str, more: &[(&str, &str)]) -> Ask {
        let headers = [("host", host), ("origin", origin)].iter().chain(more).map(|(k, v)| (k.to_string(), v.to_string())).collect();
        Ask { path: "/live".to_string(), headers }
    }

    #[test]
    fn a_browser_on_this_computer_is_told_apart_from_other_devices() {
        assert!(ask("127.0.0.1:8765", "http://127.0.0.1:8765", &[]).from_this_computer());
        assert!(ask("localhost:8765", "http://localhost:8765", &[]).from_this_computer());
        assert!(!ask("mothership:8765", "http://mothership:8765", &[]).from_this_computer());
        assert!(!ask("127.0.0.1:8765", "http://127.0.0.1:8765", &[("x-forwarded-for", "100.1.2.3")]).from_this_computer());
    }

    #[test]
    fn devices_on_the_owners_tailscale_network_are_recognised() {
        let away = |more| ask("mothership:8765", "http://mothership:8765", more);
        assert!(away(&[("x-forwarded-for", "100.1.2.3"), ("tailscale-user-login", "someone@example.com")]).from_tailscale());
        assert!(!away(&[("x-forwarded-for", "100.1.2.3")]).from_tailscale());
        assert!(!away(&[("x-forwarded-for", "8.8.8.8"), ("tailscale-funnel-request", "?1")]).from_tailscale(), "the public internet");
    }

    #[test]
    fn other_websites_cannot_connect() {
        assert!(ask("127.0.0.1:8765", "http://127.0.0.1:8765", &[]).from_our_page());
        assert!(!ask("127.0.0.1:8765", "https://example.com", &[]).from_our_page());
        assert!(!ask("127.0.0.1:8765", "", &[]).from_our_page());
    }
}
