//! A provider on this PC that answers however a test wants and remembers what it was asked.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Longer than any time limit in the tests
const STAYS_SILENT: Duration = Duration::from_secs(8);

#[derive(Debug, Clone)]
pub struct Seen {
    pub method: String,
    pub target: String,
    /// Names in lower case
    pub headers: BTreeMap<String, String>,
    /// Everything as it came
    pub raw: String,
}

pub enum Reply {
    Full {
        status: u16,
        headers: Vec<(&'static str, String)>,
        body: Vec<u8>,
    },
    /// Sends these bytes and hangs up.
    Raw(Vec<u8>),
    /// Sends these bytes and then nothing more.
    Stalls(Vec<u8>),
    /// Sends the first bytes and then the others until nobody listens.
    Endless(Vec<u8>, Vec<u8>),
}

pub struct Server {
    pub url: String,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Server {
    /// `answer` also gets the number of the request, from 0.
    pub fn start(answer: impl Fn(usize, &Seen) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (list, answer) = (Arc::clone(&seen), Arc::new(answer));
        // Ends with the process.
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (list, answer) = (Arc::clone(&list), Arc::clone(&answer));
                std::thread::spawn(move || {
                    let Some(request) = receive(&stream) else { return };
                    let number = {
                        let mut list = list.lock().unwrap();
                        list.push(request.clone());
                        list.len() - 1
                    };
                    send(stream, answer(number, &request));
                });
            }
        });
        Self { url, seen }
    }

    pub fn answering(status: u16, body: &str) -> Self {
        let body = body.as_bytes().to_vec();
        Self::start(move |_, _| reply(status, &[], &body))
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    pub fn count(&self) -> usize {
        self.seen().len()
    }
}

/// A server that hangs up without a word
pub fn mute() -> Server {
    Server::start(|_, _| Reply::Raw(Vec::new()))
}

/// An address where nobody listens. Windows takes two seconds to say so, hence `mute` in most tests.
pub fn nobody() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}", listener.local_addr().unwrap())
}

pub fn reply(status: u16, headers: &[(&'static str, &str)], body: &[u8]) -> Reply {
    Reply::Full { status, headers: headers.iter().map(|(name, value)| (*name, (*value).to_owned())).collect(), body: body.to_vec() }
}

fn receive(stream: impl Read) -> Option<Seen> {
    let mut reader = BufReader::new(stream);
    let mut raw = String::new();
    while !raw.ends_with("\r\n\r\n") {
        if reader.read_line(&mut raw).ok()? == 0 {
            return None;
        }
    }
    let mut lines = raw.lines();
    let mut first = lines.next()?.split(' ').map(str::to_owned);
    let (method, target) = (first.next()?, first.next()?);
    let headers = lines.filter_map(|line| line.split_once(':')).map(|(name, value)| (name.to_ascii_lowercase(), value.trim().to_owned())).collect();
    Some(Seen { method, target, headers, raw })
}

/// The client may hang up at any time, so errors while sending mean nothing here.
fn send(mut stream: impl Write, reply: Reply) {
    match reply {
        Reply::Full { status, headers, body } => {
            let headers: String = headers.iter().map(|(name, value)| format!("{name}: {value}\r\n")).collect();
            let head = format!("HTTP/1.1 {status} X\r\n{headers}content-length: {}\r\nconnection: close\r\n\r\n", body.len());
            let _ = stream.write_all(&[head.as_bytes(), &body].concat());
        }
        Reply::Raw(bytes) => {
            let _ = stream.write_all(&bytes);
        }
        Reply::Stalls(bytes) => {
            let _ = stream.write_all(&bytes);
            std::thread::sleep(STAYS_SILENT);
        }
        Reply::Endless(first, others) => {
            let mut going = stream.write_all(&first).is_ok();
            while going {
                going = stream.write_all(&others).is_ok();
            }
        }
    }
}
