//! Waiting for a file to change or a time to pass, whichever is first: how
//! a cell that keeps running shows a click at once without polling.

use std::ffi::{CString, OsStr, OsString};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::time::{Duration, Instant};

/// Watches one file, by its folder: it may not exist yet, or be replaced
/// (written to a temporary name and renamed).
pub struct FileWatch {
    fd: Option<OwnedFd>,
    name: OsString,
}

impl FileWatch {
    pub fn new(path: &Path) -> FileWatch {
        let name = path.file_name().unwrap_or_default().to_owned();
        let dir = path.parent().and_then(|d| CString::new(d.as_os_str().as_bytes()).ok());
        // SAFETY: plain syscalls; the descriptor is owned from here on.
        let fd = unsafe {
            let raw = libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK);
            (raw >= 0).then(|| OwnedFd::from_raw_fd(raw))
        };
        let fd = fd.filter(|fd| dir.is_some_and(|d| unsafe {
            libc::inotify_add_watch(fd.as_raw_fd(), d.as_ptr(), libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO) >= 0
        }));
        FileWatch { fd, name }
    }

    /// Waits until the file changes (true) or `timeout` passes (false).
    /// Exits when the bar has gone (see `cell::gone`): nobody's reading.
    pub fn wait(&self, timeout: Duration) -> bool {
        let end = Instant::now() + timeout;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            // Rounded up, so it never wakes just before the time.
            let ms = left.as_micros().div_ceil(1000).min(i32::MAX as u128) as i32;
            let mut fds = [
                // A negative descriptor is skipped: then this only sleeps.
                libc::pollfd { fd: self.fd.as_ref().map_or(-1, |f| f.as_raw_fd()), events: libc::POLLIN, revents: 0 },
                libc::pollfd { fd: libc::STDOUT_FILENO, events: 0, revents: 0 },
            ];
            // SAFETY: fds is a valid array of two.
            unsafe { libc::poll(fds.as_mut_ptr(), 2, ms) };
            if fds[1].revents & libc::POLLERR != 0 {
                std::process::exit(0);
            }
            if fds[0].revents & libc::POLLIN != 0 && self.changed() {
                return true;
            }
        }
    }

    /// Reads the waiting events: whether one is about our file.
    fn changed(&self) -> bool {
        let Some(fd) = &self.fd else { return false };
        let mut buf = [0u8; 4096];
        let mut ours = false;
        loop {
            // SAFETY: buf is writable for its length.
            let n = unsafe { libc::read(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                return ours;
            }
            ours |= names(&buf[..n as usize]).contains(&self.name);
        }
    }
}

/// The file names in a read of inotify events (each: wd, mask, cookie and
/// the name's length, 4 bytes each, then the name padded with zeros).
fn names(mut buf: &[u8]) -> Vec<OsString> {
    let mut out = Vec::new();
    while buf.len() >= 16 {
        let len = u32::from_ne_bytes([buf[12], buf[13], buf[14], buf[15]]) as usize;
        let Some(name) = buf.get(16..16 + len) else { break };
        let end = name.iter().position(|&b| b == 0).unwrap_or(len);
        out.push(OsStr::from_bytes(&name[..end]).to_owned());
        buf = &buf[16 + len..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wakes_for_its_file_only() {
        let dir = std::env::temp_dir().join(format!("desk-watch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let w = FileWatch::new(&dir.join("state"));
        let short = Duration::from_millis(60);
        assert!(!w.wait(short));
        std::fs::write(dir.join("other"), "x").unwrap();
        let t = Instant::now();
        assert!(!w.wait(short));
        assert!(t.elapsed() >= short, "another file ended the wait");
        std::fs::write(dir.join("state"), "x").unwrap();
        assert!(w.wait(short));
        assert!(!w.wait(short), "one change woke it twice");
        std::fs::rename(dir.join("other"), dir.join("state")).unwrap();
        assert!(w.wait(short));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sleeps_when_there_is_nothing_to_watch() {
        let t = Instant::now();
        assert!(!FileWatch::new(Path::new("/nonexistent/dir/state")).wait(Duration::from_millis(30)));
        assert!(t.elapsed() >= Duration::from_millis(30));
    }
}
