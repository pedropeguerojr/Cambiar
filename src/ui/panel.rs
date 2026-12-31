//! The left panel: Text, Pairings and Code.

use super::*;
use crate::agent;
use crate::export::Format;

impl App {
    pub(super) fn panel(&self, t: Theme, h: f32) -> Node {
        let (title, menu): (&str, Act) = match self.section {
            Section::Text => ("Text", |_, _, cx| {
                let me = cx.entity::<App>();
                pop_up(cx, "panel-menu", Menu::new("")
                    .action("Select Text on Page", |this: &mut App, _, _| this.set_picking(true)).enabled(&me, |this: &App| this.has_page)
                    .action("Rescan Text", |this: &mut App, _, _| this.rescan())
                    .separator()
                    .action("Restore All", |this: &mut App, _, cx| this.restore(None, cx)).enabled(&me, |this: &App| this.changed()));
            }),
            Section::Pairings => ("Pairings", |_, _, cx| {
                let me = cx.entity::<App>();
                pop_up(cx, "panel-menu", Menu::new("")
                    .action("Compare Pairings", |this: &mut App, _, _| this.toggle_compare())
                    .title(&me, |this: &App| if this.comparing() { "Stop Comparing" } else { "Compare Pairings" }.into())
                    .enabled(&me, |this: &App| this.has_page)
                    .action("Add Pairing", |this: &mut App, _, _| this.add_pane())
                    .enabled(&me, |this: &App| this.has_page && this.panes.len() < MAX_PANES));
            }),
            Section::Code => ("Code", |_, _, cx| {
                let me = cx.entity::<App>();
                pop_up(cx, "panel-menu", Menu::new("")
                    .action("Copy Code", |this: &mut App, _, cx| this.copy_code(cx)).enabled(&me, |this: &App| this.changed())
                    .action("Connect an AI Agent", |this: &mut App, _, _| this.code_shows_agent ^= true)
                    .title(&me, |this: &App| if this.code_shows_agent { "Show Code" } else { "Connect an AI Agent" }.into()));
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
            let host = if pane.state.url.is_empty() { "No page".to_string() } else { Some(pane.state.host()).filter(|h| !h.is_empty()).unwrap_or("On this Mac".into()) };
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
}
