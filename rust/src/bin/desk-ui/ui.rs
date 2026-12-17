//! What desk-ui's panels share: their process (one copy, kept running,
//! hidden, shown by a signal), the bar's colours, and the squeeze they
//! open with.

use desk::{panel, paths};
use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::fs::File;
use std::rc::Rc;

/// The bar's palette (waybar/colors/colors.dark.css), with fallbacks.
pub fn palette() -> Vec<(String, String)> {
    let mut colors: Vec<(String, String)> = [("fg", "#acb0d0"), ("bg", "rgba(8, 8, 11, 0.95)"),
        ("inactive", "#787c99"), ("red", "#f7768e"), ("green", "#41a6b5"), ("yellow", "#e0af68"),
        ("blue", "#7aa2f7")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    let file = paths::repo().join("waybar/colors/colors.dark.css");
    let re = regex::Regex::new(r"@define-color\s+([\w-]+)\s+([^;@]+);").unwrap();
    for c in re.captures_iter(&std::fs::read_to_string(file).unwrap_or_default()) {
        colors.retain(|(k, _)| k != &c[1]);
        colors.push((c[1].to_string(), c[2].trim().to_string()));
    }
    colors
}

/// `css` with each {name} replaced by its colour, then the squeeze.
pub fn stylesheet(css: &str, colors: &[(String, String)]) -> String {
    let mut css = css.to_string();
    for (name, value) in colors {
        css = css.replace(&format!("{{{name}}}"), value);
    }
    css + panel::POP_CSS
}

/// Plays the squeeze again as the panel shows, out of the bar's edge. GTK
/// starts a CSS animation when its class appears, so the class comes off
/// and goes back on the next turn of the main loop.
pub fn replay_pop(widget: &gtk::Box, at_bottom: bool) {
    widget.remove_css_class("pop");
    widget.remove_css_class(if at_bottom { "from-top" } else { "from-bottom" });
    widget.add_css_class(if at_bottom { "from-bottom" } else { "from-top" });
    let w = widget.clone();
    glib::idle_add_local_once(move || w.add_css_class("pop"));
}

/// Runs a panel's process, named `name` (its lock, pidfile and bar hold
/// owner: waybar-NAME.lock, waybar-NAME.pid). One copy only: if another
/// holds the lock it's running or starting, and whoever started this
/// signals that one, so this just exits. `build` makes the panel once GTK
/// is up; signal number `signals[i]` calls `on(panel, i)`, and one that
/// arrives while this is still starting (a click during start-up; their
/// default is to kill) is remembered and passed on once the panel exists,
/// as is `first`. SIGTERM quits.
pub fn serve<P: 'static>(name: &str, first: Option<usize>, signals: &[i32],
                         build: impl Fn(&gtk::Application) -> P + 'static,
                         on: impl Fn(&P, usize) + Clone + 'static) -> i32 {
    let Ok(lock) = File::create(paths::runtime().join(format!("waybar-{name}.lock"))) else { return 1 };
    if lock.try_lock().is_err() {
        return 0;
    }
    if std::env::var_os("GSK_RENDERER").is_none() {
        // Maps in a few ms and keeps it off the GPUs. SAFETY: nothing else
        // runs yet (no threads).
        unsafe { std::env::set_var("GSK_RENDERER", "cairo") };
    }

    let context = glib::MainContext::default();
    let _owner = context.acquire().expect("the main context");
    let made: Rc<RefCell<Option<P>>> = Rc::default();
    let pending: Rc<RefCell<Option<usize>>> = Rc::new(RefCell::new(first));
    for (i, &signal) in signals.iter().enumerate() {
        let (made, pending, on) = (made.clone(), pending.clone(), on.clone());
        glib_unix::unix_signal_add_local(signal, move || {
            match made.borrow().as_ref() {
                Some(p) => on(p, i),
                None => *pending.borrow_mut() = Some(i),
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
    let pidfile = paths::runtime().join(format!("waybar-{name}.pid"));
    let pid = std::process::id().to_string();
    let (file, me) = (pidfile.clone(), pid.clone());
    app.connect_activate(move |app| {
        std::mem::forget(app.hold()); // stay running while hidden
        *made.borrow_mut() = Some(build(app));
        let _ = std::fs::write(&file, &me); // now clicks can reach us
        if let Some(i) = pending.borrow_mut().take() {
            on(made.borrow().as_ref().unwrap(), i);
        }
    });
    app.run_with_args::<&str>(&[]);
    panel::hold_lifted(None, name);
    if std::fs::read_to_string(&pidfile).is_ok_and(|p| p == pid) {
        let _ = std::fs::remove_file(&pidfile);
    }
    drop(lock);
    0
}
