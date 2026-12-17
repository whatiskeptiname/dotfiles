//! Sway's IPC: messages on its socket ($SWAYSOCK), each "i3-ipc", the
//! payload's length and the message type (native byte order), then the
//! payload (JSON).

use serde_json::Value;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;

const RUN_COMMAND: u32 = 0;
const SUBSCRIBE: u32 = 2;
const GET_OUTPUTS: u32 = 3;
const GET_TREE: u32 = 4;

pub struct Sway(UnixStream);

impl Sway {
    /// Connects to $SWAYSOCK.
    pub fn connect() -> std::io::Result<Sway> {
        let path = std::env::var_os("SWAYSOCK")
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "SWAYSOCK isn't set"))?;
        UnixStream::connect(&path).map(Sway).map_err(|e| {
            std::io::Error::new(e.kind(), format!("{}: {e}", std::path::Path::new(&path).display()))
        })
    }

    fn send(&mut self, kind: u32, payload: &str) -> std::io::Result<()> {
        let mut msg = Vec::from(*b"i3-ipc");
        msg.extend((payload.len() as u32).to_ne_bytes());
        msg.extend(kind.to_ne_bytes());
        msg.extend(payload.as_bytes());
        self.0.write_all(&msg)
    }

    /// The next message from sway: its type and payload.
    fn receive(&mut self) -> std::io::Result<(u32, Value)> {
        let mut head = [0u8; 14];
        self.0.read_exact(&mut head)?;
        if &head[..6] != b"i3-ipc" {
            return Err(std::io::Error::other("not sway's IPC"));
        }
        let len = u32::from_ne_bytes(head[6..10].try_into().unwrap()) as usize;
        let kind = u32::from_ne_bytes(head[10..14].try_into().unwrap());
        let mut payload = vec![0u8; len];
        self.0.read_exact(&mut payload)?;
        Ok((kind, serde_json::from_slice(&payload).map_err(std::io::Error::other)?))
    }

    fn request(&mut self, kind: u32, payload: &str) -> std::io::Result<Value> {
        self.send(kind, payload)?;
        Ok(self.receive()?.1)
    }

    pub fn tree(&mut self) -> std::io::Result<Value> {
        self.request(GET_TREE, "")
    }

    pub fn outputs(&mut self) -> std::io::Result<Value> {
        self.request(GET_OUTPUTS, "")
    }

    /// Runs sway commands (joined with "; "): the errors of those that failed.
    pub fn run(&mut self, commands: &[String]) -> std::io::Result<Vec<String>> {
        if commands.is_empty() {
            return Ok(Vec::new());
        }
        let results = self.request(RUN_COMMAND, &commands.join("; "))?;
        Ok(results.as_array().into_iter().flatten()
            .filter(|r| r.is_object() && !r["success"].as_bool().unwrap_or(false))
            .map(|r| r["error"].as_str().unwrap_or("failed").to_string()).collect())
    }

    /// Subscribes to events (`["output"]`, say): each comes from `next_event`.
    pub fn subscribe(mut self, events: &str) -> std::io::Result<Events> {
        let reply = self.request(SUBSCRIBE, events)?;
        if reply["success"].as_bool() != Some(true) {
            return Err(std::io::Error::other(format!("sway refused to subscribe to {events}")));
        }
        Ok(Events(self))
    }
}

/// Sway's events, as they come.
pub struct Events(Sway);

impl Iterator for Events {
    type Item = Value;
    fn next(&mut self) -> Option<Value> {
        self.0.receive().ok().map(|(_, v)| v)
    }
}

/// Runs sway commands on a connection of their own: the errors (none when
/// sway can't be reached, as swaymsg's empty reply gave).
pub fn run(commands: &[String]) -> Vec<String> {
    Sway::connect().and_then(|mut s| s.run(commands)).unwrap_or_default()
}

/// Sway's outputs ([] when it can't be reached).
pub fn outputs() -> Value {
    Sway::connect().and_then(|mut s| s.outputs()).unwrap_or_else(|_| Value::Array(Vec::new()))
}

/// Sway's window tree (null when it can't be reached).
pub fn tree() -> Value {
    Sway::connect().and_then(|mut s| s.tree()).unwrap_or(Value::Null)
}
