//! Display settings for sway, laid out like Windows' Settings > Display
//! (desk-ui displays: $mod+Shift+p, the brightness menu, or the
//! notification when a screen is plugged in; while it's open, it closes).
//!
//! The window shows the connected screens as boxes in their real
//! arrangement. Drag one to move it; on release it snaps against the others,
//! edges touching. Click one to pick it, then set its resolution, refresh
//! rate, scale, orientation and (where the screen has them) adaptive sync
//! and HDR, or turn it off. "Multiple displays" switches between extending
//! across every screen, duplicating screen 1 on the others (with wl-mirror)
//! and showing only on one. Every change applies at once and asks "Keep
//! these display settings?": unless kept within 7 s it goes back, as it does
//! if the window closes first. More changes meanwhile restart the 7 s, and
//! going back undoes them all, to the settings last kept. What's decided
//! (and remembered) is in desk::displays; the watcher that applies it as
//! screens come and go is `desk displays --watch`.

use crate::ui;
use desk::displays::{self as d, Change, Screen, View};
use desk::{panel, sway};
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use gtk4_layer_shell::{Layer, LayerShell};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

const CSS: &str = "
window.displays { background: rgba(22, 18, 38, 0.92); color: #ececf4; }
.displays * { font-family: 'Adwaita Sans', 'CaskaydiaCove Nerd Font Propo'; }
.heading { font-size: 20px; font-weight: 700; }
.hint { font-size: 12px; color: {inactive}; }
.section { font-size: 14px; font-weight: 700; margin-top: 6px; }
.row-label { font-size: 13px; }
.arrange { background: rgba(255, 255, 255, 0.04); border-radius: 12px; }
.banner { background: alpha({accent}, 0.22); border-radius: 10px; padding: 10px 14px; }
.error { color: #f7768e; font-size: 12px; }
button.suggested { background: {accent}; color: #161226; font-weight: 700; border-radius: 10px; }
.footer { padding: 10px 20px 14px 20px; border-top: 1px solid rgba(255, 255, 255, 0.08); }
.footer button { min-width: 84px; }
switch:checked { background: {accent}; }
window.identify-window { background: transparent; }
.identify { background: rgba(22, 18, 38, 0.92); color: #ececf4; border-radius: 24px;
            border: 2px solid {accent}; padding: 10px 56px;
            font-family: 'Adwaita Sans'; font-size: 140px; font-weight: 700; }
.identify-name { font-size: 18px; color: {inactive}; }
";

fn rgb(hex: &str) -> (f64, f64, f64) {
    let h = hex.trim_start_matches('#');
    let c = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0) as f64 / 255.0;
    (c(0), c(2), c(4))
}

/// A screen being dragged in the arrangement: where it is now (layout px).
#[derive(Clone)]
struct Drag {
    id: String,
    x: f64,
    y: f64,
    x0: f64,
    y0: f64,
}

#[derive(Default)]
struct State {
    screens: Vec<Screen>,
    duplicate: bool,
    /// What Revert goes back to, and what Cancel does.
    confirmed: (Vec<Screen>, bool),
    opened: (Vec<Screen>, bool),
    selected: Option<String>,
    drag: Option<Drag>,
    countdown: Option<glib::SourceId>,
    left: u32,
    /// The arrangement's transform, frozen while dragging.
    view: Option<View>,
    /// Where the pointer is on the window (None: elsewhere), so a change
    /// that shifts the screens can put it back there (keep_pointer).
    pointer: Option<(f64, f64)>,
    refresh_pending: Option<glib::SourceId>,
    tablet_syncing: bool,
    tablet_link_text: Option<String>,
}

struct Tablet {
    switch: gtk::Switch,
    link: gtk::Label,
    address: gtk::Label,
    usb_hint: gtk::Label,
    password: gtk::PasswordEntry,
    message: gtk::Label,
    quality: gtk::DropDown,
    orientation: gtk::DropDown,
    stream: gtk::DropDown,
    _monitor: Option<gio::FileMonitor>,
}

pub struct Displays {
    window: gtk::ApplicationWindow,
    colors: Vec<(String, String)>,
    state: RefCell<State>,
    canvas: gtk::DrawingArea,
    multi_label: gtk::Label,
    multi_slot: gtk::Box,
    mirror_hint: gtk::Label,
    banner: gtk::Revealer,
    banner_text: gtk::Label,
    error: gtk::Label,
    settings: gtk::Box,
    tablet: RefCell<Option<Tablet>>,
}

thread_local! {
    /// The window, for sway's events (they arrive on another thread).
    static OPEN: RefCell<Option<Rc<Displays>>> = const { RefCell::new(None) };
}

fn color<'a>(colors: &'a [(String, String)], name: &str) -> &'a str {
    colors.iter().rev().find(|(k, _)| k == name).map_or("#000000", |(_, v)| v.as_str())
}

fn label(text: &str, classes: &[&str]) -> gtk::Label {
    gtk::Label::builder().label(text).xalign(0.0).css_classes(classes.to_vec()).build()
}

impl Displays {
    fn new(app: &gtk::Application) -> Rc<Displays> {
        let window = gtk::ApplicationWindow::builder().application(app).title("Display settings")
            .css_classes(["displays"]).build();
        window.set_default_size(640, 700);
        let mut colors = ui::palette();
        colors.push(("accent".into(), panel::theme().click)); // this boot's colour for things you click
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_application_prefer_dark_theme(true);
        }
        let mut css = CSS.to_string();
        for (name, value) in &colors {
            css = css.replace(&format!("{{{name}}}"), value);
        }
        let provider = gtk::CssProvider::new();
        provider.load_from_string(&css);
        gtk::style_context_add_provider_for_display(&gdk::Display::default().expect("a display"), &provider,
                                                    gtk::STYLE_PROVIDER_PRIORITY_USER);

        let screens = d::entries();
        let duplicate = d::load_state(&d::state_path())["duplicate"].as_bool().unwrap_or(false);
        let selected = screens.iter().find(|e| e.active).map(|e| e.id.clone());
        let state = State {
            confirmed: (screens.clone(), duplicate), opened: (screens.clone(), duplicate),
            screens, duplicate, selected, ..Default::default()
        };

        let outer = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&outer);
        // Always in view, below what scrolls: Cancel puts back the settings
        // the window opened with and closes it; Done keeps them and closes.
        let footer = gtk::Box::builder().spacing(10).css_classes(["footer"]).build();
        footer.append(&gtk::Box::builder().hexpand(true).build());
        let cancel = gtk::Button::with_label("Cancel");
        let done = gtk::Button::builder().label("Done").css_classes(["suggested"]).build();
        footer.append(&cancel);
        footer.append(&done);
        root.append(&footer);
        window.set_child(Some(&root));
        let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10)
            .margin_top(18).margin_bottom(18).margin_start(20).margin_end(20).build();
        // Drag any empty part (background, headings, text) to move the
        // window, not just sway's title bar. Controls keep their own drags.
        outer.set_child(Some(&gtk::WindowHandle::builder().child(&content).build()));
        content.append(&label("Display", &["heading"]));
        let hint = label("Drag the screens to arrange them. Click one to change its settings.", &["hint"]);
        hint.set_wrap(true);
        content.append(&hint);

        let canvas = gtk::DrawingArea::builder().css_classes(["arrange"]).content_height(230).hexpand(true).build();
        content.append(&canvas);

        let row = gtk::Box::builder().spacing(10).build();
        let identify = gtk::Button::with_label("Identify");
        row.append(&identify);
        row.append(&gtk::Box::builder().hexpand(true).build());
        let multi_label = gtk::Label::builder().label("Multiple displays").css_classes(["row-label"]).build();
        row.append(&multi_label);
        let multi_slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        row.append(&multi_slot);
        content.append(&row);

        let mirror_hint = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["hint"]).visible(false).build();
        content.append(&mirror_hint);

        let banner = gtk::Revealer::builder().transition_type(gtk::RevealerTransitionType::SlideDown).build();
        let bbox = gtk::Box::builder().spacing(10).css_classes(["banner"]).build();
        let banner_text = gtk::Label::builder().xalign(0.0).hexpand(true).wrap(true).build();
        bbox.append(&banner_text);
        let revert = gtk::Button::with_label("Revert");
        let keep = gtk::Button::builder().label("Keep changes").css_classes(["suggested"]).build();
        bbox.append(&revert);
        bbox.append(&keep);
        banner.set_child(Some(&bbox));
        content.append(&banner);

        let error = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["error"]).visible(false).build();
        content.append(&error);
        content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let settings = gtk::Box::new(gtk::Orientation::Vertical, 10);
        content.append(&settings);
        content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let tablet_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
        content.append(&tablet_box);

        let me = Rc::new(Displays {
            window, colors, state: RefCell::new(state), canvas, multi_label, multi_slot, mirror_hint,
            banner, banner_text, error, settings, tablet: RefCell::new(None),
        });
        me.build_tablet(&tablet_box);

        let m = me.clone();
        cancel.connect_clicked(move |_| m.cancel());
        let m = me.clone();
        done.connect_clicked(move |_| m.done());
        let m = me.clone();
        identify.connect_clicked(move |_| m.identify());
        let m = me.clone();
        revert.connect_clicked(move |_| m.revert());
        let m = me.clone();
        keep.connect_clicked(move |_| m.keep());

        let m = me.clone();
        me.canvas.set_draw_func(move |_, cr, w, h| m.draw(cr, w as f64, h as f64));
        let drag = gtk::GestureDrag::new();
        let m = me.clone();
        drag.connect_drag_begin(move |g, x, y| m.on_drag_begin(g, x, y));
        let m = me.clone();
        drag.connect_drag_update(move |_, dx, dy| m.on_drag_update(dx, dy));
        let m = me.clone();
        drag.connect_drag_end(move |_, dx, dy| m.on_drag_end(dx, dy));
        me.canvas.add_controller(drag);

        let keys = gtk::EventControllerKey::new();
        let m = me.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                m.window.close();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        me.window.add_controller(keys);
        // Kept from motion events: on Wayland GDK can't be asked. Capture
        // phase: it sees moves during a drag on the arrangement too.
        let motion = gtk::EventControllerMotion::builder().propagation_phase(gtk::PropagationPhase::Capture).build();
        let m = me.clone();
        motion.connect_enter(move |_, x, y| m.state.borrow_mut().pointer = Some((x, y)));
        let m = me.clone();
        motion.connect_motion(move |_, x, y| m.state.borrow_mut().pointer = Some((x, y)));
        let m = me.clone();
        motion.connect_leave(move |_| m.state.borrow_mut().pointer = None);
        me.window.add_controller(motion);
        let m = me.clone();
        me.window.connect_close_request(move |_| m.on_close());
        OPEN.with(|o| *o.borrow_mut() = Some(me.clone()));
        subscribe();
        me.rebuild();
        me
    }

    // ── model ──

    fn current(&self) -> Option<Screen> {
        let st = self.state.borrow();
        st.screens.iter().find(|e| Some(&e.id) == st.selected.as_ref()).cloned()
    }

    /// Re-reads sway (a screen came or went, or a change landed).
    fn refresh(self: &Rc<Self>) {
        self.state.borrow_mut().refresh_pending = None;
        if self.state.borrow().drag.is_some() {
            return;
        }
        let fresh = d::entries();
        let ids = |s: &[Screen]| s.iter().map(|e| e.id.clone()).collect::<std::collections::BTreeSet<_>>();
        if ids(&fresh) != ids(&self.state.borrow().screens) {
            self.stop_countdown(); // plugged/unplugged: start over from what's there
            let mut st = self.state.borrow_mut();
            st.confirmed = (fresh.clone(), st.duplicate);
            st.opened = st.confirmed.clone();
        }
        self.state.borrow_mut().screens = fresh.clone();
        self.update_tablet(); // the stream may have stopped or started
        if self.current().is_none() {
            self.state.borrow_mut().selected = fresh.iter().find(|e| e.active).or(fresh.first()).map(|e| e.id.clone());
        }
        self.rebuild();
    }

    fn on_event(self: &Rc<Self>, event: serde_json::Value) {
        if event.get("current").is_some() {
            // a workspace event, not an output one
            if event["change"].as_str() == Some("focus") {
                self.follow(event["current"]["output"].as_str());
            }
            return;
        }
        if let Some(id) = self.state.borrow_mut().refresh_pending.take() {
            id.remove();
        }
        let m = self.clone();
        let id = glib::timeout_add_local_once(Duration::from_millis(250), move || m.refresh());
        self.state.borrow_mut().refresh_pending = Some(id);
    }

    /// Moving screens shifts sway's layout under a pointer that stays at the
    /// same layout point, so it lands on another screen or window. Put it
    /// back where it was on this window (the window moves with its screen).
    fn keep_pointer(&self, at: Option<(f64, f64)>) {
        let Some((px, py)) = at else { return };
        let tree = sway::tree();
        let mut stack = vec![&tree];
        while let Some(node) = stack.pop() {
            if node["app_id"].as_str() == Some(d::APP_ID) {
                let (r, w) = (&node["rect"], &node["window_rect"]);
                let n = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0);
                let x = (n(&r["x"]) + n(&w["x"]) + px).round_ties_even();
                let y = (n(&r["y"]) + n(&w["y"]) + py).round_ties_even();
                sway::run(&[format!("seat - cursor set {x} {y}")]);
                return;
            }
            for key in ["nodes", "floating_nodes"] {
                stack.extend(node[key].as_array().into_iter().flatten());
            }
        }
    }

    /// Applies the screens as they are now, then asks for them to be kept.
    fn change(self: &Rc<Self>) {
        let (at, screens, duplicate) = {
            let st = self.state.borrow();
            (st.pointer, st.screens.clone(), st.duplicate)
        };
        d::save(&screens, Some(duplicate)); // first: the watcher reads it when sway reports the change
        let mut errors = d::apply(&screens);
        if duplicate && !d::have("wl-mirror") {
            errors.push("Duplicate needs wl-mirror: sudo dnf install wl-mirror".into());
        }
        d::sync_mirrors(&screens);
        self.error.set_visible(!errors.is_empty());
        self.error.set_text(&if errors.is_empty() { String::new() } else { format!("sway: {}", errors.join("; ")) });
        let on: Vec<&Screen> = screens.iter().filter(|e| e.active).collect();
        if duplicate && on.len() > 1 {
            // The copy covers the other screens: keep this window on screen
            // 1, where you can see it (and the Keep button).
            sway::run(&[format!("[app_id=\"{}\"] move container to output \"{}\"", d::APP_ID, on[0].name),
                        format!("[app_id=\"{}\"] focus", d::APP_ID)]);
        }
        self.keep_pointer(at);
        if errors.is_empty() {
            self.start_countdown();
        } else if self.state.borrow().countdown.is_none() {
            let mut st = self.state.borrow_mut();
            st.confirmed = (st.screens.clone(), st.duplicate);
        }
        self.rebuild();
    }

    /// While a change waits for Keep, come along to the screen you switch
    /// to (sticky already keeps it on every workspace of its own), so the
    /// buttons stay in front of you. Not to the tablet's screen, which may
    /// not be watched.
    fn follow(&self, output: Option<&str>) {
        let Some(output) = output else { return };
        let st = self.state.borrow();
        if st.countdown.is_none() || d::tablet_output().as_deref() == Some(output) || st.duplicate {
            return; // (with Duplicate the others show a copy of screen 1 over everything)
        }
        drop(st);
        sway::run(&[format!("[app_id=\"{}\"] move container to output \"{output}\"", d::APP_ID)]);
    }

    fn start_countdown(self: &Rc<Self>) {
        self.stop_countdown();
        self.state.borrow_mut().left = d::KEEP_SECONDS;
        self.tick();
        let m = self.clone();
        let id = glib::timeout_add_seconds_local(1, move || m.tick());
        self.state.borrow_mut().countdown = Some(id);
        self.banner.set_reveal_child(true);
    }

    fn tick(self: &Rc<Self>) -> glib::ControlFlow {
        let left = self.state.borrow().left;
        if left == 0 {
            self.state.borrow_mut().countdown = None; // (this source ends itself)
            self.revert();
            return glib::ControlFlow::Break;
        }
        self.banner_text.set_markup(&format!(
            "<b>Keep these display settings?</b>\nGoing back to the previous ones in {left} s."));
        self.state.borrow_mut().left -= 1;
        glib::ControlFlow::Continue
    }

    fn stop_countdown(&self) {
        if let Some(id) = self.state.borrow_mut().countdown.take() {
            id.remove();
        }
        self.banner.set_reveal_child(false);
    }

    fn keep(&self) {
        self.stop_countdown();
        let mut st = self.state.borrow_mut();
        st.confirmed = (st.screens.clone(), st.duplicate);
    }

    fn revert(self: &Rc<Self>) {
        let at = self.state.borrow().pointer;
        self.stop_countdown();
        let (screens, duplicate) = self.state.borrow().confirmed.clone();
        {
            let mut st = self.state.borrow_mut();
            st.screens = screens.clone();
            st.duplicate = duplicate;
        }
        d::save(&screens, Some(duplicate));
        d::apply(&screens);
        d::sync_mirrors(&screens);
        self.keep_pointer(at);
        self.rebuild();
    }

    /// Puts back the settings the window opened with, if anything changed
    /// since, and closes.
    fn cancel(self: &Rc<Self>) {
        self.stop_countdown();
        let changed = {
            let st = self.state.borrow();
            (st.screens.clone(), st.duplicate) != st.opened
        };
        if changed {
            let mut st = self.state.borrow_mut();
            st.confirmed = st.opened.clone();
            drop(st);
            self.revert();
        }
        self.window.close();
    }

    /// Keeps the settings (a change waiting for Keep too) and closes.
    fn done(&self) {
        if self.state.borrow().countdown.is_some() {
            self.keep();
        }
        self.window.close();
    }

    fn on_close(self: &Rc<Self>) -> glib::Propagation {
        if self.state.borrow().countdown.is_some() {
            self.revert();
        }
        glib::Propagation::Proceed
    }

    // ── settings ──

    fn rebuild(self: &Rc<Self>) {
        self.canvas.queue_draw();
        while let Some(child) = self.multi_slot.first_child() {
            self.multi_slot.remove(&child);
        }
        let (screens, duplicate) = {
            let st = self.state.borrow();
            (st.screens.clone(), st.duplicate)
        };
        let many = screens.len() > 1;
        self.multi_label.set_visible(many);
        if many {
            let (options, pick) = d::multi_options(&screens, duplicate);
            let m = self.clone();
            self.multi_slot.append(&dropdown(&options, pick, move |i| m.on_multi(i)));
        }
        let on = screens.iter().filter(|e| e.active).count();
        self.mirror_hint.set_visible(duplicate && on > 1);
        if duplicate && on > 1 {
            self.mirror_hint.set_text(&d::mirror_hint(&screens));
        }

        while let Some(child) = self.settings.first_child() {
            self.settings.remove(&child);
        }
        let Some(e) = self.current() else {
            self.settings.append(&gtk::Label::builder().label("No screens found").css_classes(["hint"]).build());
            return;
        };
        self.settings.append(&label(&format!("{}   {}", e.number, e.label), &["section"]));
        let ids = label(&format!("{} · {}", e.name, e.id), &["hint"]);
        ids.set_selectable(true);
        self.settings.append(&ids);

        let last_on = e.active && on == 1;
        let toggle = gtk::Switch::builder().active(e.active).valign(gtk::Align::Center).sensitive(!last_on).build();
        let (m, id) = (self.clone(), e.id.clone());
        toggle.connect_active_notify(move |s| m.set(&id, Change::Active(s.is_active())));
        self.add_row("Use this display", toggle.upcast_ref(),
                     last_on.then_some("The only screen on can't be turned off"), None);
        if !e.active {
            return;
        }

        let (sizes, labels) = d::sizes(&e);
        let at = sizes.iter().position(|s| *s == (e.mode.0, e.mode.1)).unwrap_or(0);
        let (m, s) = (self.clone(), e.clone());
        self.add_row("Resolution", dropdown(&labels, at, move |i| m.set(&s.id, Change::Mode(d::with_size(&s, sizes[i])))).upcast_ref(), None, None);

        let rates = d::rates(&e);
        let labels: Vec<String> = rates.iter().map(|&r| d::rate(r)).collect();
        let at = rates.iter().position(|&r| r == e.mode.2).unwrap_or(0);
        let (m, s) = (self.clone(), e.clone());
        self.add_row("Refresh rate", dropdown(&labels, at, move |i| m.set(&s.id, Change::Mode((s.mode.0, s.mode.1, rates[i])))).upcast_ref(), None, None);

        let (scales, labels) = d::scales(&e);
        let at = scales.iter().position(|&s| s == e.scale).unwrap_or(0);
        let (m, id) = (self.clone(), e.id.clone());
        self.add_row("Scale", dropdown(&labels, at, move |i| m.set(&id, Change::Scale(scales[i]))).upcast_ref(), None, None);

        let turns = d::orientations(&e);
        let labels: Vec<String> = turns.iter().map(|t| t.1.clone()).collect();
        let at = turns.iter().position(|t| t.0 == e.transform).unwrap_or(0);
        let (m, id) = (self.clone(), e.id.clone());
        self.add_row("Orientation", dropdown(&labels, at, move |i| m.set(&id, Change::Transform(turns[i].0.clone()))).upcast_ref(), None, None);

        if let Some(vrr) = e.vrr {
            let switch = gtk::Switch::builder().active(vrr).valign(gtk::Align::Center).build();
            let (m, id) = (self.clone(), e.id.clone());
            switch.connect_active_notify(move |s| m.set(&id, Change::Vrr(s.is_active())));
            self.add_row("Adaptive sync", switch.upcast_ref(), Some("Variable refresh rate (FreeSync / G-Sync)"), None);
        }
        if let Some(hdr) = e.hdr {
            let switch = gtk::Switch::builder().active(hdr).valign(gtk::Align::Center).build();
            let (m, id) = (self.clone(), e.id.clone());
            switch.connect_active_notify(move |s| m.set(&id, Change::Hdr(s.is_active())));
            self.add_row("HDR", switch.upcast_ref(), None, None);
        }
    }

    /// A row: a label (and a hint under it, returned) and a control on the
    /// right.
    fn add_row(&self, text: &str, widget: &gtk::Widget, hint: Option<&str>, into: Option<&gtk::Box>) -> Option<gtk::Label> {
        let row = gtk::Box::builder().spacing(12).build();
        let labels = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).valign(gtk::Align::Center).build();
        labels.append(&label(text, &["row-label"]));
        let hint_label = hint.map(|h| {
            let l = label(h, &["hint"]);
            labels.append(&l);
            l
        });
        row.append(&labels);
        if widget.is::<gtk::DropDown>() {
            widget.set_size_request(240, -1);
        }
        row.append(widget);
        into.unwrap_or(&self.settings).append(&row);
        hint_label
    }

    // Settings change on idle: rebuilding the page from inside a dropdown's
    // or switch's own signal would pull it out from under GTK.
    fn set(self: &Rc<Self>, id: &str, change: Change) {
        let (m, id) = (self.clone(), id.to_string());
        glib::idle_add_local_once(move || {
            d::set(&mut m.state.borrow_mut().screens, &id, change);
            m.change();
        });
    }

    /// 0: extend, 1: duplicate screen 1 on the rest, 2 on: show only on one.
    fn on_multi(self: &Rc<Self>, index: usize) {
        let m = self.clone();
        glib::idle_add_local_once(move || {
            let (duplicate, selected) = d::multi(&mut m.state.borrow_mut().screens, index);
            {
                let mut st = m.state.borrow_mut();
                st.duplicate = duplicate;
                if selected.is_some() {
                    st.selected = selected;
                }
            }
            m.change();
        });
    }

    // ── tablet screen ──

    fn build_tablet(self: &Rc<Self>, t: &gtk::Box) {
        t.append(&label("Tablet screen", &["section"]));
        let about = label("An Android tablet as an extra screen over Wi-Fi or a USB cable, through a VNC app such as AVNC.", &["hint"]);
        about.set_wrap(true);
        t.append(&about);
        let switch = gtk::Switch::builder().valign(gtk::Align::Center).build();
        let m = self.clone();
        switch.connect_active_notify(move |s| m.on_tablet_switch(s));
        self.add_row("Use the tablet as a screen", switch.upcast_ref(), None, Some(t));
        let link = gtk::Label::builder().xalign(1.0).build();
        self.add_row("Connected", link.upcast_ref(), Some("How the tablet is watching right now"), Some(t));
        // Polled: a connection doesn't tell sway or a file. Every 2 s, until closed.
        let m = self.clone();
        glib::timeout_add_seconds_local(2, move || m.update_tablet_link());

        let address = gtk::Label::builder().selectable(true).xalign(1.0).build();
        self.add_row("Over Wi-Fi", address.upcast_ref(), Some("Address, port and username in AVNC"), Some(t));
        let usb = gtk::Label::builder().label("127.0.0.1 : 5900   user tablet").selectable(true).xalign(1.0).build();
        let usb_hint = self.add_row("Over USB", usb.upcast_ref(), Some(""), Some(t)).expect("a hint");
        // tablet.sh's USB watcher writes what's plugged in: show it as it changes.
        let monitor = gio::File::for_path(desk::paths::runtime().join("tablet-usb"))
            .monitor_file(gio::FileMonitorFlags::WATCH_MOVES, None::<&gio::Cancellable>).ok();
        if let Some(monitor) = &monitor {
            let m = self.clone();
            monitor.connect_changed(move |_, _, _, _| m.update_tablet());
        }

        let entry = gtk::Box::builder().spacing(6).build();
        let password = gtk::PasswordEntry::builder().show_peek_icon(true).hexpand(true)
            .placeholder_text("Choose a password").build();
        password.set_text(&d::password_in(&std::fs::read_to_string(d::wayvnc_dir().join("config")).unwrap_or_default()));
        let m = self.clone();
        password.connect_activate(move |_| m.save_tablet_password());
        let save = gtk::Button::with_label("Save");
        let m = self.clone();
        save.connect_clicked(move |_| m.save_tablet_password());
        entry.append(&password);
        entry.append(&save);
        entry.set_size_request(240, -1);
        self.add_row("Password", entry.upcast_ref(), Some("At least 6 characters. The eye shows it"), Some(t));
        let message = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["hint"]).visible(false).build();
        t.append(&message);

        let saved = std::fs::read_to_string(d::wayvnc_dir().join("tablet")).unwrap_or_default();
        let labels: Vec<String> = d::QUALITIES.iter().map(|q| q.2.to_string()).collect();
        let quality = gtk::DropDown::from_strings(&labels.iter().map(String::as_str).collect::<Vec<_>>());
        quality.set_selected(d::quality_in(&saved) as u32);
        let orientation = gtk::DropDown::from_strings(&["Landscape", "Portrait (upright)"]);
        orientation.set_selected(u32::from(d::portrait_in(&saved)));
        let labels: Vec<&str> = d::STREAMS.iter().map(|s| s.1).collect();
        let stream = gtk::DropDown::from_strings(&labels);
        stream.set_selected(d::stream_in(&saved) as u32);
        for dropdown in [&quality, &orientation, &stream] {
            let m = self.clone();
            dropdown.connect_selected_notify(move |_| m.save_tablet_settings());
        }
        self.add_row("Quality", quality.upcast_ref(),
                     Some("The same layout with more pixels: sharper, but more Wi-Fi and CPU"), Some(t));
        self.add_row("Orientation", orientation.upcast_ref(),
                     Some("Portrait: a tall screen, for the tablet held upright"), Some(t));
        self.add_row("Stream with", stream.upcast_ref(),
                     Some("Moonlight is smoother; pair it at https://localhost:47990"), Some(t));
        *self.tablet.borrow_mut() = Some(Tablet { switch, link, address, usb_hint, password, message,
                                                  quality, orientation, stream, _monitor: monitor });
        self.update_tablet();
    }

    fn update_tablet(&self) {
        let guard = self.tablet.borrow();
        let Some(t) = guard.as_ref() else { return };
        let on = d::tablet_output().is_some();
        self.state.borrow_mut().tablet_syncing = true;
        t.switch.set_active(on);
        self.state.borrow_mut().tablet_syncing = false;
        t.switch.set_sensitive(true);
        t.address.set_text(&format!("{} : 5900   user tablet", d::local_address()));
        let usb = if on { d::tablet_usb() } else { None };
        drop(guard);
        self.update_tablet_link();
        let guard = self.tablet.borrow();
        let Some(t) = guard.as_ref() else { return };
        t.usb_hint.set_text(match (usb, on) {
            (Some("linked"), _) => "Linked through the cable: connect in AVNC",
            (Some("allow"), _) => "Tap Allow on the tablet (Allow USB debugging?)",
            (Some("stuck"), _) => "Stuck: replug, or try another cable (some charge but drop data)",
            (_, true) => "Plug the tablet in with USB debugging on (Developer options)",
            (_, false) => "Plug the tablet in with USB debugging on, and turn the screen on",
        });
    }

    /// Saves the tablet's quality, orientation and stream. While it's on, a
    /// new size applies at once, and a new stream restarts the stream.
    fn save_tablet_settings(&self) {
        let guard = self.tablet.borrow();
        let Some(t) = guard.as_ref() else { return };
        let (quality, portrait, stream) =
            (t.quality.selected() as usize, t.orientation.selected() == 1, t.stream.selected() as usize);
        drop(guard);
        use std::os::unix::fs::DirBuilderExt;
        let dir = d::wayvnc_dir();
        let before = d::stream_in(&std::fs::read_to_string(dir.join("tablet")).unwrap_or_default());
        let _ = std::fs::DirBuilder::new().mode(0o700).recursive(true).create(&dir);
        let _ = std::fs::write(dir.join("tablet"), d::tablet_file(quality, portrait, stream));
        if let Some(name) = d::tablet_output() {
            // on now: change it in place (the stream follows the new size)
            let (mode, scale) = (d::tablet_mode(quality, portrait), d::QUALITIES[quality].1);
            sway::run(&[format!("output \"{name}\" mode --custom {mode}@60Hz scale {}", d::fmt_g(scale))]);
            if stream != before {
                let script = d::tablet_script();
                let _ = gio::Subprocess::newv(&[script.as_os_str(), std::ffi::OsStr::new("restart")], gio::SubprocessFlags::NONE);
            }
        }
        self.state.borrow_mut().tablet_link_text = None; // (the Connected row depends on the stream)
        self.update_tablet_link();
    }

    fn update_tablet_link(&self) -> glib::ControlFlow {
        let moonlight = self.tablet.borrow().as_ref().is_some_and(|t| d::STREAMS[t.stream.selected() as usize].0 == "moonlight");
        let text = if d::tablet_output().is_none() {
            "No (the tablet screen is off)".to_string()
        } else if moonlight {
            "Moonlight: see Sunshine's page".to_string()
        } else {
            let ways: std::collections::BTreeSet<String> = d::tablet_viewers().into_iter()
                .map(|a| if a == "127.0.0.1" { "USB".into() } else { format!("Wi-Fi ({a})") }).collect();
            if ways.is_empty() { "Not yet: connect in AVNC".into() } else { ways.into_iter().collect::<Vec<_>>().join(" and ") }
        };
        let mut st = self.state.borrow_mut();
        if st.tablet_link_text.as_deref() != Some(text.as_str()) {
            // (only redraw when it changes)
            if let Some(t) = self.tablet.borrow().as_ref() {
                t.link.set_text(&text);
            }
            st.tablet_link_text = Some(text);
        }
        glib::ControlFlow::Continue
    }

    fn on_tablet_switch(self: &Rc<Self>, switch: &gtk::Switch) {
        if self.state.borrow().tablet_syncing {
            return;
        }
        switch.set_sensitive(false); // until tablet.sh is done
        let script = d::tablet_script();
        let args = [script.as_os_str(), std::ffi::OsStr::new(if switch.is_active() { "on" } else { "off" })];
        if let Ok(proc) = gio::Subprocess::newv(&args, gio::SubprocessFlags::NONE) {
            let m = self.clone();
            proc.wait_async(None::<&gio::Cancellable>, move |_| m.update_tablet());
        }
    }

    fn show_tablet_message(&self, text: &str, error: bool) {
        if let Some(t) = self.tablet.borrow().as_ref() {
            t.message.set_text(text);
            t.message.set_css_classes(&[if error { "error" } else { "hint" }]);
            t.message.set_visible(true);
        }
    }

    fn save_tablet_password(&self) {
        let Some(password) = self.tablet.borrow().as_ref().map(|t| t.password.text().to_string()) else { return };
        if let Some(problem) = d::password_problem(&password) {
            self.show_tablet_message(problem, true);
            return;
        }
        set_tablet_password(&password);
        if d::tablet_output().is_some() {
            // A new stream with the new password; the screen and its windows stay.
            let script = d::tablet_script();
            let _ = gio::Subprocess::newv(&[script.as_os_str(), std::ffi::OsStr::new("restart")], gio::SubprocessFlags::NONE);
            self.show_tablet_message("Saved. Connect the tablet again with the new password.", false);
        } else {
            self.show_tablet_message("Saved.", false);
        }
    }

    // ── arrangement view ──

    fn layout(&self, width: f64, height: f64) -> (Vec<d::Bx>, View) {
        let mut st = self.state.borrow_mut();
        let keep = if st.drag.is_some() { st.view } else { None };
        let (boxes, view) = d::layout(&st.screens, width, height, keep);
        st.view = Some(view);
        (boxes, view)
    }

    // The corners' angles are 1.5708, 3.1416, 4.7124 (not π/2 and so on):
    // the numbers the window has always drawn with, so it looks the same.
    #[allow(clippy::approx_constant)]
    fn draw(&self, cr: &gtk::cairo::Context, width: f64, height: f64) {
        if self.state.borrow().screens.is_empty() {
            return;
        }
        let (boxes, View { k, ox, oy }) = self.layout(width, height);
        let st = self.state.borrow();
        let accent = rgb(color(&self.colors, "accent"));
        let fg = rgb(color(&self.colors, "fg"));
        let dim = rgb(color(&self.colors, "inactive"));
        cr.select_font_face("CaskaydiaCove Nerd Font Propo", gtk::cairo::FontSlant::Normal, gtk::cairo::FontWeight::Bold);
        for &(i, x, y, w, h) in &boxes {
            let e = &st.screens[i];
            let (mut x, mut y) = (x as f64, y as f64);
            if let Some(drag) = st.drag.as_ref().filter(|dr| dr.id == e.id) {
                (x, y) = (drag.x, drag.y);
            }
            let (rx, ry, rw, rh) = (ox + x * k + 2.0, oy + y * k + 2.0, w as f64 * k - 4.0, h as f64 * k - 4.0);
            let radius = 8f64.min(rw / 4.0).min(rh / 4.0);
            cr.new_sub_path();
            cr.arc(rx + rw - radius, ry + radius, radius, -1.5708, 0.0);
            cr.arc(rx + rw - radius, ry + rh - radius, radius, 0.0, 1.5708);
            cr.arc(rx + radius, ry + rh - radius, radius, 1.5708, 3.1416);
            cr.arc(rx + radius, ry + radius, radius, 3.1416, 4.7124);
            cr.close_path();
            let chosen = st.selected.as_ref() == Some(&e.id);
            let (c, a) = if !e.active { (dim, 0.12) } else if chosen { (accent, 0.9) } else { (fg, 0.16) };
            cr.set_source_rgba(c.0, c.1, c.2, a);
            let _ = cr.fill_preserve();
            cr.set_line_width(2.0);
            if !e.active {
                cr.set_dash(&[5.0, 4.0], 0.0);
            }
            let c = if chosen { accent } else { dim };
            cr.set_source_rgba(c.0, c.1, c.2, 1.0);
            let _ = cr.stroke();
            cr.set_dash(&[], 0.0);
            let ink = if chosen && e.active { (0.05, 0.05, 0.07) } else if e.active { fg } else { dim };
            cr.set_source_rgb(ink.0, ink.1, ink.2);
            let number = e.number.to_string();
            cr.set_font_size((rh * 0.42).min(44.0));
            if let Ok(ext) = cr.text_extents(&number) {
                cr.move_to(rx + (rw - ext.width()) / 2.0 - ext.x_bearing(), ry + rh / 2.0 + ext.height() / 2.0 - 6.0);
                let _ = cr.show_text(&number);
            }
            cr.set_font_size(11.0);
            let name = format!("{}{}", e.name, if e.active { "" } else { " (off)" });
            if let Ok(ext) = cr.text_extents(&name)
                && ext.width() < rw - 8.0 {
                cr.move_to(rx + (rw - ext.width()) / 2.0, ry + rh - 8.0);
                let _ = cr.show_text(&name);
            }
        }
    }

    fn hit(&self, px: f64, py: f64) -> Option<Screen> {
        self.state.borrow().view?;
        let (boxes, view) = self.layout(self.canvas.width() as f64, self.canvas.height() as f64);
        let st = self.state.borrow();
        d::hit(&boxes, view, px, py).map(|i| st.screens[i].clone())
    }

    fn on_drag_begin(self: &Rc<Self>, gesture: &gtk::GestureDrag, px: f64, py: f64) {
        // Drags in here are the canvas's, also between the boxes: a near
        // miss on a screen mustn't move the window (the WindowHandle around it).
        gesture.set_state(gtk::EventSequenceState::Claimed);
        let Some(e) = self.hit(px, py) else { return };
        if self.state.borrow().selected.as_ref() != Some(&e.id) {
            self.state.borrow_mut().selected = Some(e.id.clone());
            self.rebuild();
        }
        let mut st = self.state.borrow_mut();
        if e.active && st.screens.iter().filter(|o| o.active).count() > 1 {
            st.drag = Some(Drag { id: e.id, x: e.x as f64, y: e.y as f64, x0: e.x as f64, y0: e.y as f64 });
        }
    }

    fn on_drag_update(&self, dx: f64, dy: f64) {
        let mut st = self.state.borrow_mut();
        let k = st.view.map_or(1.0, |v| v.k);
        if let Some(drag) = st.drag.as_mut() {
            drag.x = drag.x0 + dx / k;
            drag.y = drag.y0 + dy / k;
            drop(st);
            self.canvas.queue_draw();
        }
    }

    fn on_drag_end(self: &Rc<Self>, dx: f64, dy: f64) {
        let Some(drag) = self.state.borrow_mut().drag.take() else { return };
        if dx.abs() < 3.0 && dy.abs() < 3.0 {
            // a click
            self.canvas.queue_draw();
            return;
        }
        {
            let mut st = self.state.borrow_mut();
            let Some(i) = st.screens.iter().position(|e| Some(&e.id) == st.selected.as_ref()) else { return };
            (st.screens[i].x, st.screens[i].y) = (drag.x as i64, drag.y as i64);
            d::tidy(&mut st.screens, Some(i));
        }
        self.change();
    }

    // ── identify ──

    /// Each screen's number, big, on that screen, for 2.5 s.
    fn identify(&self) {
        let Some(display) = gdk::Display::default() else { return };
        let monitors = display.monitors();
        for i in 0..monitors.n_items() {
            let Some(m) = monitors.item(i).and_downcast::<gdk::Monitor>() else { continue };
            let connector = m.connector().map(|c| c.to_string());
            let st = self.state.borrow();
            let Some(e) = st.screens.iter().find(|o| Some(&o.name) == connector.as_ref()) else { continue };
            if !e.active {
                continue;
            }
            let win = gtk::Window::new();
            win.init_layer_shell();
            win.set_namespace(Some("identify"));
            win.set_layer(Layer::Overlay);
            win.set_monitor(Some(&m));
            let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["identify"]).build();
            b.append(&gtk::Label::new(Some(&e.number.to_string())));
            b.append(&gtk::Label::builder().label(&e.label).css_classes(["identify-name"]).build());
            win.set_child(Some(&b));
            win.set_css_classes(&["identify-window"]);
            win.present();
            glib::timeout_add_local_once(Duration::from_millis(2500), move || win.destroy());
        }
    }
}

/// A dropdown of `labels` with `selected` chosen; `on` gets a new choice.
fn dropdown(labels: &[String], selected: usize, on: impl Fn(usize) + 'static) -> gtk::DropDown {
    let dd = gtk::DropDown::from_strings(&labels.iter().map(String::as_str).collect::<Vec<_>>());
    dd.set_selected(selected as u32);
    dd.connect_selected_notify(move |d| {
        if d.selected() as usize != selected {
            on(d.selected() as usize);
        }
    });
    dd
}

fn set_tablet_password(password: &str) {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    // keys and config on first use
    let mut setup = std::process::Command::new(d::tablet_script());
    if let Ok(mut child) = setup.arg("setup").spawn() {
        let end = std::time::Instant::now() + Duration::from_secs(30);
        while matches!(child.try_wait(), Ok(None)) && std::time::Instant::now() < end {
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
        let _ = child.wait();
    }
    let config = d::wayvnc_dir().join("config");
    let Ok(text) = std::fs::read_to_string(&config) else { return };
    let tmp = config.with_extension("tmp");
    let written = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)
        .and_then(|mut f| f.write_all(d::with_password(&text, password).as_bytes()));
    if written.is_ok() {
        let _ = std::fs::rename(&tmp, &config);
    }
}

/// Sway's output and workspace events, read on a thread of their own and
/// handed to the window on GTK's.
fn subscribe() {
    std::thread::spawn(|| {
        let Ok(events) = sway::Sway::connect().and_then(|s| s.subscribe(r#"["output", "workspace"]"#)) else { return };
        for event in events {
            glib::idle_add_once(move || {
                if let Some(w) = OPEN.with(|o| o.borrow().clone()) {
                    w.on_event(event);
                }
            });
        }
    });
}

/// `desk-ui displays`: the window, one copy (GTK's application id): run
/// again while it's open, it closes it.
pub fn main() -> i32 {
    if std::env::var_os("GSK_RENDERER").is_none() {
        // SAFETY: before GTK or any thread starts.
        unsafe { std::env::set_var("GSK_RENDERER", "cairo") }; // a plain window: no need to wake a GPU
    }
    glib::set_prgname(Some(d::APP_ID)); // sway's app_id, for the floating rule
    let app = gtk::Application::builder().application_id(d::APP_ID).build();
    let window: Rc<RefCell<Option<Rc<Displays>>>> = Rc::default();
    app.connect_activate(move |app| {
        // Mod+Shift+p while it's open closes it (undoing a change still
        // waiting for Keep, as closing always does).
        if let Some(w) = window.borrow().as_ref()
            && w.window.is_visible() {
            w.window.close();
            return;
        }
        let w = window.borrow_mut().get_or_insert_with(|| Displays::new(app)).clone();
        w.window.present();
        // Open it on the screen with the active window (the tablet's too).
        let Some(target) = d::open_on(&sway::outputs()) else { return };
        let tries = std::cell::Cell::new(20);
        glib::timeout_add_local(Duration::from_millis(50), move || {
            // A new window reaches sway a moment after present(). Sticky
            // (also a rule in sway/config): it stays in view on every
            // workspace, so a change waiting for Keep isn't left out of sight.
            let id = d::APP_ID;
            let errors = sway::run(&[format!("[app_id=\"{id}\"] floating enable"), format!("[app_id=\"{id}\"] sticky enable"),
                                     format!("[app_id=\"{id}\"] move container to output \"{target}\""),
                                     format!("[app_id=\"{id}\"] focus")]);
            tries.set(tries.get() - 1);
            if !errors.is_empty() && tries.get() > 0 { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
        });
    });
    i32::from(app.run_with_args(&["desk-ui"]).get())
}
