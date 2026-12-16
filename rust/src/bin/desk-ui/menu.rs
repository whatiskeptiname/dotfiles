//! Small menus for the bar's audio and brightness cells, opened by clicking:
//!   volume cell      (desk menu out)    a volume slider, and the sound outputs
//!   mic cell         (desk menu in)     a mic level slider, and the mics
//!   brightness cell  (desk menu light)  a brightness slider, and a button
//!                                       for the display settings window
//!
//! Picking a device makes it the default; WirePlumber moves whatever is
//! playing or recording over to it. The sliders apply as you drag, scroll
//! or use the arrow keys; brightness never goes below 1% (0% blanks the
//! OLED), and turning a muted device up unmutes it.
//!
//! It stays running, hidden, so a click shows it at once. SIGUSR1 toggles
//! the output menu, SIGUSR2 the mic menu, SIGWINCH the brightness slider
//! (desk menu sends them, and starts this if it isn't running). It's drawn
//! with GTK's cairo renderer, which maps in ~2 ms and keeps it off the GPUs.
//!
//! It's a transparent layer over the whole output, so a click anywhere
//! outside the menu (or Escape) hides it at once. It opens on the focused
//! output (sway's focus follows the mouse, so that's the one you clicked),
//! under the icon you clicked: sway reports where the pointer is to a new
//! surface only once it moves, so on opening the menu asks sway to re-check
//! what's under the (unmoved) pointer, which tells it. Until then it's all
//! but invisible; if no answer comes within 0.35 s it opens near the end of
//! the bar that holds these icons.

use desk::audio::{self, Direction};
use desk::{backlight, barconf, levels, panel, paths, run};
use gtk::prelude::*;
use gtk::{gdk, glib, pango};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Mutex;
use std::time::Duration;

const WIDTH: i32 = 320;
/// From the bar's end: about where the audio icons sit.
const SIDE_MARGIN: i32 = 120;
const OWNER: &str = "bar-menu";
const VOLUME_ICONS: [&str; 3] = ["\u{f057f}", "\u{f0580}", "\u{f057e}"]; // low, medium, high
const SPEAKER: &str = "\u{f057e}";
const SPEAKER_MUTED: &str = "\u{f075f}";
const MIC_MUTED: &str = "\u{f036d}";

/// Audio changes run off the GTK thread, one at a time, so a click never
/// waits on pactl and the menu never freezes (sharing loads ~8 modules).
static AUDIO: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Out,
    In,
    Light,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        match s {
            "out" => Some(Kind::Out),
            "in" => Some(Kind::In),
            "light" => Some(Kind::Light),
            _ => None,
        }
    }
    fn title(self) -> &'static str {
        match self { Kind::Out => "Sound output", Kind::In => "Microphone", Kind::Light => "Brightness" }
    }
    /// The bar cell it belongs to (its CSS id).
    fn cell(self) -> &'static str {
        match self { Kind::Out => "pulseaudio", Kind::In => "custom-mic", Kind::Light => "backlight" }
    }
    fn audio(self) -> Option<Direction> {
        match self { Kind::Out => Some(Direction::Out), Kind::In => Some(Direction::In), Kind::Light => None }
    }
}

const CSS: &str = "
window { background: transparent; }
.panel {
    background: rgba(22, 18, 38, 0.85);
    color: #ececf4;
    border-radius: 16px;
    border: 1px solid rgba(255, 255, 255, 0.10);
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.25);
    padding: 10px;
    font-family: 'Adwaita Sans', 'CaskaydiaCove Nerd Font Propo';
    font-weight: 600;
}
.title { font-size: 12px; color: {inactive}; margin: 0 6px 4px 6px; }
button {
    background: transparent;
    color: {fg};
    border: none;
    border-radius: 10px;
    padding: 6px 8px;
    box-shadow: none;
}
button:hover { background: rgba(255, 255, 255, 0.08); }
button.active { background: alpha({accent}, 0.22); }
.icon { font-size: 18px; min-width: 30px; }
switch { background: rgba(255, 255, 255, 0.12); border: none; }
switch:checked { background: {accent}; }
switch slider { background: {fg}; }
scale { min-width: 160px; }   /* stretches to fill; small enough that the menu stays WIDTH */
scale trough { min-height: 6px; border-radius: 3px; background: rgba(255, 255, 255, 0.12); }
scale highlight { border-radius: 3px; background: {accent}; }
scale slider { min-width: 16px; min-height: 16px; margin: -6px; border-radius: 8px;
               background: {fg}; box-shadow: none; border: none; }
.value { font-size: 12px; min-width: 40px; }
.name { font-size: 12px; }
.check { color: {accent}; }
.footer { font-size: 11px; color: {inactive}; }
separator { background: rgba(255, 255, 255, 0.08); margin: 4px 0; }
";

/// The stylesheet with the bar's palette (waybar/colors) and this boot's
/// accent (the colour for things you click) filled in.
fn stylesheet() -> String {
    let mut colors: Vec<(String, String)> = [("fg", "#acb0d0"), ("bg", "rgba(8, 8, 11, 0.95)"),
        ("inactive", "#787c99"), ("blue", "#7aa2f7")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    let file = paths::repo().join("waybar/colors/colors.dark.css");
    let re = regex::Regex::new(r"@define-color\s+([\w-]+)\s+([^;@]+);").unwrap();
    for c in re.captures_iter(&std::fs::read_to_string(file).unwrap_or_default()) {
        colors.retain(|(k, _)| k != &c[1]);
        colors.push((c[1].to_string(), c[2].trim().to_string()));
    }
    colors.push(("accent".into(), panel::theme().click));
    let mut css = CSS.to_string();
    for (name, value) in colors {
        css = css.replace(&format!("{{{name}}}"), &value);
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

/// The level row: icon, slider and "N%".
struct Level {
    scale: gtk::Scale,
    value: gtk::Label,
    glyph: gtk::Label,
    icon_for: Box<dyn Fn(u32) -> String>,
    apply: Box<dyn Fn(u32)>,
}

pub struct Menu {
    app: gtk::Application,
    /// A new window for each opening (see fresh_window).
    window: RefCell<gtk::ApplicationWindow>,
    panel: RefCell<gtk::Box>,
    provider: gtk::CssProvider,
    kind: Cell<Kind>,
    at_bottom: Cell<bool>,
    /// The pointer leaving means it went to another monitor, but only once
    /// it has been in: GTK also reports a leave when the layer appears while
    /// the pointer is elsewhere, which would close it at once.
    entered: Cell<bool>,
    /// Opened, waiting for the pointer's position.
    placing: Cell<bool>,
    /// Where the pointer was last seen on this layer.
    pointer_x: Cell<Option<f64>>,
    level: RefCell<Option<Level>>,
    /// The latest slider value not applied yet (applied at most every 30 ms).
    wanted: Cell<Option<u32>>,
    mute: RefCell<Option<(gtk::Switch, gtk::Label)>>,
    muted_now: Cell<bool>,
}

impl Menu {
    pub fn new(app: &gtk::Application) -> Rc<Menu> {
        let provider = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(&gdk::Display::default().expect("a display"),
                                                   &provider, gtk::STYLE_PROVIDER_PRIORITY_USER);
        let (window, panel) = (gtk::ApplicationWindow::new(app), gtk::Box::default());
        Rc::new(Menu {
            app: app.clone(),
            window: RefCell::new(window),
            panel: RefCell::new(panel),
            provider,
            kind: Cell::new(Kind::Out),
            at_bottom: Cell::new(false),
            entered: Cell::new(false),
            placing: Cell::new(false),
            pointer_x: Cell::new(None),
            level: RefCell::new(None),
            wanted: Cell::new(None),
            mute: RefCell::new(None),
            muted_now: Cell::new(false),
        })
    }

    fn win(&self) -> gtk::ApplicationWindow {
        self.window.borrow().clone()
    }

    fn panel(&self) -> gtk::Box {
        self.panel.borrow().clone()
    }

    /// A new window for this opening, in place of the last (hidden) one. A
    /// window hidden with the pointer over it keeps GTK believing the
    /// pointer is still in, so shown again it never hears the pointer come
    /// in (sway's answer to where the pointer is): every opening after the
    /// first then waited out the fallback and opened at the bar's end. A
    /// new surface starts clean, and costs a few ms.
    fn fresh_window(self: &Rc<Self>) {
        let window = gtk::ApplicationWindow::builder().application(&self.app).title("Audio").build();
        window.init_layer_shell();
        window.set_namespace(Some("bar-menu"));
        window.set_layer(Layer::Overlay);
        // Exclusive, so Escape works: sway takes an on-demand surface's focus
        // straight back. Only while shown; hidden, the surface is unmapped.
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            window.set_anchor(edge, true);
        }
        window.set_exclusive_zone(-1);
        let panel = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2)
            .css_classes(["panel"]).halign(gtk::Align::Start).build();
        panel.set_size_request(WIDTH, -1);
        window.set_child(Some(&panel));

        // Each handler acts on its own window only: a late event from an old
        // one mustn't close (or place) the new one.
        let keys = gtk::EventControllerKey::new();
        let w = window.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                if let Some(w) = w.upgrade() { w.set_visible(false); }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        window.add_controller(keys);

        let clicks = gtk::GestureClick::builder().button(0).build();
        let (w, p) = (window.downgrade(), panel.downgrade());
        clicks.connect_pressed(move |_, _, x, y| {
            let (Some(w), Some(p)) = (w.upgrade(), p.upgrade()) else { return };
            let inside = w.pick(x, y, gtk::PickFlags::DEFAULT)
                .is_some_and(|hit| hit == *p.upcast_ref::<gtk::Widget>() || hit.is_ancestor(&p));
            if !inside {
                w.set_visible(false);
            }
        });
        window.add_controller(clicks);

        let motion = gtk::EventControllerMotion::new();
        let (m, w) = (Rc::downgrade(self), window.downgrade());
        let current = move || -> Option<Rc<Menu>> {
            let (m, w) = (m.upgrade()?, w.upgrade()?);
            (m.win() == w).then_some(m)
        };
        let c = current.clone();
        motion.connect_enter(move |_, x, _| if let Some(m) = c() { m.on_enter(x) });
        let c = current.clone();
        motion.connect_motion(move |_, x, _| if let Some(m) = c() { m.pointer_x.set(Some(x)) });
        motion.connect_leave(move |_| {
            if let Some(m) = current() && m.entered.get() {
                m.win().set_visible(false);
            }
        });
        window.add_controller(motion);
        window.connect_unmap(|_| panel::hold_lifted(None, OWNER));

        let old = self.window.replace(window);
        *self.panel.borrow_mut() = panel;
        old.destroy();
    }

    pub fn toggle(self: &Rc<Self>, kind: Kind) {
        if self.win().is_visible() && kind == self.kind.get() {
            self.win().set_visible(false);
        } else {
            self.show(kind);
        }
    }

    pub fn show(self: &Rc<Self>, kind: Kind) {
        if !self.win().is_visible() {
            self.fresh_window();
        }
        self.kind.set(kind);
        let config = barconf::runtime(); // burn-in.sh may have moved the bar since
        self.provider.load_from_string(&stylesheet());

        let bar_height = config["height"].as_i64().unwrap_or(30) as i32;
        let at_bottom = config["position"] == "bottom";
        self.at_bottom.set(at_bottom);
        let p = &self.panel();
        p.set_valign(if at_bottom { gtk::Align::End } else { gtk::Align::Start });
        p.set_margin_top(if at_bottom { 0 } else { bar_height + 6 });
        p.set_margin_bottom(if at_bottom { bar_height + 6 } else { 0 });

        while let Some(child) = p.first_child() {
            p.remove(&child);
        }
        *self.mute.borrow_mut() = None;
        p.append(&gtk::Label::builder().label(kind.title()).xalign(0.0).css_classes(["title"]).build());
        match kind.audio() {
            None => self.build_brightness(),
            Some(d) => self.build_devices(d),
        }

        // Under the icon clicked (see the top). Already open (switching
        // menus), the pointer's position is known: place it now.
        panel::hold_lifted(Some(kind.cell()), OWNER);
        match self.pointer_x.get().filter(|_| self.win().is_visible()) {
            Some(x) => {
                self.place(Some(x), &config);
                replay_pop(p, at_bottom);
            }
            None => {
                self.place(None, &config);
                // A faint speck until placed (POP_CSS's .placing), so no
                // blurred area shows; not invisible: GTK gives a window whose
                // only content is at opacity 0 no pointer events at all.
                p.remove_css_class("pop");
                p.add_css_class("placing");
                p.set_opacity(0.01);
                self.placing.set(true);
                self.entered.set(false);
                self.pointer_x.set(None);
                self.win().present();
                // Asked again every 30 ms: until sway has the new surface in
                // place, there's nothing under the pointer to tell.
                let m = self.clone();
                glib::timeout_add_local(Duration::from_millis(30), move || {
                    if !m.placing.get() {
                        return glib::ControlFlow::Break;
                    }
                    run::background(&["swaymsg", "seat - cursor move 0 0"]);
                    glib::ControlFlow::Continue
                });
                let m = self.clone();
                glib::timeout_add_local_once(Duration::from_millis(350), move || m.stop_placing());
            }
        }
        if let Some(level) = self.level.borrow().as_ref() {
            level.scale.grab_focus(); // arrow keys adjust the level right away
        }
    }

    /// The level slider every menu has (lowest to 100).
    fn build_level(self: &Rc<Self>, level: u32, lowest: u32, icon_for: Box<dyn Fn(u32) -> String>, apply: Box<dyn Fn(u32)>) {
        let row = gtk::Box::builder().spacing(10).margin_start(6).margin_end(6).margin_top(4).margin_bottom(6).build();
        let glyph = gtk::Label::builder().label(icon_for(level)).css_classes(["icon"]).build();
        let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, f64::from(lowest), 100.0, 1.0);
        scale.set_value(f64::from(level.min(100)));
        scale.set_draw_value(false);
        scale.set_hexpand(true);
        let value = gtk::Label::builder().label(format!("{level}%")).xalign(1.0).css_classes(["value"]).build();
        row.append(&glyph);
        row.append(&scale);
        row.append(&value);
        self.panel().append(&row);
        self.wanted.set(None);
        let m = self.clone();
        scale.connect_value_changed(move |s| m.on_slide(s.value().round() as u32));
        *self.level.borrow_mut() = Some(Level { scale, value, glyph, icon_for, apply });
    }

    fn on_slide(self: &Rc<Self>, level: u32) {
        if let Some(l) = self.level.borrow().as_ref() {
            l.value.set_text(&format!("{level}%"));
        }
        if level > 0 && self.muted_now.get() {
            // Turning it up unmutes (on_mute).
            if let Some((switch, _)) = self.mute.borrow().as_ref() {
                switch.set_active(false);
            }
        }
        if let Some(l) = self.level.borrow().as_ref() {
            l.glyph.set_text(&(l.icon_for)(level));
        }
        // Dragging fires this per pixel: apply the latest value at most
        // every 30 ms, without waiting on pactl / brightnessctl.
        if self.wanted.replace(Some(level)).is_none() {
            let m = self.clone();
            glib::timeout_add_local_once(Duration::from_millis(30), move || {
                if let (Some(level), Some(l)) = (m.wanted.take(), m.level.borrow().as_ref()) {
                    (l.apply)(level);
                }
            });
        }
    }

    /// The brightness menu: its slider (never below 1%: 0% blanks the
    /// OLED), then Display settings. The sun is the one the bar's cell
    /// shows for the level.
    fn build_brightness(self: &Rc<Self>) {
        self.muted_now.set(false);
        let mut suns = levels::icons_of(barconf::runtime()["backlight"].get("format-icons"));
        if suns.is_empty() {
            suns.push("\u{f0599}".into());
        }
        self.build_level(backlight::get(), 1, Box::new(move |l| levels::level_icon(&suns, l)), Box::new(backlight::set));
        self.panel().append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let row = gtk::Box::builder().spacing(8).build();
        row.append(&gtk::Label::builder().label("\u{f0379}").css_classes(["icon"]).build());
        row.append(&gtk::Label::builder().label("Display settings").xalign(0.0).hexpand(true).css_classes(["name"]).build());
        let button = gtk::Button::builder().child(&row).build();
        let m = self.clone();
        button.connect_clicked(move |_| {
            m.win().set_visible(false);
            let displays = paths::repo().join("sway/scripts/displays.py");
            run::detached(&[&displays.to_string_lossy()]);
        });
        self.panel().append(&button);
    }

    /// The volume slider's icon: the speaker's waves (as on the bar's cell)
    /// or a mic; crossed out while muted.
    fn audio_icon(direction: Direction, muted: bool, level: u32) -> String {
        let waves: Vec<String> = VOLUME_ICONS.iter().map(|s| s.to_string()).collect();
        match (direction, muted) {
            (Direction::Out, true) => SPEAKER_MUTED.into(),
            (Direction::Out, false) => levels::level_icon(&waves, level),
            (Direction::In, true) => MIC_MUTED.into(),
            (Direction::In, false) => audio::MIC.into(),
        }
    }

    fn build_devices(self: &Rc<Self>, direction: Direction) {
        let list = audio::load(direction);
        self.muted_now.set(list.muted);
        let m = self.clone();
        self.build_level(list.level, 0,
                         Box::new(move |l| Menu::audio_icon(direction, m.muted_now.get(), l)),
                         Box::new(move |l| audio::set_volume(direction, l)));
        let p = &self.panel();
        p.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        if list.entries.is_empty() {
            p.append(&gtk::Label::builder().label("No devices").css_classes(["footer"]).build());
        }
        for entry in list.entries {
            let row = gtk::Box::builder().spacing(8).build();
            let glyph = gtk::Label::builder().xalign(0.5).css_classes(["icon"]).build();
            glyph.set_markup(&entry.icon);
            row.append(&glyph);
            row.append(&gtk::Label::builder().label(&entry.label).xalign(0.0).hexpand(true).css_classes(["name"])
                .ellipsize(pango::EllipsizeMode::End).max_width_chars(34).build());
            row.append(&gtk::Label::builder().label(if entry.active { "\u{f012c}" } else { "" }).css_classes(["check"]).build());
            let button = gtk::Button::builder().child(&row).build();
            if entry.active {
                button.add_css_class("active");
            }
            let m = self.clone();
            button.connect_clicked(move |_| {
                m.win().set_visible(false);
                let (device, port) = (entry.device.clone(), entry.port.clone());
                std::thread::spawn(move || {
                    let _one = AUDIO.lock();
                    audio::select(direction, &device, port.as_deref());
                });
            });
            p.append(&button);
        }
        p.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

        // Mute switch for the active device; the menu stays open.
        let row = switch_row();
        let icon = gtk::Label::builder().css_classes(["icon"]).build();
        row.append(&icon);
        row.append(&gtk::Label::builder().label("Mute").xalign(0.0).hexpand(true).css_classes(["name"]).build());
        let mute = gtk::Switch::builder().active(list.muted).valign(gtk::Align::Center).build();
        row.append(&mute);
        p.append(&row);
        Self::show_mute_icon(&icon, direction, list.muted);
        let m = self.clone();
        let mute_icon = icon.clone();
        mute.connect_active_notify(move |s| {
            let muted = s.is_active();
            audio::set_mute(direction, muted);
            Self::show_mute_icon(&mute_icon, direction, muted);
            m.muted_now.set(muted);
            if let Some(l) = m.level.borrow().as_ref() {
                l.glyph.set_text(&(l.icon_for)(l.scale.value().round() as u32));
            }
        });
        *self.mute.borrow_mut() = Some((mute, icon));

        if direction == Direction::In {
            // Turn sharing on or off (share-audio.sh); the list then shows
            // (or drops) the "Mic + computer audio" mic.
            let row = switch_row();
            row.append(&gtk::Label::builder().label(audio::SHARE).css_classes(["icon"]).build());
            row.append(&gtk::Label::builder().label("Share computer audio").xalign(0.0).hexpand(true).css_classes(["name"]).build());
            let share = gtk::Switch::builder().active(list.sharing).valign(gtk::Align::Center).build();
            let m = self.clone();
            share.connect_active_notify(move |s| {
                let on = s.is_active();
                let m = m.clone();
                glib::spawn_future_local(async move {
                    let _ = gtk::gio::spawn_blocking(move || {
                        let _one = AUDIO.lock();
                        audio::set_sharing(on);
                    }).await;
                    // Then list the new mic, if the menu is still open on it.
                    if m.win().is_visible() && m.kind.get() == Kind::In {
                        m.show(Kind::In);
                    }
                });
            });
            row.append(&share);
            p.append(&row);
        } else if list.sharing {
            // Which apps the call hears: each one's stream on share_sink or not.
            p.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            p.append(&gtk::Label::builder().label("Heard in calls").xalign(0.0).css_classes(["title"]).build());
            let streams = audio::load_streams();
            if streams.is_empty() {
                p.append(&gtk::Label::builder().label("Nothing playing").xalign(0.0).margin_start(8).css_classes(["footer"]).build());
            }
            for stream in streams {
                let row = switch_row();
                let icon = gtk::Label::builder().label(if stream.shared { audio::SHARE } else { SPEAKER })
                    .css_classes(["icon"]).build();
                row.append(&icon);
                row.append(&gtk::Label::builder().label(&stream.label).xalign(0.0).hexpand(true).css_classes(["name"])
                    .ellipsize(pango::EllipsizeMode::End).max_width_chars(30).build());
                let switch = gtk::Switch::builder().active(stream.shared).valign(gtk::Align::Center).build();
                switch.connect_active_notify(move |s| {
                    audio::share_stream(stream.index, s.is_active());
                    icon.set_text(if s.is_active() { audio::SHARE } else { SPEAKER });
                });
                row.append(&switch);
                p.append(&row);
            }
        }

        let settings = gtk::Button::builder().child(&gtk::Label::builder().label("\u{f0493}  Sound settings")
            .xalign(0.0).css_classes(["footer"]).build()).build();
        let m = self.clone();
        settings.connect_clicked(move |_| {
            let tab = if direction == Direction::Out { "--tab=3" } else { "--tab=4" };
            run::detached(&["pavucontrol", tab]);
            m.win().set_visible(false);
        });
        p.append(&settings);
    }

    fn show_mute_icon(icon: &gtk::Label, direction: Direction, muted: bool) {
        icon.set_text(match (direction, muted) {
            (Direction::Out, true) => SPEAKER_MUTED,
            (Direction::Out, false) => SPEAKER,
            (Direction::In, true) => MIC_MUTED,
            (Direction::In, false) => audio::MIC,
        });
    }

    /// Centres the menu under x or, with None, near the end of the bar that
    /// holds the audio icons (the fallback).
    fn place(&self, x: Option<f64>, config: &serde_json::Value) {
        let p = &self.panel();
        match x {
            None => {
                p.set_halign(if barconf::controls_on_right(config) { gtk::Align::End } else { gtk::Align::Start });
                p.set_margin_start(SIDE_MARGIN);
                p.set_margin_end(SIDE_MARGIN);
            }
            Some(x) => {
                p.set_halign(gtk::Align::Start);
                p.set_margin_start(panel::menu_start(x, WIDTH, self.win().width(), 10));
                p.set_margin_end(0);
            }
        }
    }

    fn on_enter(&self, x: f64) {
        self.entered.set(true);
        self.pointer_x.set(Some(x));
        if self.placing.get() {
            self.place(Some(x), &barconf::runtime());
            self.stop_placing();
        }
    }

    fn stop_placing(&self) {
        if self.placing.replace(false) {
            self.panel().remove_css_class("placing");
            self.panel().set_opacity(1.0);
            replay_pop(&self.panel(), self.at_bottom.get()); // in place: squeeze out
        }
    }
}

fn switch_row() -> gtk::Box {
    gtk::Box::builder().spacing(8).margin_start(8).margin_end(8).margin_top(2).margin_bottom(2).build()
}
