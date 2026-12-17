//! The pomodoro panel, opened by right-clicking the clock (custom/pomodoro):
//! the timer with start/pause, skip and reset, and the durations, which it
//! saves to ~/.config/waybar-pomodoro.conf. All timer logic stays in
//! pomodoro.sh; this only calls it (info, toggle, skip, stop), and what it
//! shows comes from desk::pomodoro.
//!
//! It stays running, hidden, so a right-click shows it at once: sway starts
//! it with --daemon, and `pomodoro.sh panel` sends SIGUSR1 to show or hide
//! it (or starts it, shown, if it isn't running).
//!
//! It hides on Escape or on any click outside it: the window is a
//! transparent layer covering the whole output (bar included), with the
//! panel drawn in it, so a click anywhere else lands on the window. (Focus
//! loss can't be used: sway hands an on-demand layer surface focus when it
//! maps and takes it straight back.) Each opening gets a new window: one
//! hidden with the pointer over it keeps GTK believing the pointer is in.

use crate::ui::{self, replay_pop};
use desk::pomodoro::{self, SETTINGS, SWITCHES};
use desk::{barconf, panel, paths, run};
use gtk::prelude::*;
use gtk::{gdk, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

const OWNER: &str = "pomodoro-panel";
const CELL: &str = "custom-pomodoro";
const WIDTH: i32 = 280;

const CSS: &str = "
window { background: transparent; }
.panel {
    background: rgba(22, 18, 38, 0.85);
    color: #ececf4;
    border-radius: 16px;
    border: 1px solid rgba(255, 255, 255, 0.10);
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.25);
    padding: 14px 18px;
    font-family: 'Adwaita Sans', 'CaskaydiaCove Nerd Font Propo';
    font-weight: 600;
}
.phase { font-size: 13px; color: {inactive}; }
.time { font-size: 40px; color: {accent}; }
.time.work { color: {red}; }
.time.break { color: {green}; }
.time.paused { color: {inactive}; }
.time.ready { color: {yellow}; }
.dots { font-size: 16px; letter-spacing: 4px; color: {accent}; }
button {
    background: rgba(255, 255, 255, 0.06);
    color: {fg};
    border: none;
    border-radius: 10px;
    padding: 4px 12px;
    box-shadow: none;
    font-weight: 700;
}
button:hover { background: rgba(255, 255, 255, 0.12); }
button.primary { background: {click}; color: #161226; }
.setting { font-size: 12px; }
.unit { font-size: 11px; color: {inactive}; }
.hint { font-size: 10px; color: {inactive}; }
spinbutton { background: rgba(255, 255, 255, 0.06); border: none; border-radius: 8px; color: {fg}; }
spinbutton button { padding: 0 6px; background: transparent; }
switch { background: rgba(255, 255, 255, 0.12); border: none; }
switch:checked { background: {click}; }
switch slider { background: {fg}; }
separator { background: rgba(255, 255, 255, 0.08); margin: 4px 0; }
";

/// The stylesheet: the bar's palette, the clock's colour for the timer (so
/// the panel matches the clock), the one for things you click for buttons
/// and switches.
fn stylesheet() -> String {
    let theme = panel::theme();
    let mut colors = ui::palette();
    colors.push(("accent".into(), theme.clock));
    colors.push(("click".into(), theme.click));
    ui::stylesheet(CSS, &colors)
}

fn script() -> String {
    paths::repo().join("waybar/scripts/pomodoro.sh").to_string_lossy().into_owned()
}

/// pomodoro.sh's output for `cmd`.
fn sh(cmd: &str) -> String {
    run::output(&[&script(), cmd])
}

fn conf_path() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"))
        .join("waybar-pomodoro.conf")
}

/// One opening's widgets.
struct Widgets {
    window: gtk::ApplicationWindow,
    panel: gtk::Box,
    phase: gtk::Label,
    time: gtk::Label,
    dots: gtk::Label,
    primary: gtk::Button,
    skip: gtk::Button,
    reset: gtk::Button,
    spins: Vec<(&'static str, gtk::SpinButton)>,
    switches: Vec<(&'static str, gtk::Switch)>,
}

pub struct Pomodoro {
    app: gtk::Application,
    provider: gtk::CssProvider,
    shown: RefCell<Option<Widgets>>,
    ticker: RefCell<Option<glib::SourceId>>,
    /// Filling the settings in from pomodoro.sh: not a change to save.
    loading: Cell<bool>,
    /// The pointer leaving means it went to another monitor, but only once
    /// it has been in: GTK also reports a leave when the layer appears while
    /// the pointer is elsewhere, which would close it at once.
    entered: Cell<bool>,
}

impl Pomodoro {
    pub fn new(app: &gtk::Application) -> Rc<Pomodoro> {
        let provider = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(&gdk::Display::default().expect("a display"),
                                                   &provider, gtk::STYLE_PROVIDER_PRIORITY_USER);
        Rc::new(Pomodoro {
            app: app.clone(), provider,
            shown: RefCell::new(None), ticker: RefCell::new(None),
            loading: Cell::new(false), entered: Cell::new(false),
        })
    }

    fn visible(&self) -> bool {
        self.shown.borrow().as_ref().is_some_and(|w| w.window.is_visible())
    }

    pub fn toggle(self: &Rc<Self>) {
        if self.visible() {
            self.hide();
        } else {
            self.show();
        }
    }

    pub fn show(self: &Rc<Self>) {
        // burn-in.sh may have moved the bar and changed the colours since.
        self.provider.load_from_string(&stylesheet());
        let config = barconf::runtime();
        let bar_height = config["height"].as_i64().unwrap_or(30) as i32;
        let at_bottom = config["position"] == "bottom";

        let w = self.build();
        let p = &w.panel;
        p.set_valign(if at_bottom { gtk::Align::End } else { gtk::Align::Start });
        p.set_margin_top(if at_bottom { 0 } else { bar_height + 6 });
        p.set_margin_bottom(if at_bottom { bar_height + 6 } else { 0 });
        let (window, panel) = (w.window.clone(), w.panel.clone());
        if let Some(old) = self.shown.replace(Some(w)) {
            old.window.destroy();
        }

        let info = self.refresh();
        self.loading.set(true);
        if let Some(w) = self.shown.borrow().as_ref() {
            for (key, spin) in &w.spins {
                if let Some(v) = info[*key].as_f64() {
                    spin.set_value(v);
                }
            }
            for (key, sw) in &w.switches {
                sw.set_active(info[*key].as_i64().unwrap_or(0) != 0);
            }
        }
        self.loading.set(false);
        // The countdown ticks only while it's shown.
        if self.ticker.borrow().is_none() {
            let me = Rc::downgrade(self);
            *self.ticker.borrow_mut() = Some(glib::timeout_add_local(Duration::from_secs(1), move || {
                if let Some(m) = me.upgrade() {
                    m.refresh();
                }
                glib::ControlFlow::Continue
            }));
        }
        self.entered.set(false);
        window.present();
        replay_pop(&panel, at_bottom);
    }

    pub fn hide(&self) {
        if let Some(w) = self.shown.borrow().as_ref() {
            for (_, spin) in &w.spins {
                spin.update(); // commit a half-typed value
            }
        }
        if let Some(id) = self.ticker.borrow_mut().take() {
            id.remove();
        }
        if let Some(w) = self.shown.borrow().as_ref() {
            w.window.set_visible(false);
        }
    }

    /// Shows the timer's state; returns it (Null if pomodoro.sh failed).
    fn refresh(&self) -> Value {
        let Ok(info) = serde_json::from_str::<Value>(&sh("info")) else { return Value::Null };
        let v = pomodoro::view(&info);
        if let Some(w) = self.shown.borrow().as_ref() {
            w.time.set_text(&v.time);
            w.phase.set_text(&v.phase);
            let mut classes = vec!["time"];
            classes.extend(v.kind);
            w.time.set_css_classes(&classes);
            w.dots.set_text(&v.dots);
            w.primary.set_label(v.primary);
            w.skip.set_sensitive(v.controls);
            w.reset.set_sensitive(v.controls);
        }
        info
    }

    fn act(&self, cmd: &str) {
        sh(cmd);
        self.refresh();
    }

    fn save(&self) {
        if self.loading.get() {
            return;
        }
        let text = {
            let shown = self.shown.borrow();
            let Some(w) = shown.as_ref() else { return };
            let durations: Vec<(&str, i64)> = w.spins.iter().map(|(k, s)| (*k, s.value() as i64)).collect();
            let switches: Vec<(&str, bool)> = w.switches.iter().map(|(k, s)| (*k, s.is_active())).collect();
            pomodoro::conf_text(&durations, &switches)
        };
        let conf = conf_path();
        let tmp = conf.with_extension("tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &conf);
        }
        self.refresh(); // the idle countdown shows the new work length
        run::background(&["pkill", "-RTMIN+9", "-x", "waybar"]);
    }

    /// A new window with the panel in it, its handlers acting on this one
    /// only (a late event from an old one mustn't close the new one).
    fn build(self: &Rc<Self>) -> Widgets {
        let window = gtk::ApplicationWindow::builder().application(&self.app).title("Pomodoro").build();
        window.init_layer_shell();
        window.set_namespace(Some(OWNER));
        window.set_layer(Layer::Overlay);
        // Exclusive, so Escape and typing in the fields work: sway takes an
        // on-demand surface's focus straight back.
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        // The whole output, bar included (-1 ignores its exclusive zone), so
        // every click outside the panel reaches us. The panel sits centred
        // just past the bar, whichever edge burn-in.sh put it on.
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            window.set_anchor(edge, true);
        }
        window.set_exclusive_zone(-1);

        let panel = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6)
            .css_classes(["panel"]).halign(gtk::Align::Center).build();
        panel.set_size_request(WIDTH, -1);
        window.set_child(Some(&panel));

        let phase = gtk::Label::builder().css_classes(["phase"]).build();
        let time = gtk::Label::builder().css_classes(["time"]).build();
        let dots = gtk::Label::builder().css_classes(["dots"]).build();
        for l in [&phase, &time, &dots] {
            panel.append(l);
        }

        let buttons = gtk::Box::builder().spacing(6).halign(gtk::Align::Center).margin_top(4).build();
        let primary = gtk::Button::builder().css_classes(["primary"]).build();
        let skip = gtk::Button::builder().label(pomodoro::SKIP).tooltip_text("End this phase now").build();
        let reset = gtk::Button::builder().label(pomodoro::RESET).tooltip_text("Stop and go back to the clock").build();
        for (button, cmd) in [(&primary, "toggle"), (&skip, "skip"), (&reset, "stop")] {
            let me = Rc::downgrade(self);
            button.connect_clicked(move |_| if let Some(m) = me.upgrade() { m.act(cmd) });
            buttons.append(button);
        }
        panel.append(&buttons);
        panel.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

        let grid = gtk::Grid::builder().column_spacing(8).row_spacing(6).build();
        let mut spins = Vec::new();
        for (row, s) in SETTINGS.iter().enumerate() {
            let row = row as i32;
            grid.attach(&gtk::Label::builder().label(s.label).xalign(0.0).hexpand(true).css_classes(["setting"]).build(), 0, row, 1, 1);
            let spin = gtk::SpinButton::with_range(s.min, s.max, 1.0);
            let me = Rc::downgrade(self);
            spin.connect_value_changed(move |_| if let Some(m) = me.upgrade() { m.save() });
            grid.attach(&spin, 1, row, 1, 1);
            grid.attach(&gtk::Label::builder().label(s.unit).xalign(0.0).css_classes(["unit"]).build(), 2, row, 1, 1);
            spins.push((s.key, spin));
        }
        let mut switches = Vec::new();
        for (i, (key, label)) in SWITCHES.iter().enumerate() {
            let row = (SETTINGS.len() + i) as i32;
            grid.attach(&gtk::Label::builder().label(*label).xalign(0.0).css_classes(["setting"]).build(), 0, row, 2, 1);
            let sw = gtk::Switch::builder().halign(gtk::Align::End).valign(gtk::Align::Center).build();
            let me = Rc::downgrade(self);
            sw.connect_active_notify(move |_| if let Some(m) = me.upgrade() { m.save() });
            grid.attach(&sw, 2, row, 1, 1);
            switches.push((*key, sw));
        }
        panel.append(&grid);
        panel.append(&gtk::Label::builder().label("New durations apply from the next phase")
            .css_classes(["hint"]).margin_top(2).build());

        // This window's own: the Pomodoro, if it still shows this window.
        let me = Rc::downgrade(self);
        let win = window.downgrade();
        let current = move || -> Option<Rc<Pomodoro>> {
            let (m, w) = (me.upgrade()?, win.upgrade()?);
            let mine = m.shown.borrow().as_ref().is_some_and(|s| s.window == w);
            mine.then_some(m)
        };

        let keys = gtk::EventControllerKey::new();
        let c = current.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                if let Some(m) = c() { m.hide(); }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        window.add_controller(keys);

        let clicks = gtk::GestureClick::builder().button(0).build(); // any button
        let (c, w, p) = (current.clone(), window.downgrade(), panel.downgrade());
        clicks.connect_pressed(move |_, _, x, y| {
            let (Some(w), Some(p)) = (w.upgrade(), p.upgrade()) else { return };
            let inside = w.pick(x, y, gtk::PickFlags::DEFAULT)
                .is_some_and(|hit| hit == *p.upcast_ref::<gtk::Widget>() || hit.is_ancestor(&p));
            if !inside && let Some(m) = c() {
                m.hide();
            }
        });
        window.add_controller(clicks);

        let motion = gtk::EventControllerMotion::new();
        let c = current.clone();
        motion.connect_enter(move |_, _, _| if let Some(m) = c() { m.entered.set(true) });
        let c = current.clone();
        motion.connect_leave(move |_| {
            if let Some(m) = c() && m.entered.get() {
                m.hide();
            }
        });
        window.add_controller(motion);
        let c = current.clone();
        window.connect_close_request(move |_| {
            if let Some(m) = c() { m.hide(); }
            glib::Propagation::Stop
        });
        // Keep the clock lifted while this is open (desk::panel::hold_lifted).
        window.connect_map(|_| panel::hold_lifted(Some(CELL), OWNER));
        window.connect_unmap(|_| panel::hold_lifted(None, OWNER));

        Widgets { window, panel, phase, time, dots, primary, skip, reset, spins, switches }
    }
}
