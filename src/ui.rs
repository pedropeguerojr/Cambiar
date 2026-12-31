//! The window: gray chrome with a toolbar and an icon rail, around a card that holds the panel,
//! the page and the type settings.

use crate::agent;
use crate::app::*;
use crate::export::Format;
use crate::model::*;
use crate::shell::{self, Shell};
use crate::shot::Kind;
use crate::web;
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
                let at = cx.anchor("screenshot").unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
                let menu = Kind::ALL.into_iter().fold(Menu::new(""), |m, (kind, title, icon)| m.action(title, move |this: &mut App, _, cx| this.screenshot(kind, cx)).icon(icon));
                cx.pop_up_menu(menu, at, None);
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

    // Panel

    fn panel(&self, t: Theme, h: f32) -> Node {
        let (title, menu): (&str, Act) = match self.section {
            Section::Text => ("Text", |_, _, cx| {
                let me = cx.entity::<App>();
                let at = cx.anchor("panel-menu").unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
                cx.pop_up_menu(Menu::new("")
                    .action("Select Text on Page", |this: &mut App, _, _| this.set_picking(true)).enabled(&me, |this: &App| this.has_page)
                    .action("Rescan Text", |this: &mut App, _, _| this.rescan())
                    .separator()
                    .action("Restore All", |this: &mut App, _, cx| this.restore(None, cx)).enabled(&me, |this: &App| this.changed()), at, None);
            }),
            Section::Pairings => ("Pairings", |_, _, cx| {
                let me = cx.entity::<App>();
                let at = cx.anchor("panel-menu").unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
                cx.pop_up_menu(Menu::new("")
                    .action("Compare Pairings", |this: &mut App, _, _| this.toggle_compare())
                    .title(&me, |this: &App| if this.comparing() { "Stop Comparing" } else { "Compare Pairings" }.into())
                    .enabled(&me, |this: &App| this.has_page)
                    .action("Add Pairing", |this: &mut App, _, _| this.add_pane())
                    .enabled(&me, |this: &App| this.has_page && this.panes.len() < MAX_PANES), at, None);
            }),
            Section::Code => ("Code", |_, _, cx| {
                let me = cx.entity::<App>();
                let at = cx.anchor("panel-menu").unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
                cx.pop_up_menu(Menu::new("")
                    .action("Copy Code", |this: &mut App, _, cx| this.copy_code(cx)).enabled(&me, |this: &App| this.changed())
                    .action("Connect an AI Agent", |this: &mut App, _, _| this.code_shows_agent ^= true)
                    .title(&me, |this: &App| if this.code_shows_agent { "Show Code" } else { "Connect an AI Agent" }.into()), at, None);
            }),
        };
        let more = Some(icon_button(t, "panel-menu", "ellipsis", "More", true, menu).w(28).h(28));
        col().w(PANEL).h(h).shrink(0.0).child(header(t, title.into(), more)).child(match self.section {
            Section::Text => self.text_panel(t),
            Section::Pairings => self.pairings_panel(t),
            Section::Code => self.code_panel(t),
        })
    }

    fn text_panel(&self, t: Theme) -> Node {
        let pane = self.pane();
        if pane.slots.is_empty() {
            return if self.has_page && self.failure.is_none() {
                empty(t, "textformat.size", "Reading Page…", "Finding the page’s headlines and body text.")
            } else {
                empty(t, "textformat.size", "No Page Open", "Open a website to adjust its type.")
            };
        }
        let site = self.chosen("site").map_or("Original".to_string(), |f| f.name.clone());
        let level_of_selection = self.slot().and_then(|s| s.level);
        let detail = |id: &str| self.chosen(id).map(|f| f.name.clone());
        let mut list = col().key("text-list").grow().scroll_y().indicators().py(8).gap(1)
            .child(self.text_row(t, "site", symbol("globe").size(13), "Entire Site", site.clone(), detail("site").is_none()));
        for (role, heading, title, icon) in [("head", "Headlines", "All Headlines", "textformat.size.larger"), ("body", "Body", "All Body Text", "text.alignleft")] {
            if !pane.slots.iter().any(|s| s.id == role) { continue }
            list = list.child(section_title(t, heading))
                .child(self.text_row(t, role, symbol(icon).size(13), title, detail(role).unwrap_or(site.clone()), detail(role).is_none()));
            for level in pane.levels.iter().filter(|l| l.role == role) {
                let pick = pane.picks.iter().find(|p| p.level.as_ref() == Some(&level.key)).map(|p| p.id.clone());
                let font = pick.as_deref().and_then(detail);
                let on = level_of_selection.as_ref() == Some(&level.key);
                let badge = if role == "head" { level.key.to_uppercase() } else { fmt(level.size.round()) };
                let words = if role == "head" { format!("{}px", fmt(level.size)) } else { level.count.to_string() };
                let (key, name) = (level.key.clone(), level.name.clone());
                let changed = pick.as_ref().is_some_and(|p| pane.choices.changed(p));
                let line = line(t, &format!("level-{}", level.key), text(badge).size(10).bold(), &level.name, font.clone().unwrap_or(words), font.is_none(), changed, on)
                    .on_click(move |this: &mut App, _, _| this.select_level(&key, &name));
                list = list.child(match pick {
                    Some(id) => line.on_right_click(move |_: &mut App, _, cx| {
                        let (show, drop) = (id.clone(), id.clone());
                        cx.context_menu(Menu::new("")
                            .action("Show on Page", move |this: &mut App, _, _| this.reveal(&show))
                            .action("Stop Styling Separately", move |this: &mut App, _, _| this.remove_pick(&drop)));
                    }),
                    None => line,
                });
            }
        }
        list = list.child(section_title(t, "Selections"));
        for pick in pane.picks.iter().filter(|p| p.level.is_none()) {
            let edit = pane.choices.edits.get(&pick.id).cloned().unwrap_or_default();
            let title = edit.text.as_ref().map_or(pick.title(), |w| format!("“{w}”"));
            let id = pick.id.clone();
            list = list.child(self.text_row(t, &pick.id, symbol("character.cursor.ibeam").size(13), &title, detail(&pick.id).unwrap_or_default(), true)
                .on_right_click(move |_: &mut App, _, cx| {
                    let (show, drop) = (id.clone(), id.clone());
                    cx.context_menu(Menu::new("")
                        .action("Show on Page", move |this: &mut App, _, _| this.reveal(&show))
                        .action("Remove Selection", move |this: &mut App, _, _| this.remove_pick(&drop)));
                }));
            if self.selected == pick.id { list = list.child(self.pick_detail(t, pick, &edit)); }
        }
        let title = if self.picking { "Click Text on the Page…" } else { "Select Text on Page" };
        list.child(line(t, "add-pick", symbol("plus").size(13), title, String::new(), true, false, false).on_click(|this: &mut App, _, _| this.set_picking(!this.picking)))
    }

    fn text_row(&self, t: Theme, id: &str, icon: Node, title: &str, detail: String, dim: bool) -> Node {
        let slot = id.to_string();
        line(t, &format!("text-{id}"), icon, title, detail, dim, self.pane().choices.changed(id), self.selected == id)
            .on_click(move |this: &mut App, _, _| this.select(&slot))
    }

    /// What a selection covers, and its words on the page.
    fn pick_detail(&self, t: Theme, pick: &Slot, edit: &PickEdit) -> Node {
        let kind = if pick.all { format!("{} · {} on this page", pick.kind(), pick.count) } else { pick.kind() };
        let ids: [String; 5] = std::array::from_fn(|_| pick.id.clone());
        let [scope, words, show, hide, back] = ids;
        col().mx(10).my(4).p(10).gap(10).rounded(8).bg(t.group).shrink(0.0)
            .child(note(t, kind))
            .child((pick.layered > 0).then(|| note(t, format!("Drawn {}× by the site; the copies change together.", pick.layered + 1))))
            .child((pick.similar > 1).then(|| native::segmented(&["This Text", &format!("All {} Like It", pick.similar)], pick.all as usize)
                .key("scope").w_full().on_change(move |this: &mut App, e, _| this.set_scope(&scope, e.value > 0.5))))
            .child(row().h(26).px(7).items_center().rounded(6).bg(t.card).border(1, t.line).child(
                input(edit.text.as_deref().unwrap_or(&pick.text)).key("words").grow().h(17).color(t.text)
                .on_change(move |this: &mut App, e, _| this.set_words(&words, e.text))))
            .child(row().justify_between().items_center()
                .child(native::button("Show on Page").key("show").on_change(move |this: &mut App, _, _| this.reveal(&show)))
                .child(if edit.hidden {
                    native::button("Put Back").key("put-back").on_change(move |this: &mut App, _, _| this.set_hidden(&back, false))
                } else {
                    native::button("Delete").key("delete").on_change(move |this: &mut App, _, _| this.set_hidden(&hide, true))
                }))
    }

    fn pairings_panel(&self, t: Theme) -> Node {
        let comparing = self.comparing();
        let mut list = col().key("pairings").grow().scroll_y().indicators().py(8).gap(2);
        for pane in &self.panes {
            let (id, on) = (pane.id, pane.id == self.active);
            let host = pane.state.url.split("://").nth(1).and_then(|u| u.split('/').next()).unwrap_or("No page").trim_start_matches("www.").to_string();
            list = list.child(row().key(format!("pairing-{id}")).mx(8).px(8).h(46).gap(10).rounded(8).items_center().shrink(0.0).when(on, |n| n.bg(t.fill))
                .ax(Role::Button).ax_selected(on).label(self.pairing_name(pane))
                .on_click(move |this: &mut App, _, _| this.activate(id))
                .child(badge(t, self.letter(id), on))
                .child(col().grow().gap(1)
                    .child(text(self.pairing_name(pane)).color(t.text).weight(if on { 600 } else { 400 }).truncate())
                    .child(text(host).size(11).color(t.dim).truncate()))
                .child(comparing.then(|| close(t, &format!("remove-{id}"), "Remove this pairing", move |this, _, _| this.remove_pane(id)))));
        }
        if self.panes.len() < MAX_PANES && self.has_page {
            let title = if comparing { "Add Pairing" } else { "Compare Another Pairing" };
            list = list.child(line(t, "add-pairing", symbol("plus").size(13), title, String::new(), true, false, false).on_click(|this: &mut App, _, _| this.add_pane()));
        }
        list.child(row().px(18).pt(6).child(note(t, if comparing {
            "Each pairing shows the page with its own fonts. Choose one to edit it."
        } else {
            "Show the same page two to four times, each with its own fonts, and scroll them together."
        })))
    }

    /// Two ways to take the choices into a site: paste the code, or let an agent apply it.
    fn code_panel(&self, t: Theme) -> Node {
        let which = native::segmented(&["Code", "AI Agent"], self.code_shows_agent as usize).key("code-or-agent").w_full()
            .on_change(|this: &mut App, e, _| (this.code_shows_agent, this.copied) = (e.value > 0.5, false));
        col().grow().p(14).gap(10).child(which).child(if self.code_shows_agent { self.agent_setup(t) } else { self.code_view(t) })
    }

    fn code_view(&self, t: Theme) -> Node {
        if !self.changed() {
            return empty(t, "chevron.left.forwardslash.chevron.right", "No Changes Yet", "Choose a font for some text and its code appears here.");
        }
        let format = self.current_format();
        let titles = Format::ALL.map(Format::title);
        let stack = &self.pane().stack;
        let about = stack.platform.as_ref().map(|p| format!("This site is built with {p}. Fonts there are usually set in {p}’s own design settings; use this code only for custom code or a theme file."))
            .or(stack.summary().map(|s| format!("Found on this page: {s}.")));
        col().grow().gap(10)
            .child(row().justify_between().items_center().shrink(0.0)
                .child(native::popup(&titles, Format::ALL.iter().position(|f| *f == format).unwrap_or(0)).key("format").w(140)
                    .on_change(|this: &mut App, e, _| (this.format, this.copied) = (Format::ALL.get(e.value as usize).copied(), false)))
                .child(native::button(if self.copied { "Copied" } else { "Copy" }).key("copy").on_change(|this: &mut App, _, cx| this.copy_code(cx))))
            .child(about.map(|a| note(t, a).shrink(0.0)))
            .child(col().key("code").grow().scroll_y().indicators().rounded(8).bg(t.group).p(10)
                .child(text(self.code()).mono().size(11).line_height(1.4).color(t.text)))
    }

    fn agent_setup(&self, t: Theme) -> Node {
        let (intro, code) = agent::setup(self.agent);
        let copy = code.clone();
        col().key("agent-setup").grow().scroll_y().gap(12)
            .child(text("Coding agents can read the fonts you pick here and apply them in your site’s code, the way the project already loads fonts. Add Cambiar once, then ask your agent to “apply the fonts I picked in Cambiar.”").size(12).color(t.dim).line_height(1.35))
            .child(row().child(native::popup(&agent::AGENTS, self.agent).key("agent").w(140).on_change(|this: &mut App, e, _| (this.agent, this.copied) = (e.value as usize, false))))
            .child(row().justify_between().items_center().gap(8)
                .child(text(intro).size(12).color(t.dim).line_height(1.3).grow())
                .child(native::button(if self.copied { "Copied" } else { "Copy" }).key("copy-setup").on_change(move |this: &mut App, _, cx| this.copy(&copy, cx))))
            .child(col().rounded(8).bg(t.group).p(10).shrink(0.0).child(text(code).mono().size(11).line_height(1.4).color(t.text)))
            .child(row().gap(6).items_start().child(symbol("lock").size(11).color(t.dim))
                .child(note(t, "Agents only see your choices: fonts, sizes and spacing, CSS selectors, and text you edited. They can read them but can’t change Cambiar. If you move Cambiar to another folder, add it again.").grow()))
    }

    // Page

    fn browser(&self, t: Theme, w: f32, h: f32, glide: Spring) -> Node {
        let area = stack().key("browser").w(w).h(h).shrink(0.0).clip().transition(glide);
        if !self.has_page { return area.child(self.welcome(t).key("welcome").w(w).h(h).transition(glide)).children(self.banners(t, w, h).into_iter().map(|b| b.1)) }
        if let Some(message) = &self.failure {
            return area.child(empty(t, "exclamationmark.triangle", "Couldn’t Open This Page", message).w(w).h(h)
                .child(row().pt(8).child(native::default_button("Try Again").key("retry").on_change(|this: &mut App, _, cx| this.reload(cx)))));
        }
        let n = self.panes.len();
        let comparing = self.comparing();
        // Four wide pages read better as two rows; phones fit four across.
        let columns = if n == 4 && !self.device.is_phone() { 2 } else { n };
        let rows = n.div_ceil(columns);
        let (pw, ph) = ((w - (columns - 1) as f32) / columns as f32, (h - (rows - 1) as f32) / rows as f32);
        let framed = self.device != Device::Desktop;
        let inset = if framed { 12.0 } else { 0.0 };
        let mut selection = None;
        let mut area = area.bg(if framed { t.chrome } else { t.line });
        // The page takes every click on it, so it has to know what floats above.
        let banners = self.banners(t, w, h);
        let overlaps: Vec<Rect> = banners.iter().map(|b| b.0).collect();
        for (i, pane) in self.panes.iter().enumerate() {
            let (x, y) = ((i % columns) as f32 * (pw + 1.0), (i / columns) as f32 * (ph + 1.0));
            let room = pw - inset * 2.0;
            let viewport = self.device.viewport(comparing);
            let width = viewport.map_or(room, |v| v.min(room));
            pane.web.set_viewport(viewport);
            pane.web.set_corner(if framed { 12.0 } else { 0.0 });
            let view = native::keyed(format!("web-{}", pane.id), || pane.web.retained());
            // SAFETY: a live NSView that the pane keeps for as long as this shows.
            let page = unsafe { native::view(view) }.absolute().left(x + (pw - width) / 2.0).top(y + inset).w(width).h(ph - inset * 2.0)
                .transition(glide);
            native::on_placed(pane.web.view(), web::fit);
            area = area.child(page);
            let mut covered = overlaps.clone();
            if comparing {
                let on = pane.id == self.active;
                area = area.child(row().key(format!("frame-{}", pane.id)).absolute().left(x).top(y).w(pw).h(ph).passthrough().above_native().when(on, |n| n.border(2, t.accent)).transition(glide));
                let (left, top) = (x + (pw - width) / 2.0, y + inset);
                let (cw, capsule) = self.capsule(t, pane, on, width);
                covered.push(Rect::new(left + 10.0, top + 10.0, cw, CAPSULE));
                area = area.child(capsule.key(format!("float-{}", pane.id)).absolute().left(left + 10.0).top(top + 10.0).transition(glide));
            }
            let (left, top) = (x + (pw - width) / 2.0, y + inset);
            if comparing && n < MAX_PANES { covered.push(Rect::new(w - 46.0, inset + 10.0, 34.0, 34.0)); }
            if self.selecting_area && pane.id == self.active {
                let page = Rect::new(left, top, width, ph - inset * 2.0);
                covered.push(page);
                selection = Some(self.area_selection(t, page));
            }
            pane.web.set_covered(covered.into_iter().map(|r| Rect::new(r.x - left, r.y - top, r.w, r.h)).collect());
        }
        let more = (comparing && n < MAX_PANES).then(|| floating(t, 34.0, 34.0, icon_button(t, "add-pane", "plus", "Add another pairing (up to 4)", true, |this, _, _| this.add_pane()).w(34).h(34))
            .key("float-add").absolute().left(w - 46.0).top(inset + 10.0).transition(glide));
        area.child(more).child(selection).children(banners.into_iter().map(|b| b.1))
    }

    /// Drawn over the page while choosing an area: drag out a rectangle, as with ⇧⌘4.
    fn area_selection(&self, t: Theme, page: Rect) -> Node {
        let shade = rgba(0x00000047);
        let clamp = move |p: Point| pt(p.x.clamp(0.0, page.w), p.y.clamp(0.0, page.h));
        let mut over = stack().key("area").absolute().left(page.x).top(page.y).w(page.w).h(page.h).above_native().cursor(Cursor::Crosshair).label("Choose an area to screenshot")
            .on_drag(move |this: &mut App, e, cx| match e.phase {
                Phase::Began => this.area = Some((clamp(e.pos), clamp(e.pos))),
                Phase::Changed => if let Some((from, _)) = this.area { this.area = Some((from, clamp(e.pos))) },
                Phase::Ended => this.shoot_area(cx),
                _ => this.area = None,
            });
        let Some((a, b)) = self.area else { return over.bg(shade) };
        let (x, y, w, h) = (a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs());
        // Everything outside the selection is dimmed.
        for (l, top, bw, bh) in [(0.0, 0.0, page.w, y), (0.0, y + h, page.w, page.h - y - h), (0.0, y, x, h), (x + w, y, page.w - x - w, h)] {
            over = over.child(row().absolute().left(l).top(top).w(bw.max(0.0)).h(bh.max(0.0)).bg(shade));
        }
        let below = if y + h + 36.0 > page.h { (y - 30.0).max(4.0) } else { y + h + 6.0 };
        over.child(row().absolute().left(x).top(y).w(w).h(h).border(1, Color::WHITE))
            .child(row().absolute().left(x).top(below).px(8).py(4).rounded(8).bg(t.card.alpha(0.9)).child(text(format!("{} × {}", w as i32, h as i32)).size(11).font(Font::TABULAR).color(t.text)))
    }

    /// "A  Fraunces / Inter  ✕", over a compared page.
    fn capsule(&self, t: Theme, pane: &Pane, on: bool, room: f32) -> (f32, Node) {
        let (id, name) = (pane.id, self.pairing_name(pane));
        let weight = if on { 600 } else { 400 };
        let w = (text_width(&name, 13.0, weight, Font::SYSTEM).ceil() + 78.0).min(room - 24.0);
        let node = floating(t, w, CAPSULE, row().pl(7).pr(4).gap(8).items_center().key(format!("capsule-{id}")).ax(Role::Button).label(format!("Pairing {name}"))
            .on_click(move |this: &mut App, _, _| this.activate(id))
            .child(badge(t, self.letter(id), on).w(20).h(20))
            .child(text(name).weight(weight).color(t.text).truncate().grow())
            .child(close(t, &format!("close-{id}"), "Remove this pairing", move |this, _, _| this.remove_pane(id))));
        (w, node)
    }

    /// Messages over the page, stacked up from the bottom, and where each one is.
    fn banners(&self, t: Theme, w: f32, h: f32) -> Vec<(Rect, Node)> {
        let mut list = Vec::new();
        if let Some(n) = &self.notice {
            let mut row = row().pl(14).pr(6).gap(10).items_center()
                .child(symbol(if n.problem { "exclamationmark.triangle.fill" } else { "checkmark.circle.fill" }).size(13).color(if n.problem { rgb(0xff9f0a) } else { rgb(0x34c759) }))
                .child(text(&n.message).color(t.text).truncate().grow());
            let mut width = text_width(&n.message, 13.0, 400, Font::SYSTEM) + 82.0;
            if let Some((title, action)) = n.action.clone() {
                width += text_width(title, 13.0, 600, Font::SYSTEM) + 20.0;
                row = row.child(link(t, "notice-action", title, move |this, _, cx| this.run_notice(action.clone(), cx)));
            }
            row = row.child(close(t, "dismiss", "Dismiss", |this, _, _| this.notice = None));
            list.push((width.min(w - 32.0), 38.0, row));
        }
        if self.picking {
            list.push((330.0, 38.0, row().px(14).gap(10).items_center()
                .child(symbol("cursorarrow.rays").size(14).color(t.accent))
                .child(text("Click any text to style it on its own").color(t.text).grow())
                .child(link(t, "cancel-pick", "Cancel", |this, _, _| this.set_picking(false)))));
        }
        if self.selecting_area {
            list.push((390.0, 38.0, row().px(14).gap(10).items_center()
                .child(symbol("rectangle.dashed").size(14).color(t.accent))
                .child(text("Drag over the page to choose an area").color(t.text).grow())
                .child(link(t, "cancel-area", "Cancel", |this, _, _| (this.selecting_area, this.area) = (false, None)))));
        }
        let busy = if self.capturing() { Some("Capturing the page…".to_string()) } else { self.busy.as_ref().map(|font| format!("Loading {font}…")) };
        if let Some(words) = busy {
            let width = text_width(&words, 13.0, 400, Font::SYSTEM) + 32.0;
            list.push((width, 34.0, row().items_center().justify_center().child(text(words).color(t.text))));
        }
        let mut bottom = h - 16.0;
        list.into_iter().rev().map(|(bw, bh, row)| {
            let rect = Rect::new((w - bw) / 2.0, bottom - bh, bw, bh);
            bottom -= bh + 8.0;
            (rect, floating(t, bw, bh, row).absolute().left(rect.x).top(rect.y))
        }).collect()
    }

    fn welcome(&self, t: Theme) -> Node {
        let mut sites = row().gap(8);
        for site in SUGGESTED {
            let icon = match self.favicons.get(site) { Some(path) => image(path.as_path()).w(16).h(16).rounded(3), None => symbol("globe").size(13).color(t.dim) };
            sites = sites.child(row().key(site).h(32).px(14).gap(7).items_center().rounded_full().bg(t.fill).hover(move |n| n.bg(t.line)).ax(Role::Button).label(site)
                .child(row().w(16).justify_center().child(icon)).child(text(site).color(t.text))
                .on_click(move |this: &mut App, _, cx| this.load(site, cx)));
        }
        col().items_center().justify_center().gap(18)
            .child(col().items_center().gap(8)
                .child(symbol("textformat").size(40).color(t.faint))
                .child(text("Open a Website").size(22).bold().color(t.text))
                .child(text("Enter an address above, open your own site, or try one of these.").color(t.dim)))
            .child(native::default_button("Open Your Site…").key("open-site").on_change(|this: &mut App, _, cx| this.choose_site(cx)))
            .child(sites)
    }

    // Type settings

    fn inspector(&self, t: Theme, h: f32) -> Node {
        let column = col().w(INSPECTOR).h(h).shrink(0.0);
        let Some(slot) = self.slot() else {
            return column.child(header(t, "Type".into(), None)).child(empty(t, "textformat.size", "No Text Yet", "Open a website to adjust its type."));
        };
        let words = self.pane().choices.edits.get(&slot.id).and_then(|e| e.text.as_ref());
        let name = words.map_or(slot.title(), |w| format!("“{w}”"));
        let title = if self.comparing() { format!("{name} · {}", self.letter(self.active)) } else { name };
        let changed = self.pane().choices.changed(&slot.id);
        let family = self.chosen(&slot.id).cloned();
        let site = self.chosen("site").filter(|_| !slot.is_site()).cloned();
        let settings = self.pane().choices.settings(&slot.id);
        let mut body = col().key("settings").grow().scroll_y().indicators().p(14).gap(12);

        // Font
        let shown = family.as_ref().or(site.as_ref());
        let original = if slot.is_site() {
            let mut names: Vec<String> = self.pane().slots.iter().filter(|s| s.chars > 0).map(Slot::display_name).collect();
            names.dedup();
            names.join(" / ")
        } else { slot.display_name() };
        let picker = row().key("font").w(170).h(26).pl(9).pr(6).gap(6).rounded(7).items_center().bg(t.fill).ax(Role::PopUpButton).label("Font")
            .tooltip("Browse fonts. ↑ and ↓ try the previous or next font.").hover(move |n| n.bg(t.line))
            .on_click(|this: &mut App, _, cx| this.open_fonts(cx))
            .child(text(shown.map_or(original.clone(), |f| f.name.clone())).color(if family.is_none() && site.is_some() { t.dim } else { t.text })
                .font(shown.map_or(Font::SYSTEM, |f| self.font_of(f))).truncate().grow())
            .child(symbol("chevron.up.chevron.down").size(10).color(t.dim));
        let mut rows = vec![field(t, "character", "Font", picker)];
        if let Some(e) = self.font_errors.get(&slot.id) {
            let role = slot.id.clone();
            rows.push(row().gap(8).items_center().child(text(e).color(t.text).line_height(1.3).grow())
                .child(native::button("Try Again").key("retry-font").on_change(move |this: &mut App, _, cx| {
                    this.font_errors.remove(&role);
                    this.sync(this.active, &role, cx);
                })));
        }
        let mut weights: Vec<i32> = match &family {
            Some(f) => f.variants.iter().filter(|v| !v.italic).map(|v| v.weight).chain(settings.weight).collect(),
            None => (1..=9).map(|w| w * 100).collect(),
        };
        weights.sort();
        weights.dedup();
        let names: Vec<&str> = ["Original"].into_iter().chain(weights.iter().map(|w| weight_name(*w))).collect();
        let current = settings.weight.and_then(|w| weights.iter().position(|x| *x == w)).map_or(0, |i| i + 1);
        let role = slot.id.clone();
        rows.push(field(t, "bold", "Weight", native::popup(&names, current).key("weight").w(130).on_change(move |this: &mut App, e, cx| {
            let weight = (e.value as usize).checked_sub(1).and_then(|i| weights.get(i).copied());
            this.update_settings(&role, |s| s.weight = weight, cx);
        })));
        if let Some(f) = &family {
            let styles = if f.variants.len() == 1 { format!("{} only", f.variants[0].name()) } else { f.styles() };
            rows.push(field(t, "textformat.characters", "Styles", text(styles).color(t.dim)));
            rows.push(field(t, "clock.arrow.circlepath", "Original", text(original).color(t.dim).truncate().max_w(160)));
        }
        body = body.child(group(t, rows));
        let caption = match (&family, &site) {
            (Some(f), _) => self.missing_note(&slot, f),
            (None, Some(s)) => Some(format!("Using the Entire Site font, {}.", s.name)),
            _ if !slot.is_site() && !slot.is_pick() && !slot.sample.is_empty() => Some(format!("“{}”", slot.sample)),
            _ => None,
        };
        body = body.child(caption.map(|c| row().px(10).child(note(t, c).lines(4))));

        body = body.child(if slot.is_site() { self.overrides(t) } else { self.metrics(t, &slot, &settings) });
        let role = slot.id.clone();
        body = body.child(row().justify_end().child(native::button(if slot.is_site() { "Restore Original Fonts" } else { "Restore Original" }).key("restore")
            .enabled(changed).on_change(move |this: &mut App, _, cx| this.restore(Some(&role), cx))));
        column.child(header(t, title, None)).child(body)
    }

    /// Under Entire Site: the text that keeps a font of its own.
    fn overrides(&self, t: Theme) -> Node {
        let own: Vec<(Slot, String)> = self.pane().all_slots().into_iter().filter(|s| !s.is_site())
            .filter_map(|s| { let name = self.chosen(&s.id)?.name.clone(); Some((s, name)) }).collect();
        if own.is_empty() {
            return col().px(10).child(note(t, "Headlines, body text and selections all use this font. Choose one in the Text panel to give it its own."));
        }
        col().gap(6).child(row().px(10).child(text("Styled Separately").size(12).weight(600).color(t.dim)))
            .child(group(t, own.into_iter().map(|(slot, font)| {
                let id = slot.id.clone();
                row().key(format!("own-{id}")).h(26).gap(8).items_center().ax(Role::Button).on_click(move |this: &mut App, _, _| this.select(&id))
                    .child(text(slot.title()).color(t.text).truncate().grow()).child(text(font).color(t.dim).truncate().max_w(130))
            }).collect()))
    }

    fn metrics(&self, t: Theme, slot: &Slot, s: &TypeSettings) -> Node {
        let size = slot.size * s.scale;
        let (lo, hi) = ((slot.size * 0.5).round().max(4.0), (slot.size * 2.5).round().max(8.0));
        let slider = |key: &str, v: f64, lo: f64, hi: f64| native::slider(v.clamp(lo, hi) as f32, lo as f32..=hi as f32).key(key).w_full();
        let (a, b) = (slot.clone(), slot.clone());
        let (lead, auto, track) = (slot.id.clone(), slot.id.clone(), slot.id.clone());
        let step = slot.clone();
        let sizes = col().gap(4)
            .child(field(t, "textformat.size", "Size", row().gap(5).items_center()
                .child(native::stepping_field(&fmt((size * 2.0).round() / 2.0)).key("size").w(52).on_change(move |this: &mut App, e, cx| {
                    if let Ok(px) = e.text.trim().parse::<f64>() { this.set_size(&a, px + e.value as f64, cx); }
                }))
                .child(native::stepper(size.round() as f32, 4.0..=400.0, 1.0).key("size-step").on_change(move |this: &mut App, e, cx| this.set_size(&step, e.value as f64, cx)))
                .child(text("px").color(t.dim))))
            .child(slider("size-slider", size, lo, hi).on_change(move |this: &mut App, e, cx| this.set_size(&b, e.value.round() as f64, cx)));
        let leading = s.line_height;
        let line_height = col().gap(4)
            .child(field(t, "arrow.up.and.down.text.horizontal", "Line Height", row().gap(6).items_center()
                .child(leading.map(|_| link(t, "auto", "Auto", move |this, _, cx| this.update_settings(&auto, |s| s.line_height = None, cx))))
                .child(text(leading.map_or("Auto".into(), |v| format!("{}×", fmt(v)))).font(Font::TABULAR).color(if leading.is_some() { t.text } else { t.dim }))))
            .child(slider("leading", leading.unwrap_or(slot.leading), 0.8, 2.5).on_change(move |this: &mut App, e, cx| {
                let v = (e.value as f64 * 20.0).round() / 20.0;
                this.update_settings(&lead, |s| s.line_height = Some(v), cx);
            }));
        let tracking = col().gap(4)
            .child(field(t, "arrow.left.and.right.text.vertical", "Letter Spacing",
                text(format!("{}%", fmt(s.tracking))).font(Font::TABULAR).color(if s.tracking == 0.0 { t.dim } else { t.text })))
            .child(slider("tracking", s.tracking, -10.0, 20.0).on_change(move |this: &mut App, e, cx| {
                let v = (e.value as f64 * 2.0).round() / 2.0;
                this.update_settings(&track, |s| s.tracking = v, cx);
            }));
        let scaled = (slot.id == "head" && slot.sizes.len() > 1).then(|| {
            let sizes: Vec<String> = slot.sizes.iter().take(5).map(|z| format!("{}px", fmt(*z))).collect();
            row().px(10).child(note(t, format!("All headline sizes scale together ({}).", sizes.join(", "))))
        });
        col().gap(8).child(group(t, vec![sizes, line_height, tracking])).child(scaled)
    }

    // Font list

    /// A family's own typeface, once there's something to draw it with.
    fn font_of(&self, f: &Family) -> Font {
        match f.source {
            Source::Installed => Font::family(&f.name),
            Source::Google => self.previews.get(&f.name).map_or(Font::SYSTEM, |p| Font::file(&p.to_string_lossy(), 0)),
        }
    }

    fn fonts(&self, t: Theme, h: f32) -> Node {
        let target = self.slot().map(|s| format!("For {}", s.title())).unwrap_or_default();
        let bar = row().h(HEADER).shrink(0.0).pl(6).pr(10).gap(6).items_center()
            .child(icon_button(t, "close-fonts", "chevron.backward", "Back to type settings", true, |this, _, _| this.font_list = false).w(28).h(28))
            .child(col().grow().child(text("Font").size(15).weight(600).color(t.text)).child(text(target).size(11).color(t.dim).truncate()))
            .child(native::button("Done").key("done").on_change(|this: &mut App, _, _| this.font_list = false));
        let categories = Category::ALL.map(Category::title);
        let filters = col().shrink(0.0).p(12).gap(8)
            .child(native::search_field(&self.search).key("font-search").w_full().on_change(|this: &mut App, e, cx| {
                if this.search != e.text {
                    this.search = e.text.to_string();
                    cx.scroll_to("fonts", pt(0.0, 0.0), false);
                    this.refilter(cx);
                }
            }))
            .child(row().justify_between().items_center()
                .child(native::segmented(&["Google", "Installed"], (self.source == Source::Installed) as usize).key("source").on_change(|this: &mut App, e, cx| {
                    this.source = if e.value > 0.5 { Source::Installed } else { Source::Google };
                    cx.scroll_to("fonts", pt(0.0, 0.0), false);
                    this.refilter(cx);
                    this.show_chosen(cx);
                }))
                .child(native::popup(&categories, Category::ALL.iter().position(|c| *c == self.category).unwrap_or(0)).key("category").w(120).on_change(|this: &mut App, e, cx| {
                    this.category = Category::ALL[(e.value as usize).min(5)];
                    cx.scroll_to("fonts", pt(0.0, 0.0), false);
                    this.refilter(cx);
                })));
        let loading = match self.source { Source::Google => self.catalog == Catalog::Loading, Source::Installed => !self.installed_ready };
        let body = if loading {
            empty(t, "character", "Loading Fonts…", "Getting the font list.")
        } else if let (Source::Google, Catalog::Failed(e)) = (self.source, &self.catalog) {
            empty(t, "wifi.exclamationmark", "Couldn’t Load Fonts", e)
                .child(native::button("Try Again").key("retry-catalog").on_change(|this: &mut App, _, cx| this.load_fonts(cx)))
        } else if self.filtered.is_empty() {
            empty(t, "magnifyingglass", "No Fonts Found", "Try another name or category.")
        } else {
            list(self.filtered.len()).key("fonts").grow().item_height(FONT_ROW).indicators()
                .on_scroll(|this: &mut App, _, cx| this.load_previews(cx))
                .item(move |this: &App, i| this.font_row(t, i))
        };
        col().w(INSPECTOR).h(h).shrink(0.0).child(bar).child(row().px(14).child(rule(t))).child(filters).child(rule(t)).child(body)
    }

    fn font_row(&self, t: Theme, i: usize) -> Node {
        let f = &self.families()[self.filtered[i]];
        let id = f.id();
        let on = self.pane().choices.fonts.get(&self.selected) == Some(&id);
        let (ink, dim) = if on { (Color::WHITE, Color::WHITE.alpha(0.8)) } else { (t.text, t.dim) };
        let ready = f.source == Source::Installed || self.previews.contains_key(&f.name);
        row().h(FONT_ROW).px(8).child(row().key(format!("font-{id}")).grow().h(FONT_ROW - 2.0).px(10).gap(8).rounded(8).items_center().ax(Role::Row).ax_selected(on)
            .when(on, |n| n.bg(t.accent)).hover(move |n| if on { n } else { n.bg(t.hover) })
            .on_press(move |this: &mut App, _, cx| { this.choose(Some(id.clone()), cx); cx.focus("fonts"); })
            .child(text(&f.name).size(17).font(self.font_of(f)).color(if ready || on { ink } else { dim }).truncate().grow())
            .child(text(f.styles()).size(11).color(dim).shrink(0.0))
            .child(text(f.category.short()).size(11).color(dim).shrink(0.0)))
    }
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

// Menu bar

pub fn menus(me: &Entity<App>, shell: &Entity<Shell>) -> Vec<Menu> {
    let s = *shell;
    let page = |a: &App| a.has_page;
    let device = |d: Device| move |a: &App| a.device == d;
    vec![
        Menu::app(),
        Menu::new("File")
            .item("New Tab", "cmd-t", shell, move |shell: &mut Shell, _, cx| shell.new_tab(s, cx))
            .item("Open Your Site…", "cmd-o", me, |a: &mut App, _, cx| a.choose_site(cx))
            .item("Open Location…", "cmd-l", me, |_: &mut App, _, cx| cx.focus("address"))
            .separator()
            .item("Close Tab", "cmd-w", shell, move |shell: &mut Shell, _, cx| shell.close(shell.current, s, cx))
            .title(shell, |shell: &Shell| if shell.tabs.len() > 1 { "Close Tab" } else { "Close Window" }.into()),
        Menu::edit(),
        Menu::new("View")
            .item("Only the Page", "cmd-\\", me, |a: &mut App, _, _| a.toggle_only_page()).checked(me, |a: &App| a.only_page())
            .separator()
            .item("Panel", "ctrl-cmd-s", me, |a: &mut App, _, _| a.toggle_panel()).checked(me, |a: &App| a.show_panel)
            .item("Type Settings", "ctrl-cmd-i", me, |a: &mut App, _, _| a.toggle_inspector()).checked(me, |a: &App| a.show_inspector)
            .separator()
            .item("Text", "alt-cmd-1", me, |a: &mut App, _, _| (a.section, a.show_panel) = (Section::Text, true))
            .item("Pairings", "alt-cmd-2", me, |a: &mut App, _, _| (a.section, a.show_panel) = (Section::Pairings, true))
            .item("Code", "alt-cmd-3", me, |a: &mut App, _, _| (a.section, a.show_panel) = (Section::Code, true)),
        Menu::new("Type")
            .item("Entire Site", "cmd-1", me, |a: &mut App, _, _| a.select("site"))
            .item("Headlines", "cmd-2", me, |a: &mut App, _, _| a.select("head")).enabled(me, |a: &App| a.pane().slot("head").is_some())
            .item("Body Text", "cmd-3", me, |a: &mut App, _, _| a.select("body")).enabled(me, |a: &App| a.pane().slot("body").is_some())
            .separator()
            .item("Previous Font", "alt-cmd-up", me, |a: &mut App, _, cx| a.step_font(-1, cx))
            .item("Next Font", "alt-cmd-down", me, |a: &mut App, _, cx| a.step_font(1, cx))
            .separator()
            .item("Select Text on Page", "shift-cmd-p", me, |a: &mut App, _, _| a.set_picking(!a.picking)).enabled(me, page)
            .separator()
            .item("Bigger", "cmd-=", me, |a: &mut App, _, cx| a.nudge_size(1.0, cx))
            .item("Smaller", "cmd--", me, |a: &mut App, _, cx| a.nudge_size(-1.0, cx))
            .separator()
            .item("Restore Original", "", me, |a: &mut App, _, cx| a.restore(Some(&a.selected.clone()), cx)).enabled(me, |a: &App| a.pane().choices.changed(&a.selected))
            .item("Restore All", "", me, |a: &mut App, _, cx| a.restore(None, cx)).enabled(me, |a: &App| a.changed())
            .separator()
            .item("Show Code", "cmd-e", me, |a: &mut App, _, _| (a.section, a.show_panel, a.code_shows_agent) = (Section::Code, true, false))
            .item("Connect an AI Agent…", "", me, |a: &mut App, _, _| (a.section, a.show_panel, a.code_shows_agent) = (Section::Code, true, true)),
        Menu::new("Page")
            .item("Reload", "cmd-r", me, |a: &mut App, _, cx| a.reload(cx)).enabled(me, page)
            .item("Back", "cmd-[", me, |a: &mut App, _, _| a.back()).enabled(me, |a: &App| a.pane().state.can_go_back)
            .item("Forward", "cmd-]", me, |a: &mut App, _, _| a.forward()).enabled(me, |a: &App| a.pane().state.can_go_forward)
            .separator()
            .item("Desktop", "ctrl-cmd-1", me, |a: &mut App, _, _| a.set_device(Device::Desktop)).checked(me, device(Device::Desktop))
            .item("Tablet", "ctrl-cmd-2", me, |a: &mut App, _, _| a.set_device(Device::Tablet)).checked(me, device(Device::Tablet))
            .item("Mobile", "ctrl-cmd-3", me, |a: &mut App, _, _| a.set_device(Device::Mobile)).checked(me, device(Device::Mobile))
            .item("Custom Width…", "ctrl-cmd-4", me, |a: &mut App, _, cx| a.open_widths(true, cx)).checked(me, |a: &App| matches!(a.device, Device::Custom(_)))
            .separator()
            .item("Compare Pairings", "shift-cmd-c", me, |a: &mut App, _, _| a.toggle_compare()).checked(me, |a: &App| a.comparing()).enabled(me, page)
            .item("Add Pairing", "shift-cmd-n", me, |a: &mut App, _, _| a.add_pane()).enabled(me, |a: &App| a.has_page && a.panes.len() < MAX_PANES)
            .item("Remove Pairing", "", me, |a: &mut App, _, _| a.remove_pane(a.active)).enabled(me, |a: &App| a.comparing())
            .item("Next Pairing", "alt-cmd-right", me, |a: &mut App, _, _| a.next_pairing(1)).enabled(me, |a: &App| a.comparing())
            .item("Previous Pairing", "alt-cmd-left", me, |a: &mut App, _, _| a.next_pairing(a.panes.len() - 1)).enabled(me, |a: &App| a.comparing())
            .separator()
            .submenu(Kind::ALL.into_iter().fold(Menu::new("Take Screenshot"), |m, (kind, title, _)| {
                m.item(title, "", me, move |a: &mut App, _, cx| a.screenshot(kind, cx)).enabled(me, page)
            }))
            .separator()
            .item("Rescan Text", "shift-cmd-r", me, |a: &mut App, _, _| a.rescan()).enabled(me, page),
        Menu::new("Window")
            .standard("Minimize", "cmd-m", "performMiniaturize:")
            .standard("Zoom", "", "performZoom:")
            .separator()
            .item("Show Next Tab", "ctrl-tab", shell, move |shell: &mut Shell, _, cx| shell.step(1, s, cx)).enabled(shell, |shell: &Shell| shell.tabs.len() > 1)
            .item("Show Previous Tab", "ctrl-shift-tab", shell, move |shell: &mut Shell, _, cx| shell.step(shell.tabs.len() - 1, s, cx)).enabled(shell, |shell: &Shell| shell.tabs.len() > 1)
            .separator()
            .standard("Bring All to Front", "", "arrangeInFront:")
            .windows_list(),
        Menu::new("Help")
            .item("Welcome to Cambiar", "", shell, |shell: &mut Shell, _, cx| shell.welcome(cx))
            .help_search(),
    ]
}
