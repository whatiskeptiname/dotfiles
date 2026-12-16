//! A stand-in media player for the tests: says on the session bus that
//! TITLE by ARTIST is in STATUS (default Playing), until killed. The test
//! session (tests/nested-shot.sh) has its own bus, so it never meets a
//! real player.
//! Usage: fake-mpris ARTIST TITLE [STATUS]

use std::collections::HashMap;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};

struct Root;

#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    #[zbus(property)]
    fn identity(&self) -> String { "Fake".into() }
    #[zbus(property)]
    fn can_quit(&self) -> bool { false }
    #[zbus(property)]
    fn can_raise(&self) -> bool { false }
    #[zbus(property)]
    fn has_track_list(&self) -> bool { false }
    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> { vec![] }
    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> { vec![] }
}

struct Player {
    artist: String,
    title: String,
    status: String,
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    fn next(&self) {}
    fn previous(&self) {}
    fn pause(&self) {}
    fn play_pause(&self) {}
    fn stop(&self) {}
    fn play(&self) {}
    #[zbus(property)]
    fn playback_status(&self) -> String { self.status.clone() }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        let mut md = HashMap::new();
        let id = ObjectPath::try_from("/org/mpris/MediaPlayer2/track/1").unwrap();
        md.insert("mpris:trackid".into(), Value::from(id).try_into().unwrap());
        md.insert("xesam:title".into(), Value::from(self.title.as_str()).try_into().unwrap());
        if !self.artist.is_empty() {
            md.insert("xesam:artist".into(), Value::from(vec![self.artist.as_str()]).try_into().unwrap());
        }
        md.insert("mpris:length".into(), Value::from(180_000_000_i64).try_into().unwrap());
        md
    }
    #[zbus(property)]
    fn position(&self) -> i64 { 42_000_000 }
    #[zbus(property)]
    fn can_go_next(&self) -> bool { true }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool { true }
    #[zbus(property)]
    fn can_play(&self) -> bool { true }
    #[zbus(property)]
    fn can_pause(&self) -> bool { true }
    #[zbus(property)]
    fn can_control(&self) -> bool { true }
}

fn main() -> zbus::Result<()> {
    let mut args = std::env::args().skip(1);
    let artist = args.next().unwrap_or_default();
    let title = args.next().unwrap_or_default();
    let status = args.next().unwrap_or_else(|| "Playing".into());
    let path = "/org/mpris/MediaPlayer2";
    let _conn = zbus::blocking::connection::Builder::session()?
        .name("org.mpris.MediaPlayer2.fake")?
        .serve_at(path, Root)?
        .serve_at(path, Player { artist, title, status })?
        .build()?;
    loop {
        std::thread::park();
    }
}
