//! `desk aw-watcher`: the ActivityWatch watcher for sway. Feeds three
//! buckets on the local aw-server:
//!   aw-watcher-window_HOST      the focused window {app, title} (the stock
//!                               bucket, so the web UI's Activity view works)
//!   aw-watcher-afk_HOST         {status: afk|not-afk}: no input for
//!                               IDLE_TIMEOUT, unless the focused app is
//!                               playing media
//!   aw-watcher-sway-media_HOST  media playing in a window you're NOT focused
//!                               on (a video on the other monitor), or from
//!                               an app with no window (music in the
//!                               background)
//! Unfocused windows that aren't playing anything count as nothing, as with
//! every mainstream tracker. See "Usage Tracking" in the README.

use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const CLIENT: &str = "aw-watcher-sway";
const IDLE_TIMEOUT: u32 = 180; // seconds without input before AFK (ActivityWatch's default)
const WINDOW_POLL: u64 = 1; // focused-window heartbeat interval
const MEDIA_POLL: u64 = 5; // afk/media heartbeat interval (runs pactl and playerctl)

/// A window in sway's tree, with what the watcher needs of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Win {
    pub id: i64,
    pub pid: i64,
    /// app_of: the app name as ActivityWatch expects it.
    pub app: String,
    /// title_of: the title, with spinners collapsed.
    pub title: String,
    pub output: String,
    pub focused: bool,
    pub visible: bool,
    /// Sway's inhibit_idle: a fullscreen video, say.
    pub inhibit: bool,
}

/// Something playing: its process (if known) and its app's name (if known).
pub type Source = (Option<i64>, Option<String>);

/// 'Google Chrome' / 'google-chrome' / 'Google-chrome' → 'googlechrome'.
pub fn norm(name: &str) -> String {
    name.to_lowercase().chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
}

/// The app's name: Wayland app_id, else the XWayland class, else
/// "unknown". The web UI (v0.13.2) links browser-extension events to the
/// focused window by exact app name, using X11 class names, so Wayland's
/// "google-chrome" becomes "Google-chrome" (else browser time shows "No data").
pub fn app_name(app_id: Option<&str>, class: Option<&str>) -> String {
    let app = [app_id, class].into_iter().flatten().find(|s| !s.is_empty()).unwrap_or("unknown");
    for known in ["Google-chrome", "Chromium", "Chromium-browser"] {
        if app.to_lowercase() == known.to_lowercase() {
            return known.to_string();
        }
    }
    app.to_string()
}

/// Claude Code animates its tab title (◐ ◑ … while working, ✳ when idle).
/// Every frame a new title would stop heartbeats merging, so a minute of
/// work became 60 one-second events: the frames become the idle glyph.
pub fn title(name: &str) -> String {
    name.chars().map(|c| if matches!(c, '◐' | '◑' | '◒' | '◓') { '✳' } else { c }).collect()
}

/// Every real window (it has a process) in sway's tree, output by output,
/// each output's breadth first (tiled, then floating), the scratchpad left
/// out: the order i3ipc gives, which decides ties below.
pub fn windows(tree: &Value) -> Vec<Win> {
    let mut wins = Vec::new();
    for output in tree["nodes"].as_array().into_iter().flatten() {
        let out = output["name"].as_str().unwrap_or("");
        if out == "__i3" {
            continue;
        }
        let mut queue: std::collections::VecDeque<&Value> = children(output).collect();
        while let Some(con) = queue.pop_front() {
            queue.extend(children(con));
            let pid = con["pid"].as_i64().unwrap_or(0);
            let kind = con["type"].as_str().unwrap_or("");
            if pid == 0 || !(kind == "con" || kind == "floating_con") {
                continue;
            }
            wins.push(Win {
                id: con["id"].as_i64().unwrap_or(0),
                pid,
                app: app_name(con["app_id"].as_str(), con["window_properties"]["class"].as_str()),
                title: title(con["name"].as_str().unwrap_or("")),
                output: out.to_string(),
                focused: con["focused"].as_bool().unwrap_or(false),
                visible: con["visible"].as_bool().unwrap_or(false),
                inhibit: con["inhibit_idle"].as_bool().unwrap_or(false),
            });
        }
    }
    wins
}

/// A container's children: tiled, then floating.
fn children(con: &Value) -> impl Iterator<Item = &Value> {
    con["nodes"].as_array().into_iter().flatten().chain(con["floating_nodes"].as_array().into_iter().flatten())
}

/// Which windows are playing (by id), and the names of sources that match
/// no window. A window inhibiting idle counts as playing. A source is
/// matched by process ancestry (audio often comes from a child process),
/// else by app name, preferring a visible window of that app.
pub fn playing(wins: &[Win], sources: &[Source], ancestors: &dyn Fn(i64) -> HashSet<i64>)
               -> (HashSet<i64>, Vec<String>) {
    let mut on: HashSet<i64> = wins.iter().filter(|w| w.inhibit).map(|w| w.id).collect();
    let mut unmatched = Vec::new();
    for (pid, name) in sources {
        let mut found = pid.filter(|&p| p != 0).and_then(|p| {
            let chain = ancestors(p);
            wins.iter().find(|w| chain.contains(&w.pid))
        });
        let name = name.as_deref().filter(|n| !n.is_empty());
        if found.is_none() && let Some(name) = name {
            let key = norm(name);
            let cands: Vec<&Win> = wins.iter().filter(|w| {
                let app = norm(&w.app);
                !key.is_empty() && (key.contains(&app) || app.contains(&key))
            }).collect();
            found = cands.iter().find(|w| w.visible).or(cands.first()).copied();
        }
        match (found, name) {
            (Some(w), _) => { on.insert(w.id); }
            (None, Some(name)) => unmatched.push(name.to_string()),
            (None, None) => {}
        }
    }
    (on, unmatched)
}

/// The focused window's heartbeat data.
pub fn window_data(wins: &[Win]) -> Option<Value> {
    wins.iter().find(|w| w.focused).map(|w| json!({"app": w.app, "title": w.title}))
}

/// A media tick's afk status, and the background media heartbeat to send
/// (one source per tick, since a bucket's heartbeats only merge with its
/// latest event: a visible window beats a hidden one beats a stream with
/// no window).
pub fn decide(wins: &[Win], playing: &HashSet<i64>, unmatched: &[String], idle: bool)
              -> (&'static str, Option<Value>) {
    let focused = wins.iter().find(|w| w.focused);
    let watching_focused = focused.is_some_and(|f| playing.contains(&f.id));
    let afk = if idle && !watching_focused { "afk" } else { "not-afk" };
    let mut bg: Vec<&Win> = wins.iter()
        .filter(|w| playing.contains(&w.id) && focused.is_none_or(|f| f.id != w.id)).collect();
    bg.sort_by_key(|w| !w.visible); // stable: visible first, else tree order
    let media = match (bg.first(), unmatched.first()) {
        (Some(w), _) => Some(json!({"app": w.app, "title": w.title, "output": w.output, "visible": w.visible})),
        (None, Some(name)) => Some(json!({"app": name, "title": "", "output": "", "visible": false})),
        (None, None) => None,
    };
    (afk, media)
}

/// The parent of a process, from its /proc/PID/stat line. The name in
/// brackets may hold spaces and brackets, so it's read after the last ')'.
pub fn ppid_of_stat(stat: &str) -> Option<i64> {
    stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
}

/// What's playing according to pactl's sink inputs (JSON): every stream
/// that isn't corked (paused).
pub fn pactl_sources(json: &str) -> Vec<Source> {
    let Ok(Value::Array(streams)) = serde_json::from_str::<Value>(json) else { return Vec::new() };
    streams.iter().filter(|s| !s["corked"].as_bool().unwrap_or(false)).map(|s| {
        let props = &s["properties"];
        let pid = props["application.process.id"].as_str()
            .filter(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())).and_then(|p| p.parse().ok());
        let name = ["application.name", "application.process.binary"].iter()
            .filter_map(|k| props[*k].as_str()).find(|n| !n.is_empty()).map(String::from);
        (pid, name)
    }).collect()
}

/// An MPRIS player that's playing, as a source: "chromium.instance10926"
/// is chromium, process 10926. playerctld only stands for another player.
pub fn player_source(instance: &str) -> Option<Source> {
    if instance == "playerctld" {
        return None;
    }
    let (name, suffix) = instance.split_once(".instance").unwrap_or((instance, ""));
    let pid = (!suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())).then(|| suffix.parse().ok()).flatten();
    Some((pid, Some(name.to_string())))
}

/// An ActivityWatch timestamp: UTC, ISO 8601 with microseconds.
pub fn timestamp(unix_micros: i64) -> String {
    let (secs, micros) = (unix_micros.div_euclid(1_000_000), unix_micros.rem_euclid(1_000_000));
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{micros:06}+00:00", rest / 3600, rest % 3600 / 60, rest % 60)
}

// ── ActivityWatch's REST API, over plain HTTP ─────────────────────────────

/// aw-server's address, from AW_URL ("http://localhost:5600/api/0").
struct Server {
    host: String,
    prefix: String,
}

impl Server {
    fn from_env() -> Result<Server, String> {
        let url = std::env::var("AW_URL").unwrap_or_else(|_| "http://localhost:5600/api/0".into());
        let rest = url.strip_prefix("http://").ok_or_else(|| format!("AW_URL isn't http://: {url}"))?;
        let (host, prefix) = rest.split_once('/').map_or((rest, String::new()), |(h, p)| (h, format!("/{p}")));
        Ok(Server { host: host.to_string(), prefix: prefix.trim_end_matches('/').to_string() })
    }

    /// POSTs `body`; the reply's status code.
    fn post(&self, path: &str, body: &Value) -> std::io::Result<u16> {
        use std::net::{TcpStream, ToSocketAddrs};
        let timeout = Duration::from_secs(5);
        let mut last = std::io::Error::other(format!("{} has no address", self.host));
        let mut stream = None;
        for addr in self.host.to_socket_addrs()? {
            match TcpStream::connect_timeout(&addr, timeout) {
                Ok(s) => { stream = Some(s); break; }
                Err(e) => last = e,
            }
        }
        let mut stream = stream.ok_or(last)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        let body = body.to_string();
        write!(stream, "POST {}{path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\n\
                        Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
               self.prefix, self.host, body.len())?;
        let mut status = String::new();
        BufReader::new(stream).read_line(&mut status)?;
        status.split_whitespace().nth(1).and_then(|c| c.parse().ok())
            .ok_or_else(|| std::io::Error::other(format!("aw-server's reply: {status:?}")))
    }

    fn ensure_bucket(&self, id: &str, kind: &str, host: &str) -> Result<(), String> {
        match self.post(&format!("/buckets/{id}"), &json!({"client": CLIENT, "type": kind, "hostname": host})) {
            Ok(200..=299 | 304) => Ok(()), // 304: it's there already
            Ok(code) => Err(format!("creating {id}: HTTP {code}")),
            Err(e) => Err(format!("creating {id}: {e}")),
        }
    }

    fn heartbeat(&self, id: &str, data: Value, pulsetime: u64) -> Result<(), String> {
        let micros = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_micros() as i64);
        let event = json!({"timestamp": timestamp(micros), "duration": 0, "data": data});
        match self.post(&format!("/buckets/{id}/heartbeat?pulsetime={pulsetime}"), &event) {
            Ok(200..=299) => Ok(()),
            Ok(code) => Err(format!("heartbeat to {id}: HTTP {code}")),
            Err(e) => Err(format!("heartbeat to {id}: {e}")),
        }
    }
}

// ── Sway's window tree ────────────────────────────────────────────────────

/// Sway's IPC: "i3-ipc", the payload's length and the message type (native
/// byte order), then the payload.
fn sway_tree(sock: &mut std::os::unix::net::UnixStream) -> std::io::Result<Value> {
    const GET_TREE: u32 = 4;
    let mut head = Vec::from(*b"i3-ipc");
    head.extend(0u32.to_ne_bytes());
    head.extend(GET_TREE.to_ne_bytes());
    sock.write_all(&head)?;
    let mut reply = [0u8; 14];
    sock.read_exact(&mut reply)?;
    if &reply[..6] != b"i3-ipc" {
        return Err(std::io::Error::other("not sway's IPC"));
    }
    let len = u32::from_ne_bytes(reply[6..10].try_into().unwrap()) as usize;
    let mut payload = vec![0u8; len];
    sock.read_exact(&mut payload)?;
    serde_json::from_slice(&payload).map_err(std::io::Error::other)
}

// ── Input idle (ext-idle-notify, through a swayidle of our own) ───────────

/// Runs a swayidle that only reports, and keeps `idle` up to date. When it
/// ends (sway gone?), so does the watcher, and systemd starts it again.
fn watch_idle(idle: Arc<AtomicBool>) -> std::io::Result<()> {
    let mut child = Command::new("swayidle")
        .args(["-w", "timeout", &IDLE_TIMEOUT.to_string(), "echo idle", "resume", "echo active"])
        .stdin(Stdio::null()).stdout(Stdio::piped()).spawn()?;
    let out = child.stdout.take().expect("piped");
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            idle.store(line.trim() == "idle", Ordering::Relaxed);
        }
        let _ = child.wait();
        eprintln!("aw-watcher: swayidle ended");
        std::process::exit(1);
    });
    Ok(())
}

// ── What's playing ────────────────────────────────────────────────────────

/// A command's output, or "" if it fails or takes over 3 seconds.
fn output_within(args: &[&str]) -> String {
    let Ok(mut child) = Command::new(args[0]).args(&args[1..])
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
        return String::new();
    };
    let mut out = child.stdout.take().expect("piped");
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out.read_to_string(&mut s);
        s
    });
    let end = Instant::now() + Duration::from_secs(3);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return reader.join().unwrap_or_default(),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return String::new();
            }
        }
    }
}

fn media_sources() -> Vec<Source> {
    let mut sources = pactl_sources(&output_within(&["pactl", "-f", "json", "list", "sink-inputs"]));
    let players = output_within(&["playerctl", "-a", "-f", "{{playerInstance}}\t{{status}}", "status"]);
    sources.extend(players.lines().filter_map(|line| {
        let (instance, status) = line.split_once('\t')?;
        if status == "Playing" { player_source(instance) } else { None }
    }));
    sources
}

/// The process and its parents, read from /proc.
fn ancestors(pid: i64) -> HashSet<i64> {
    let (mut seen, mut pid) = (HashSet::new(), pid);
    while pid > 1 && seen.insert(pid) {
        pid = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()
            .and_then(|s| ppid_of_stat(&s)).unwrap_or(0);
    }
    seen
}

fn hostname() -> String {
    let mut buf = [0u8; 256];
    // SAFETY: the buffer is writable for its whole length.
    let ok = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) } == 0;
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    if ok { String::from_utf8_lossy(&buf[..end]).into_owned() } else { "unknown".into() }
}

fn watch() -> Result<(), String> {
    let server = Server::from_env()?;
    let host = hostname();
    let (window, afk, media) = (format!("aw-watcher-window_{host}"), format!("aw-watcher-afk_{host}"),
                                format!("aw-watcher-sway-media_{host}"));
    server.ensure_bucket(&window, "currentwindow", &host)?;
    server.ensure_bucket(&afk, "afkstatus", &host)?;
    server.ensure_bucket(&media, "app.media.playing", &host)?;

    let path = std::env::var("SWAYSOCK").map_err(|_| "SWAYSOCK isn't set".to_string())?;
    let mut sway = std::os::unix::net::UnixStream::connect(&path).map_err(|e| format!("{path}: {e}"))?;
    let idle = Arc::new(AtomicBool::new(false));
    watch_idle(idle.clone()).map_err(|e| format!("swayidle: {e}"))?;
    let mut last_media: Option<Instant> = None;
    loop {
        let wins = windows(&sway_tree(&mut sway).map_err(|e| format!("sway: {e}"))?);
        // Focused time.
        if let Some(data) = window_data(&wins) {
            server.heartbeat(&window, data, WINDOW_POLL + 1)?;
        }
        // AFK (media in the focused window overrides input idle) and
        // background watching or listening.
        if last_media.is_none_or(|t| t.elapsed() >= Duration::from_secs(MEDIA_POLL)) {
            last_media = Some(Instant::now());
            let (on, unmatched) = playing(&wins, &media_sources(), &ancestors);
            let (status, playing_data) = decide(&wins, &on, &unmatched, idle.load(Ordering::Relaxed));
            server.heartbeat(&afk, json!({"status": status}), MEDIA_POLL + 1)?;
            if let Some(data) = playing_data {
                server.heartbeat(&media, data, MEDIA_POLL + 1)?;
            }
        }
        std::thread::sleep(Duration::from_secs(WINDOW_POLL));
    }
}

/// `desk aw-watcher`: runs until sway, swayidle or aw-server goes away
/// (then exits 1, for systemd to start it again).
pub fn run() -> i32 {
    match watch() {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("aw-watcher: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::path::Path;

    // tests/fixtures/aw: a made-up window tree, scenarios (what's playing,
    // idle or not, which window has focus) and what aw-watcher-sway.py
    // decided for each (recorded from it at commit e6ccaf8, with i3ipc
    // reading the tree and /proc replaced by parents.json).
    fn fixture(name: &str) -> Value {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/aw").join(name);
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }

    fn scenario_tree(sc: &Value) -> Value {
        fn walk(n: &mut Value, focus: Option<i64>, no_inhibit: bool) {
            if n.get("pid").is_some() {
                if let Some(f) = focus { n["focused"] = json!(n["id"].as_i64() == Some(f)); }
                if no_inhibit { n["inhibit_idle"] = json!(false); }
            }
            for key in ["nodes", "floating_nodes"] {
                if let Some(Value::Array(kids)) = n.get_mut(key) {
                    for k in kids { walk(k, focus, no_inhibit); }
                }
            }
        }
        let mut tree = fixture("tree.json");
        walk(&mut tree, sc["focus"].as_i64(), sc["no_inhibit"].as_bool().unwrap_or(false));
        tree
    }

    #[test]
    fn decides_as_the_python_watcher_did() {
        let parents: HashMap<i64, i64> = fixture("parents.json").as_object().unwrap().iter()
            .map(|(k, v)| (k.parse().unwrap(), v.as_i64().unwrap())).collect();
        let ancestors = |pid: i64| {
            let (mut seen, mut pid) = (HashSet::new(), pid);
            while pid > 1 && seen.insert(pid) {
                pid = parents.get(&pid).copied().unwrap_or(0);
            }
            seen
        };
        let scenarios = fixture("scenarios.json");
        let want = fixture("python-decisions.json");
        for (sc, want) in scenarios.as_array().unwrap().iter().zip(want.as_array().unwrap()) {
            let name = sc["name"].as_str().unwrap();
            let wins = windows(&scenario_tree(sc));
            let got: Vec<Value> = wins.iter().map(|w| json!([w.id, w.output])).collect();
            assert_eq!(Value::from(got), want["windows"], "{name}: windows");
            assert_eq!(window_data(&wins).unwrap_or(Value::Null), want["window"], "{name}: window");
            let sources: Vec<Source> = sc["sources"].as_array().unwrap().iter()
                .map(|s| (s[0].as_i64(), s[1].as_str().map(String::from))).collect();
            let (on, unmatched) = playing(&wins, &sources, &ancestors);
            let mut on_sorted: Vec<i64> = on.iter().copied().collect();
            on_sorted.sort();
            assert_eq!(json!(on_sorted), want["playing"], "{name}: playing");
            assert_eq!(json!(unmatched), want["unmatched"], "{name}: unmatched");
            let (afk, media) = decide(&wins, &on, &unmatched, sc["idle"].as_bool().unwrap());
            assert_eq!(afk, want["afk"], "{name}: afk");
            assert_eq!(media.unwrap_or(Value::Null), want["media"], "{name}: media");
        }
    }

    #[test]
    fn names_compare_without_case_or_punctuation() {
        assert_eq!(norm("Google Chrome"), "googlechrome");
        assert_eq!(norm("google-chrome"), "googlechrome");
        assert_eq!(norm(""), "");
    }

    #[test]
    fn app_names_as_activitywatch_expects() {
        assert_eq!(app_name(Some("google-chrome"), None), "Google-chrome");
        assert_eq!(app_name(Some("chromium-browser"), None), "Chromium-browser");
        assert_eq!(app_name(Some("kitty"), None), "kitty");
        assert_eq!(app_name(Some(""), Some("Spotify")), "Spotify");
        assert_eq!(app_name(None, None), "unknown");
    }

    #[test]
    fn spinner_frames_become_the_idle_glyph() {
        assert_eq!(title("◐ work ◑◒◓"), "✳ work ✳✳✳");
    }

    #[test]
    fn reads_the_parent_past_a_name_with_brackets() {
        assert_eq!(ppid_of_stat("123 (Web Content) S 456 123 123 0"), Some(456));
        assert_eq!(ppid_of_stat("9 (a) b (c)) R 77 9"), Some(77));
        assert_eq!(ppid_of_stat("garbage"), None);
    }

    #[test]
    fn playing_streams_from_pactl() {
        let json = r#"[
          {"corked": false, "properties": {"application.process.id": "202", "application.name": "Chromium"}},
          {"corked": true,  "properties": {"application.process.id": "300", "application.name": "Paused"}},
          {"corked": false, "properties": {"application.process.binary": "mpv"}},
          {"corked": false, "properties": {"application.process.id": "x1", "application.name": ""}}
        ]"#;
        assert_eq!(pactl_sources(json), vec![
            (Some(202), Some("Chromium".into())), (None, Some("mpv".into())), (None, None)]);
        assert_eq!(pactl_sources("not json"), vec![]);
    }

    #[test]
    fn players_as_sources() {
        assert_eq!(player_source("chromium.instance10926"), Some((Some(10926), Some("chromium".into()))));
        assert_eq!(player_source("spotify"), Some((None, Some("spotify".into()))));
        assert_eq!(player_source("playerctld"), None);
    }

    #[test]
    fn timestamps_in_utc_with_microseconds() {
        assert_eq!(timestamp(0), "1970-01-01T00:00:00.000000+00:00");
        // 2026-12-17 05:12:33.123456 UTC
        assert_eq!(timestamp(1_797_484_353_123_456), "2026-12-17T05:12:33.123456+00:00");
        assert_eq!(timestamp(951_782_400_000_001), "2000-02-29T00:00:00.000001+00:00");
    }
}
