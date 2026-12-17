//! The media cells: custom/mpris-now (the playing track, scrolling in a
//! 12-character window) and the previous / next buttons beside it. They
//! talk to the players over D-Bus (MPRIS, as playerctl does) and wake only
//! when a player says something changed, or 5 times a second while a long
//! title scrolls. The clicks (`desk media play-pause|previous|next`) pick
//! the player the same way, so the cell and the click agree.

use crate::cell::Cell;

/// Characters of the title the cell shows; longer ones scroll.
pub const WIDTH: usize = 12;
const SEP: &str = "   ";
const ICON_PLAYING: &str = "\u{f040a}";
const ICON_PAUSED: &str = "\u{f03e4}";
const CLICK: &str = "Click: play / pause";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Status {
    Playing,
    Paused,
    Stopped,
}

/// What one player says: its bus name, status and "artist - title".
#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    pub name: String,
    pub status: Status,
    pub text: String,
}

/// The player the cells show and the clicks control. playerctld, when it
/// runs (sway starts it), stands for the player used last, as bare
/// playerctl does; else the first playing player, or the first paused one.
/// None when that one isn't playing or paused.
pub fn pick(players: &[Player]) -> Option<&Player> {
    let shown = |p: &&Player| p.status != Status::Stopped;
    if let Some(p) = players.iter().find(|p| p.name.ends_with(".playerctld")) {
        return Some(p).filter(shown);
    }
    players.iter().find(|p| p.status == Status::Playing)
        .or_else(|| players.iter().find(|p| p.status == Status::Paused))
}

/// Escapes text for Pango markup (the cell and tooltip are markup).
pub fn markup(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The scrolling window over a long title.
#[derive(Debug, Default)]
pub struct Marquee {
    offset: usize,
    text: String,
}

impl Marquee {
    /// The next WIDTH characters to show: short titles padded with spaces
    /// (same room as a long one; the cell's font is monospace), long ones
    /// one character further along on each call, looping with a gap.
    pub fn frame(&mut self, text: &str) -> String {
        if text != self.text {
            self.text = text.to_string();
            self.offset = 0;
        }
        let chars: Vec<char> = text.chars().collect();
        if chars.len() <= WIDTH {
            return format!("{text:<WIDTH$}");
        }
        let looped: Vec<char> = chars.iter().copied().chain(SEP.chars()).collect();
        let window = looped.iter().cycle().skip(self.offset).take(WIDTH).collect();
        self.offset = (self.offset + 1) % looped.len();
        window
    }
}

/// The cell's text for a track: "artist - title", or just the title
/// when there's no artist (browser videos often have none).
pub fn track(artist: &str, title: &str) -> String {
    if artist.is_empty() { title.to_string() } else { format!("{artist} - {title}") }
}

/// Whether the cell is scrolling (and needs a new frame 5 times a second).
pub fn scrolls(player: Option<&Player>) -> bool {
    player.is_some_and(|p| p.text.chars().count() > WIDTH)
}

/// custom/mpris-now's line for `player`.
pub fn now_cell(player: Option<&Player>, marquee: &mut Marquee) -> Cell {
    let Some(p) = player else {
        *marquee = Marquee::default();
        return Cell::default();
    };
    let icon = if p.status == Status::Paused { ICON_PAUSED } else { ICON_PLAYING };
    if p.text.trim().is_empty() {
        return Cell { text: icon.into(), tooltip: CLICK.into(), ..Cell::default() };
    }
    let window = marquee.frame(&p.text);
    Cell {
        text: format!("{icon} {}", markup(&window)),
        // The tooltip has the whole of what the cell scrolls through.
        tooltip: format!("{}\n{CLICK}", markup(&p.text)),
        ..Cell::default()
    }
}

/// A previous / next button's line: the glyph while something plays or is
/// paused, else empty (the cell hides).
pub fn button(player: Option<&Player>, glyph: &str) -> String {
    player.map_or(String::new(), |_| glyph.to_string())
}


// ---- D-Bus (MPRIS) ----

use std::sync::mpsc;
use std::time::Duration;
use zbus::blocking::{Connection, MessageIterator, fdo::DBusProxy, proxy::Builder};
use zbus::proxy::CacheProperties;
use zbus::zvariant::{OwnedValue, Value};

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PATH: &str = "/org/mpris/MediaPlayer2";
const IFACE: &str = "org.mpris.MediaPlayer2.Player";

fn player_proxy<'a>(conn: &Connection, name: &'a str) -> zbus::Result<zbus::blocking::Proxy<'a>> {
    Builder::new(conn).destination(name)?.path(PATH)?.interface(IFACE)?
        .cache_properties(CacheProperties::No).build()
}

fn status_of(s: &str) -> Status {
    match s {
        "Playing" => Status::Playing,
        "Paused" => Status::Paused,
        _ => Status::Stopped,
    }
}

/// The track's text from MPRIS metadata (several artists joined by ", ").
fn track_text(md: &std::collections::HashMap<String, OwnedValue>) -> String {
    let title = md.get("xesam:title").and_then(|v| <&str>::try_from(&**v).ok()).unwrap_or("");
    let artist = match md.get("xesam:artist").map(|v| &**v) {
        Some(Value::Array(a)) => a.iter().filter_map(|x| <&str>::try_from(x).ok()).collect::<Vec<_>>().join(", "),
        Some(v) => <&str>::try_from(v).unwrap_or("").to_string(),
        None => String::new(),
    };
    track(&artist, title)
}

/// Every player on the session bus, in bus-name order.
pub fn players(conn: &Connection) -> Vec<Player> {
    let Ok(names) = DBusProxy::new(conn).and_then(|d| d.list_names().map_err(Into::into)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = names.into_iter().map(|n| n.to_string())
        .filter(|n| n.starts_with(PREFIX)).collect();
    names.sort();
    names.into_iter().filter_map(|name| {
        let proxy = player_proxy(conn, &name).ok()?;
        let status = status_of(&proxy.get_property::<String>("PlaybackStatus").ok()?);
        let text = proxy.get_property::<std::collections::HashMap<String, OwnedValue>>("Metadata")
            .map(|md| track_text(&md)).unwrap_or_default();
        Some(Player { name: name.clone(), status, text })
    }).collect()
}

/// Wakes `tx` whenever a player changes (its properties) or one comes or goes.
pub fn watch(conn: &Connection, tx: mpsc::Sender<()>) -> zbus::Result<()> {
    use zbus::message::Type::Signal;
    let rules = [
        zbus::MatchRule::builder().msg_type(Signal).interface("org.freedesktop.DBus.Properties")?
            .member("PropertiesChanged")?.path(PATH)?.build(),
        zbus::MatchRule::builder().msg_type(Signal).sender("org.freedesktop.DBus")?
            .interface("org.freedesktop.DBus")?.member("NameOwnerChanged")?
            .arg0ns(PREFIX.trim_end_matches('.'))?.build(),
    ];
    for rule in rules {
        let iter = MessageIterator::for_match_rule(rule, conn, Some(64))?;
        let tx = tx.clone();
        std::thread::spawn(move || {
            for _ in iter {
                if tx.send(()).is_err() { break; }
            }
        });
    }
    Ok(())
}

/// `desk media now|prev-button|next-button`: a media cell, for as long as
/// the bar runs it.
fn cell(which: &str) -> zbus::Result<()> {
    let conn = Connection::session()?;
    let (tx, rx) = mpsc::channel();
    watch(&conn, tx)?;
    let mut marquee = Marquee::default();
    let mut list = players(&conn);
    let mut last = None;
    loop {
        let p = pick(&list);
        let line = match which {
            "prev-button" => button(p, "\u{f04ae}"),
            "next-button" => button(p, "\u{f04ad}"),
            _ => now_cell(p, &mut marquee).json(),
        };
        if last.as_ref() != Some(&line) {
            crate::cell::print(&line);
            last = Some(line);
        }
        let woke = if which == "now" && scrolls(p) {
            rx.recv_timeout(Duration::from_millis(200)).is_ok()
        } else {
            rx.recv().is_ok()
        };
        if woke {
            // A change usually comes as several signals: read the players once.
            std::thread::sleep(Duration::from_millis(30));
            while rx.try_recv().is_ok() {}
            list = players(&conn);
        }
    }
}

/// `desk media play-pause|previous|next`: the click, sent to the player the
/// cells show.
fn command(method: &str) -> zbus::Result<()> {
    let conn = Connection::session()?;
    let list = players(&conn);
    let Some(p) = pick(&list)
        .or_else(|| list.iter().find(|p| p.name.ends_with(".playerctld")))
        .or(list.first()) else { return Ok(()) };
    player_proxy(&conn, &p.name)?.call_method(method, &())?;
    Ok(())
}

pub fn run(args: &[String]) -> i32 {
    let result = match args.first().map(String::as_str) {
        Some(w @ ("now" | "prev-button" | "next-button")) => cell(w),
        Some("play-pause") => command("PlayPause"),
        Some("previous") => command("Previous"),
        Some("next") => command("Next"),
        _ => {
            eprintln!("usage: desk media now|prev-button|next-button|play-pause|previous|next");
            return 2;
        }
    };
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("desk media: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(name: &str, status: Status, text: &str) -> Player {
        Player { name: name.into(), status, text: text.into() }
    }

    #[test]
    fn picks_a_playing_player_over_a_paused_one() {
        let ps = [player("a", Status::Paused, "A"), player("b", Status::Playing, "B"),
                  player("c", Status::Playing, "C")];
        assert_eq!(pick(&ps).unwrap().name, "b");
    }

    #[test]
    fn follows_playerctld_when_it_runs() {
        // playerctld stands for the player used last, as bare playerctl does.
        let ps = [player("org.mpris.MediaPlayer2.a", Status::Playing, "A"),
                  player("org.mpris.MediaPlayer2.playerctld", Status::Paused, "B")];
        assert_eq!(pick(&ps).unwrap().text, "B");
        let ps = [player("org.mpris.MediaPlayer2.a", Status::Playing, "A"),
                  player("org.mpris.MediaPlayer2.playerctld", Status::Stopped, "")];
        assert_eq!(pick(&ps), None);
    }

    #[test]
    fn picks_a_paused_player_when_none_plays() {
        let ps = [player("a", Status::Stopped, ""), player("b", Status::Paused, "B")];
        assert_eq!(pick(&ps).unwrap().name, "b");
    }

    #[test]
    fn picks_nothing_when_all_are_stopped() {
        assert_eq!(pick(&[player("a", Status::Stopped, "A")]), None);
        assert_eq!(pick(&[]), None);
    }

    #[test]
    fn escapes_markup() {
        assert_eq!(markup("A & B <i>"), "A &amp; B &lt;i&gt;");
    }

    #[test]
    fn pads_a_short_title() {
        assert_eq!(Marquee::default().frame("Song"), "Song        ");
    }

    #[test]
    fn scrolls_a_long_title_and_loops() {
        let mut m = Marquee::default();
        let text = "Some Artist - Long";             // 18 characters + 3 of gap
        assert_eq!(m.frame(text), "Some Artist ");
        assert_eq!(m.frame(text), "ome Artist -");
        for _ in 2..21 { m.frame(text); }
        assert_eq!(m.frame(text), "Some Artist ");  // back to the start
    }

    #[test]
    fn counts_characters_not_bytes() {
        assert_eq!(Marquee::default().frame("Café Ölü"), "Café Ölü    ");
    }

    #[test]
    fn starts_a_new_title_from_its_beginning() {
        let mut m = Marquee::default();
        m.frame("Some Artist - Long");
        m.frame("Some Artist - Long");
        assert_eq!(m.frame("Other Artist - Song"), "Other Artist");
    }

    #[test]
    fn shows_the_track_with_a_full_tooltip() {
        let p = player("a", Status::Playing, "Some Artist - A & B, a long title");
        let c = now_cell(Some(&p), &mut Marquee::default());
        assert_eq!(c.text, format!("{ICON_PLAYING} Some Artist "));
        assert_eq!(c.tooltip, "Some Artist - A &amp; B, a long title\nClick: play / pause");
    }

    #[test]
    fn shows_the_pause_icon_when_paused() {
        let c = now_cell(Some(&player("a", Status::Paused, "Song")), &mut Marquee::default());
        assert!(c.text.starts_with(ICON_PAUSED));
    }

    #[test]
    fn shows_only_the_icon_without_a_title() {
        let c = now_cell(Some(&player("a", Status::Playing, "")), &mut Marquee::default());
        assert_eq!((c.text.as_str(), c.tooltip.as_str()), (ICON_PLAYING, CLICK));
    }

    #[test]
    fn joins_artist_and_title() {
        assert_eq!(track("Some Artist", "Song"), "Some Artist - Song");
        assert_eq!(track("", "A video"), "A video");
        assert_eq!(track("", ""), "");
    }

    #[test]
    fn hides_when_nothing_plays() {
        let c = now_cell(None, &mut Marquee::default());
        assert_eq!((c.text.as_str(), c.tooltip.as_str()), ("", ""));
        assert_eq!(button(None, "x"), "");
        assert_eq!(button(Some(&player("a", Status::Paused, "")), "x"), "x");
    }
}
