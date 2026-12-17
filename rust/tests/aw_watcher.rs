//! `desk aw-watcher`, run for real against stand-ins: an aw-server that
//! records what it's sent, a sway socket serving tests/fixtures/aw/tree.json,
//! and swayidle, pactl and playerctl scripts. No real sway, ActivityWatch or
//! audio is touched.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
struct Request {
    path: String,
    body: Value,
}

/// A scratch directory of its own for each test.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("aw-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    dir
}

fn script(dir: &Path, name: &str, body: &str) {
    let path = dir.join("bin").join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// An aw-server stand-in: records each request and answers 200, but 304
/// to creating the window bucket: it's there from an earlier run, as it is
/// whenever the watcher restarts.
fn aw_server() -> (String, Arc<Mutex<Vec<Request>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/api/0", listener.local_addr().unwrap());
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = log.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
            let mut length = 0;
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = v.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let exists = path.contains("/aw-watcher-window_") && !path.contains("heartbeat");
            let status = if exists { "304 Not Modified" } else { "200 OK" };
            seen.lock().unwrap().push(Request { path, body: serde_json::from_slice(&body).unwrap_or(Value::Null) });
            let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}");
        }
    });
    (url, log)
}

/// A sway stand-in: answers every GET_TREE with `tree`.
fn sway(dir: &Path, tree: Value) -> PathBuf {
    let sock = dir.join("sway.sock");
    let listener = UnixListener::bind(&sock).unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let payload = tree.to_string();
            loop {
                let mut head = [0u8; 14];
                if stream.read_exact(&mut head).is_err() {
                    break;
                }
                assert_eq!(&head[..6], b"i3-ipc");
                let len = u32::from_ne_bytes(head[6..10].try_into().unwrap()) as usize;
                assert_eq!(u32::from_ne_bytes(head[10..14].try_into().unwrap()), 4, "only GET_TREE is asked");
                let mut skip = vec![0; len];
                stream.read_exact(&mut skip).unwrap();
                let mut reply = Vec::from(*b"i3-ipc");
                reply.extend((payload.len() as u32).to_ne_bytes());
                reply.extend(4u32.to_ne_bytes());
                reply.extend(payload.as_bytes());
                if stream.write_all(&reply).is_err() {
                    break;
                }
            }
        }
    });
    sock
}

fn fixture_tree() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/aw/tree.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

/// Sets the pid of window `id` in the tree.
fn set_pid(node: &mut Value, id: i64, pid: i64) {
    if node["id"].as_i64() == Some(id) {
        node["pid"] = json!(pid);
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(Value::Array(kids)) = node.get_mut(key) {
            for k in kids {
                set_pid(k, id, pid);
            }
        }
    }
}

fn watcher(dir: &Path, url: &str, sock: &Path) -> Child {
    let path = format!("{}:{}", dir.join("bin").display(), std::env::var("PATH").unwrap());
    Command::new(env!("CARGO_BIN_EXE_desk")).arg("aw-watcher")
        .env("PATH", path).env("AW_URL", url).env("SWAYSOCK", sock)
        .stdout(Stdio::null()).stderr(Stdio::piped()).spawn().unwrap()
}

/// Waits up to `secs` for the watcher to end on its own: its exit code and
/// what it said.
fn ends_within(mut child: Child, secs: u64) -> Option<(i32, String)> {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if let Some(status) = child.try_wait().unwrap() {
            let mut err = String::new();
            child.stderr.take().unwrap().read_to_string(&mut err).unwrap();
            return Some((status.code().unwrap_or(-1), err));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

fn hostname() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap().trim().to_string()
}

/// swayidle says "idle" at once and stays until the watcher ends.
const SWAYIDLE: &str = r#"echo "$*" > "$(dirname "$0")/../swayidle-args"; echo idle
while kill -0 $PPID 2>/dev/null; do sleep 0.2; done"#;

#[test]
fn feeds_the_three_buckets() {
    let dir = scratch("feeds");
    // The browser window is this test's process; what plays is a child of
    // it, so it's found through /proc, not by name (by name it would be the
    // Chromium window, 16).
    let mut tree = fixture_tree();
    set_pid(&mut tree, 11, std::process::id() as i64);
    let mut player = Command::new("sleep").arg("30").spawn().unwrap();
    let streams = json!([
        {"corked": false, "properties": {"application.process.id": player.id().to_string(), "application.name": "Chromium"}},
        {"corked": true, "properties": {"application.name": "Paused"}},
        {"corked": false, "properties": {"application.name": "Rhythmbox"}},
    ]);
    std::fs::write(dir.join("streams.json"), streams.to_string()).unwrap();
    script(&dir, "swayidle", SWAYIDLE);
    script(&dir, "pactl", r#"[ "$*" = "-f json list sink-inputs" ] && cat "$(dirname "$0")/../streams.json""#);
    script(&dir, "playerctl", "printf 'playerctld\\tPlaying\\nspotify\\tPaused\\n'");
    let (url, log) = aw_server();
    let sock = sway(&dir, tree);

    let started = std::time::SystemTime::now();
    let child = watcher(&dir, &url, &sock);
    let ended = ends_within(child, 6);
    let _ = player.kill();
    let _ = player.wait();
    assert_eq!(ended, None, "the watcher stopped by itself");
    let log = log.lock().unwrap().clone();

    let host = hostname();
    let bucket = |name: &str| format!("/api/0/buckets/{name}_{host}");
    for (i, (name, kind)) in [("aw-watcher-window", "currentwindow"), ("aw-watcher-afk", "afkstatus"),
                              ("aw-watcher-sway-media", "app.media.playing")].iter().enumerate() {
        assert_eq!(log[i].path, bucket(name));
        assert_eq!(log[i].body, json!({"client": "aw-watcher-sway", "type": kind, "hostname": host}));
    }
    let beats = |name: &str, pulse: u32| -> Vec<Value> {
        let path = format!("{}/heartbeat?pulsetime={pulse}", bucket(name));
        log.iter().filter(|r| r.path == path).map(|r| r.body.clone()).collect()
    };
    let window = beats("aw-watcher-window", 2);
    let afk = beats("aw-watcher-afk", 6);
    let media = beats("aw-watcher-sway-media", 6);
    assert_eq!(log.len(), 3 + window.len() + afk.len() + media.len(), "something else was sent: {log:#?}");

    // Every second: the focused window, its spinner frames collapsed.
    assert!((5..=7).contains(&window.len()), "{} window heartbeats in 6 s", window.len());
    for b in &window {
        assert_eq!(b["data"], json!({"app": "kitty", "title": "~/src ✳ claude ✳"}));
        assert_eq!(b["duration"], json!(0));
    }
    // Every 5 seconds: afk (idle, and the focused window plays nothing) and
    // the background video, the visible window of the stream's process.
    assert_eq!(afk.len(), 2);
    assert_eq!(afk[1]["data"], json!({"status": "afk"}));
    assert_eq!(media.len(), 2);
    for b in &media {
        assert_eq!(b["data"], json!({"app": "Google-chrome", "title": "Video - Chrome", "output": "eDP-1", "visible": true}));
    }
    // Timestamps: UTC, microseconds, within the run.
    let first = window[0]["timestamp"].as_str().unwrap();
    assert_eq!(first.len(), 32, "{first}");
    assert!(first.ends_with("+00:00"), "{first}");
    let secs = |t: &str| -> u64 { // seconds since midnight UTC, enough to compare
        t[11..13].parse::<u64>().unwrap() * 3600 + t[14..16].parse::<u64>().unwrap() * 60 + t[17..19].parse::<u64>().unwrap()
    };
    let now = started.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 86_400;
    assert!(secs(first).abs_diff(now) <= 2, "{first} is not now");

    let args = std::fs::read_to_string(dir.join("swayidle-args")).unwrap();
    assert_eq!(args.trim(), "-w timeout 180 echo idle resume echo active");
}

#[test]
fn ends_when_aw_server_is_not_there() {
    let dir = scratch("no-server");
    script(&dir, "swayidle", SWAYIDLE);
    let sock = sway(&dir, fixture_tree());
    // A port nothing listens on.
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let child = watcher(&dir, &format!("http://127.0.0.1:{port}/api/0"), &sock);
    let (code, err) = ends_within(child, 5).expect("still running without aw-server");
    assert_eq!(code, 1);
    assert!(err.contains("creating aw-watcher-window_"), "{err}");
}

#[test]
fn ends_when_swayidle_does() {
    let dir = scratch("no-idle");
    script(&dir, "swayidle", "exit 0");
    script(&dir, "pactl", "true");
    script(&dir, "playerctl", "true");
    let (url, _log) = aw_server();
    let sock = sway(&dir, fixture_tree());
    let (code, err) = ends_within(watcher(&dir, &url, &sock), 5).expect("still running without swayidle");
    assert_eq!(code, 1);
    assert!(err.contains("swayidle ended"), "{err}");
}

#[test]
fn ends_when_sway_does() {
    let dir = scratch("no-sway");
    script(&dir, "swayidle", SWAYIDLE);
    let (url, _log) = aw_server();
    let child = watcher(&dir, &url, &dir.join("no-such.sock"));
    let (code, err) = ends_within(child, 5).expect("still running without sway");
    assert_eq!(code, 1);
    assert!(err.contains("no-such.sock"), "{err}");
}
