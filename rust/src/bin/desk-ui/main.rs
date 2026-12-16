//! desk-ui: the desktop's GTK windows. Kept apart from desk so the bar's
//! cells don't load GTK.
//!   desk-ui menu [--daemon|out|in|light]   the bar's audio and brightness menus

mod menu;

use desk::{panel, paths};
use gtk::glib;
use gtk::prelude::*;
use menu::{Kind, Menu};
use std::cell::{Cell, RefCell};
use std::fs::File;
use std::rc::Rc;

const SIGNALS: [(Kind, i32); 3] = [(Kind::Out, libc::SIGUSR1), (Kind::In, libc::SIGUSR2), (Kind::Light, libc::SIGWINCH)];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("menu") => menu_main(args.get(1).map_or("--daemon", String::as_str)),
        _ => {
            eprintln!("usage: desk-ui menu [--daemon|out|in|light]");
            2
        }
    };
    std::process::exit(code);
}

/// The menu's process: one copy only, kept running, hidden, so a click
/// shows it at once (desk menu sends the signals).
fn menu_main(arg: &str) -> i32 {
    let first = Kind::parse(arg);
    if first.is_none() && arg != "--daemon" {
        eprintln!("usage: desk-ui menu [--daemon|out|in|light]");
        return 2;
    }
    // One copy only. If another holds the lock it's running or starting:
    // desk menu signals it, so nothing to do here.
    let Ok(lock) = File::create(paths::runtime().join("waybar-bar-menu.lock")) else { return 1 };
    if lock.try_lock().is_err() {
        return 0;
    }
    if std::env::var_os("GSK_RENDERER").is_none() {
        // SAFETY: nothing else runs yet (no threads).
        unsafe { std::env::set_var("GSK_RENDERER", "cairo") };
    }

    // The signal handlers come first: a click while this starts (SIGUSR1's
    // default is to kill) is remembered and shown once the window exists.
    let context = glib::MainContext::default();
    let _owner = context.acquire().expect("the main context");
    let menu: Rc<RefCell<Option<Rc<Menu>>>> = Rc::default();
    let pending: Rc<Cell<Option<Kind>>> = Rc::new(Cell::new(first));
    for (kind, signal) in SIGNALS {
        let (menu, pending) = (menu.clone(), pending.clone());
        glib_unix::unix_signal_add_local(signal, move || {
            match menu.borrow().as_ref() {
                Some(m) => m.toggle(kind),
                None => pending.set(Some(kind)),
            }
            glib::ControlFlow::Continue
        });
    }

    let app = gtk::Application::builder().build();
    let a = app.clone();
    glib_unix::unix_signal_add_local(libc::SIGTERM, move || {
        a.quit();
        glib::ControlFlow::Break
    });
    let pidfile = paths::runtime().join("waybar-bar-menu.pid");
    let pid = std::process::id().to_string();
    let (m, p, file, me) = (menu.clone(), pending.clone(), pidfile.clone(), pid.clone());
    app.connect_activate(move |app| {
        std::mem::forget(app.hold()); // stay running while hidden
        let made = Menu::new(app);
        *m.borrow_mut() = Some(made.clone());
        let _ = std::fs::write(&file, &me); // now clicks can reach us
        if let Some(kind) = p.take() {
            made.show(kind);
        }
    });
    app.run_with_args::<&str>(&[]);
    panel::hold_lifted(None, "bar-menu");
    if std::fs::read_to_string(&pidfile).is_ok_and(|p| p == pid) {
        let _ = std::fs::remove_file(&pidfile);
    }
    drop(lock);
    0
}
