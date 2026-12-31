//! The window: gray chrome with a toolbar and an icon rail, around a card that holds the panel,
//! the page and the type settings.

mod inspector;
mod menus;
mod page;
mod panel;

pub use menus::menus;

use crate::app::*;
use crate::model::*;
use crate::shell;
use crate::shot::Kind;
use coffee::*;

pub const TOP: f32 = 52.0;
pub const STRIP: f32 = 38.0;
pub const SUGGESTED: [&str; 3] = ["apple.com", "ramp.com", "washingtonpost.com"];
const RAIL: f32 = 56.0;
const PANEL: f32 = 270.0;
const INSPECTOR: f32 = 310.0;
const HEADER: f32 = 44.0;
const ICON: f32 = 17.0;
const ROUND: f32 = 36.0;
const CAPSULE: f32 = 34.0;

#[derive(Clone, Copy)]
pub struct Theme { pub chrome: Color, pub card: Color, pub group: Color, pub text: Color, pub dim: Color, pub faint: Color, pub line: Color, pub fill: Color, pub hover: Color, pub accent: Color }

impl Theme {
    pub fn of(cx: &mut Cx) -> Theme {
        let accent = cx.accent_color();
        if cx.is_dark() {
            Theme { chrome: rgb(0x212121), card: rgb(0x1a1a1a), group: rgba(0xffffff0d), text: rgba(0xffffffe6), dim: rgba(0xffffff99), faint: rgba(0xffffff66), line: rgba(0xffffff1f), fill: rgba(0xffffff1a), hover: rgba(0xffffff12), accent }
        } else {
            Theme { chrome: rgb(0xefefef), card: rgb(0xffffff), group: rgba(0x00000009), text: rgba(0x000000d9), dim: rgba(0x00000091), faint: rgba(0x0000006b), line: rgba(0x0000001a), fill: rgba(0x00000012), hover: rgba(0x0000000a), accent }
        }
    }
}

// Small pieces

type Act = fn(&mut App, &Event, &mut Cx);

/// Liquid Glass with content on it.
fn glass(w: f32, h: f32, content: Node) -> Node {
    stack().w(w).h(h).shrink(0.0)
        .child(native::glass(h / 2.0).w(w).h(h))
        .child(content.w(w).h(h).above_native())
}

/// Glass over a page: a tint of the card keeps the words readable whatever is behind it.
fn floating(t: Theme, w: f32, h: f32, content: Node) -> Node {
    glass(w, h, content.rounded(h / 2.0).bg(t.card.alpha(0.72)))
}

/// A small ✕, the same everywhere one appears.
fn close(t: Theme, key: &str, label: &str, act: impl Fn(&mut App, &Event, &mut Cx) + 'static) -> Node {
    row().key(key).w(24).h(24).shrink(0.0).items_center().justify_center().rounded_full().label(label).tooltip(label).ax(Role::Button)
        .child(symbol("xmark").size(10).weight(600).color(t.dim)).hover(move |n| n.bg(t.fill)).on_click(act)
}

fn icon_button(t: Theme, key: &str, icon: &str, label: &str, enabled: bool, act: impl Fn(&mut App, &Event, &mut Cx) + 'static) -> Node {
    let node = row().key(key).w(ROUND).h(ROUND).shrink(0.0).items_center().justify_center().rounded_full()
        .label(label).tooltip(label)
        .child(symbol(icon).size(ICON).color(if enabled { t.text } else { t.faint }));
    if enabled { node.ax(Role::Button).hover(move |n| n.bg(t.hover)).on_click(act) } else { node.opacity(0.5) }
}

fn link(t: Theme, key: &str, title: &str, act: impl Fn(&mut App, &Event, &mut Cx) + 'static) -> Node {
    row().key(key).items_center().px(4).py(3).rounded(5).shrink(0.0).ax(Role::Button).label(title)
        .child(text(title).weight(600).color(t.accent)).hover(move |n| n.bg(t.hover)).on_click(act)
}

/// Opens a menu under the button with this key.
fn pop_up(cx: &mut Cx, key: &str, menu: Menu) {
    let at = cx.anchor(key).unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
    cx.pop_up_menu(menu, at, None);
}

fn rule(t: Theme) -> Node { row().h(1).w_full().shrink(0.0).bg(t.line) }

fn note(t: Theme, s: impl std::fmt::Display) -> Node { text(s).size(11).color(t.dim).line_height(1.3) }

fn dot(t: Theme, on: bool) -> Node { row().w(6).h(6).shrink(0.0).rounded_full().when(on, |n| n.bg(t.accent)) }

/// A column's title bar. Both columns' line up.
fn header(t: Theme, title: String, menu: Option<Node>) -> Node {
    col().shrink(0.0).child(
        row().h(HEADER).pl(14).pr(6).gap(8).items_center()
            .child(text(title).size(15).weight(600).color(t.text).truncate().grow())
            .child(menu),
    ).child(row().px(14).child(rule(t)))
}

/// Centred words for when there's nothing to show.
fn empty(t: Theme, icon: &str, title: &str, words: &str) -> Node {
    col().grow().items_center().justify_center().p(24).gap(8)
        .child(symbol(icon).size(28).color(t.faint))
        .child(text(title).size(15).weight(600).color(t.text).text_center())
        .child(text(words).color(t.dim).text_center().line_height(1.3))
}

/// A form row: an icon and title, with its control at the trailing end.
fn field(t: Theme, icon: &str, title: &str, control: Node) -> Node {
    row().min_h(28).gap(8).items_center()
        .child(row().w(22).shrink(0.0).justify_center().child(symbol(icon).size(if icon.ends_with("characters") { 10 } else { 14 }).color(t.dim)))
        .child(text(title).color(t.text).shrink(0.0))
        .child(spacer())
        .child(control)
}

fn group(t: Theme, rows: Vec<Node>) -> Node {
    let mut g = col().rounded(12).bg(t.group).px(10).py(6).shrink(0.0);
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 { g = g.child(row().py(5).child(rule(t))); }
        g = g.child(r);
    }
    g
}

fn section_title(t: Theme, title: &str) -> Node {
    row().px(18).pt(12).pb(3).shrink(0.0).child(text(title).size(11).weight(600).color(t.dim))
}

fn badge(t: Theme, letter: char, on: bool) -> Node {
    row().w(22).h(22).shrink(0.0).rounded_full().items_center().justify_center().bg(if on { t.accent } else { t.fill })
        .child(text(letter).size(11).bold().color(if on { Color::WHITE } else { t.dim }))
}

/// A row in the panel, with a soft gray pill when it's the one being edited.
#[allow(clippy::too_many_arguments)]
fn line(t: Theme, key: &str, icon: Node, title: &str, detail: String, dim: bool, changed: bool, on: bool) -> Node {
    row().key(key).mx(8).px(10).h(28).gap(8).rounded(8).items_center().shrink(0.0).ax(Role::Button).ax_selected(on).label(title)
        .when(on, |n| n.bg(t.fill)).hover(move |n| if on { n } else { n.bg(t.hover) })
        .child(row().w(20).shrink(0.0).justify_center().child(icon.color(t.dim)))
        .child(text(title).color(t.text).weight(if on { 500 } else { 400 }).truncate().grow())
        .child(text(detail).size(12).color(if dim { t.faint } else { t.dim }).truncate().max_w(110).shrink(0.0))
        .child(dot(t, changed))
}

impl View for App {
    fn render(&mut self, cx: &mut Cx) -> Node {
        let t = Theme::of(cx);
        let window = cx.window_size();
        let mut w = window.w - RAIL;
        if self.show_panel { w -= PANEL + 1.0; }
        if self.show_inspector { w -= INSPECTOR + 1.0; }
        let h = window.h - TOP - self.strip;

        let (easing, glide) = self.motion(window, cx);

        // Each panel slides in a slot that opens and closes, in step with the page beside it.
        let slot = |key: &'static str, shown: bool, width: f32| row().key(key).w(if shown { width + 1.0 } else { 0.0 }).h(h).shrink(0.0).clip().transition(glide);
        let edge = || row().w(1).h(h).bg(t.line).shrink(0.0);
        let left = slot("panel-slot", self.show_panel, PANEL).justify_end()
            .children((self.show_panel || easing).then(|| [self.panel(t, h).shrink(0.0), edge()]).into_iter().flatten());
        let right = slot("inspector-slot", self.show_inspector, INSPECTOR)
            .children((self.show_inspector || easing).then(|| [edge(), if self.font_list && self.slot().is_some() { self.fonts(t, h) } else { self.inspector(t, h) }]).into_iter().flatten());
        let card = row().grow().h(h).bg(t.card).corners(12, 0, 0, 0).clip()
            .child(left).child(self.browser(t, w.max(200.0), h, glide)).child(right);

        col().size_full().bg(t.chrome)
            .child(self.toolbar(t, window.w, w.max(200.0)))
            .child(row().h(self.strip).shrink(0.0))
            .child(row().h(h).child(self.rail(t)).child(card))
    }
}

impl App {
    // Toolbar

    fn toolbar(&mut self, t: Theme, width: f32, room: f32) -> Node {
        let state = self.pane().state.clone();
        let address = (width - 770.0).clamp(200.0, 560.0);
        let secure = self.address.starts_with("https://");
        let field = stack().child(
            row().size_full().pl(12).pr(2).gap(6).items_center()
                .child(symbol(if secure { "lock.fill" } else { "globe" }).size(11).color(t.dim))
                .child(input(&self.address).key("address").grow().h(17).color(t.text).placeholder("Enter website address")
                    .on_change(|this: &mut App, e, _| this.address = e.text.to_string())
                    .on_key("enter", |this: &mut App, _, cx| this.load(&this.address.clone(), cx)))
                .child(icon_button(t, "reload", if state.loading { "xmark" } else { "arrow.clockwise" }, if state.loading { "Stop" } else { "Reload" },
                    self.has_page, |this, _, cx| this.reload_or_stop(cx)).w(30).h(30)),
        ).child(state.loading.then(|| {
            row().key("progress").absolute().bottom(2).left(16).h(2).rounded_full().bg(t.accent).passthrough()
                .w(((address - 32.0) * state.progress as f32).max(6.0)).transition(Spring::SMOOTH)
        }));
        let devices = row().items_center().px(3).gap(2).children(Device::ALL.map(|(device, name, icon)| {
            let on = self.device == device;
            row().key(format!("device-{name}")).w(36).h(30).items_center().justify_center().rounded_full().label(name).tooltip(name)
                .ax(Role::Radio).ax_selected(on).hover(move |n| if on { n } else { n.bg(t.hover) })
                .child(symbol(icon).size(15).color(if on { t.accent } else { t.text }))
                .on_click(move |this: &mut App, _, _| this.set_device(device))
        }));
        // Any other width is in the menu; the arrow lights up while one is in use.
        self.room = room;
        let own = matches!(self.device, Device::Custom(_));
        let hint = if own { format!("Page width: {}", self.page_width(room)) } else { "More page widths".into() };
        let devices = devices.child(row().key("widths").w(28).h(30).items_center().justify_center().rounded_full().label("More Page Widths").tooltip(hint).ax(Role::Button)
            .hover(move |n| if own { n } else { n.bg(t.hover) })
            .child(symbol("chevron.down").size(11).weight(600).color(if own { t.accent } else { t.text }))
            .on_click(|this: &mut App, _, cx| this.open_widths(false, cx)));
        // One bubble of glass that slides to the size in use, as in the rail.
        let at = Device::ALL.iter().position(|d| d.0 == self.device).unwrap_or(Device::ALL.len());
        let bubble = if own { 28.0 } else { 36.0 };
        let devices = stack().w(148).h(ROUND).shrink(0.0)
            .child(native::glass(ROUND / 2.0).key("devices-glass").w(148).h(ROUND))
            .child(row().key("device-bubble").absolute().left(3.0 + at as f32 * 38.0).top(3).w(bubble).h(30)
                .transition(Spring { duration: 0.35, damping: 0.78 }).child(native::glass(15.0).key("device-glass").w(bubble).h(30)))
            .child(devices.w(148).h(ROUND).above_native());
        row().h(TOP).shrink(0.0).pl(92).pr(10).gap(10).items_center().titlebar_drag()
            .child(glass(ROUND * 2.0, ROUND, row()
                .child(icon_button(t, "back", "chevron.backward", "Back", state.can_go_back, |this, _, _| this.back()))
                .child(icon_button(t, "forward", "chevron.forward", "Forward", state.can_go_forward, |this, _, _| this.forward()))))
            .child(spacer())
            .child(glass(address, ROUND, field))
            .child(glass(ROUND, ROUND, icon_button(t, "new-tab", "plus", "Open another site in a new tab (⌘T)", true, |_, _, _| shell::later(|s, me, cx| s.new_tab(me, cx)))))
            .child(spacer())
            .child(glass(ROUND, ROUND, icon_button(t, "screenshot", "camera.viewfinder", "Save a screenshot of the page with your fonts", self.has_page && self.failure.is_none() && !self.capturing(), |_, _, cx| {
                let menu = Kind::ALL.into_iter().fold(Menu::new(""), |m, (kind, title, icon)| m.action(title, move |this: &mut App, _, cx| this.screenshot(kind, cx)).icon(icon));
                pop_up(cx, "screenshot", menu);
            })))
            .child(devices)
            .child(glass(ROUND, ROUND, icon_button(t, "only-page",
                if self.only_page() { "arrow.down.right.and.arrow.up.left" } else { "arrow.up.left.and.arrow.down.right" },
                if self.only_page() { "Show the panels (⌘\\)" } else { "Show only the page (⌘\\)" }, true, |this, _, _| this.toggle_only_page())))
    }

    // Rail

    fn rail(&self, t: Theme) -> Node {
        let sections = [
            (Section::Text, "textformat", "Text"),
            (Section::Pairings, "square.split.2x1", "Pairings"),
            (Section::Code, "chevron.left.forwardslash.chevron.right", "Code"),
        ];
        let open = sections.iter().position(|s| self.show_panel && s.0 == self.section);
        // One tile that slides to the open panel's icon.
        let tile = open.map(|i| row().key("tile").absolute().left((RAIL - ROUND) / 2.0).top(4.0 + i as f32 * (ROUND + 4.0))
            .transition(Spring { duration: 0.35, damping: 0.78 }).child(native::glass(ROUND / 2.0).w(ROUND).h(ROUND)));
        let icons = sections.map(|(section, icon, name)| {
            icon_button(t, name, icon, name, true, move |this, _, _| {
                if this.section == section { this.toggle_panel() } else { (this.section, this.show_panel) = (section, true) }
            }).above_native()
        });
        let picking = self.picking;
        col().w(RAIL).h_full().shrink(0.0).pt(4).gap(4).items_center()
            .child(tile)
            .children(icons)
            .child(row().key("pick").w(ROUND).h(ROUND).rounded_full().items_center().justify_center().label("Select Text").ax(Role::Button)
                .tooltip("Select text on the page to style it on its own (⇧⌘P)")
                .when(!self.has_page, |n| n.opacity(0.4)).when(picking, |n| n.bg(t.accent.alpha(0.15)))
                .hover(move |n| if picking { n } else { n.bg(t.hover) })
                .child(symbol("cursorarrow.rays").size(ICON).color(if picking { t.accent } else { t.text }))
                .on_click(|this: &mut App, _, _| this.set_picking(!this.picking)))
    }
}

