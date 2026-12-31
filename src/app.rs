//! The app's state and everything it does. `ui.rs` draws it.

use crate::export::{self, Format};
use crate::fonts::{self, Face};
use crate::model::*;
use crate::web::{WebEvent, WebState, WebView};
use coffee::json::Value;
use coffee::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const MAX_PANES: usize = 4;
pub const FONT_ROW: f32 = 34.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section { Text, Pairings, Code }

/// One web view and the type choices shown in it. Compare shows two to four of the same page.
pub struct Pane {
    pub id: u64,
    pub web: WebView,
    pub state: WebState,
    pub slots: Vec<Slot>,
    pub picks: Vec<Slot>,
    pub levels: Vec<Level>,
    pub stack: SiteStack,
    pub choices: Choices,
    /// Counts pages, so a font that arrives late isn't put on the next one.
    page: u32,
    registered: HashSet<String>,
    /// The font files in place for each kind of text, so changing its size doesn't fetch them again.
    applied: HashMap<String, String>,
    /// Text on this page that already has its choices applied.
    styled: HashSet<String>,
}

impl Pane {
    fn new(id: u64) -> Pane {
        Pane {
            id,
            web: WebView::new(id),
            state: WebState::default(),
            slots: vec![],
            picks: vec![],
            levels: vec![],
            stack: SiteStack::default(),
            choices: Choices::default(),
            page: 0,
            registered: HashSet::new(),
            applied: HashMap::new(),
            styled: HashSet::new(),
        }
    }

    /// The whole site, then headlines and body, then what was picked.
    pub fn all_slots(&self) -> Vec<Slot> {
        let Some(body) = self.slots.iter().find(|s| s.id == "body").or(self.slots.first()) else { return vec![] };
        let mut variants: Vec<Variant> = self.slots.iter().flat_map(|s| s.variants.clone()).collect();
        variants.sort();
        variants.dedup();
        let site = Slot {
            id: "site".into(),
            chars: self.slots.iter().map(|s| s.chars).sum(),
            variants,
            sizes: vec![],
            ..body.clone()
        };
        [site].into_iter().chain(self.slots.iter().cloned()).chain(self.picks.iter().cloned()).collect()
    }

    pub fn slot(&self, id: &str) -> Option<Slot> { self.all_slots().into_iter().find(|s| s.id == id) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoticeAction { EditAddress, Reload, ChooseSite }

#[derive(Clone, PartialEq, Debug)]
pub struct Notice { pub message: String, pub action: Option<(&'static str, NoticeAction)> }

#[derive(Clone, PartialEq, Debug)]
pub enum Catalog { Loading, Ready, Failed(String) }

pub struct App {
    me: Option<Entity<App>>,
    next_pane: u64,
    pub panes: Vec<Pane>,
    pub active: u64,
    pub selected: String,
    pub address: String,
    pub has_page: bool,
    read_access: Option<String>,
    pub device: Device,
    pub section: Section,
    pub show_panel: bool,
    pub show_inspector: bool,
    pub picking: bool,
    pub notice: Option<Notice>,
    pub failure: Option<String>,
    // Fonts
    pub catalog: Catalog,
    pub google: Vec<Family>,
    pub installed: Vec<Family>,
    pub installed_ready: bool,
    pub source: Source,
    pub search: String,
    pub category: Category,
    /// The list as filtered: indexes into the chosen source.
    pub filtered: Vec<usize>,
    pub font_list: bool,
    pub busy: Option<String>,
    pub font_errors: BTreeMap<String, String>,
    pub previews: HashMap<String, PathBuf>,
    asked: HashSet<String>,
    // Code
    pub format: Option<Format>,
    pub copied: bool,
    copied_timer: Option<Timer>,
    undo: Vec<(u64, Choices)>,
    last_scroll: Option<(u64, Instant)>,
}

impl App {
    pub fn new() -> App {
        App {
            me: None,
            next_pane: 2,
            panes: vec![Pane::new(1)],
            active: 1,
            selected: "site".into(),
            address: String::new(),
            has_page: false,
            read_access: None,
            device: Device::Desktop,
            section: Section::Text,
            show_panel: true,
            show_inspector: true,
            picking: false,
            notice: None,
            failure: None,
            catalog: Catalog::Loading,
            google: vec![],
            installed: vec![],
            installed_ready: false,
            source: Source::Google,
            search: String::new(),
            category: Category::All,
            filtered: vec![],
            font_list: false,
            busy: None,
            font_errors: BTreeMap::new(),
            previews: HashMap::new(),
            asked: HashSet::new(),
            format: None,
            copied: false,
            copied_timer: None,
            undo: vec![],
            last_scroll: None,
        }
    }

    pub fn start(&mut self, me: Entity<App>, cx: &mut Cx) {
        self.me = Some(me);
        self.load_fonts(cx);
        cx.spawn(&me, fonts::installed, |this: &mut App, list, cx| {
            this.installed = list;
            this.installed_ready = true;
            this.refilter(cx);
        });
    }

    fn me(&self) -> Entity<App> { self.me.expect("started in setup") }

    pub fn load_fonts(&mut self, cx: &mut Cx) {
        self.catalog = Catalog::Loading;
        let me = self.me();
        fonts::load_catalog(cx, move |result, cx| {
            if !me.is_alive(cx) { return }
            me.update(cx, |this, cx| {
                match result {
                    Ok(list) => { this.google = list; this.catalog = Catalog::Ready }
                    Err(e) => this.catalog = Catalog::Failed(e),
                }
                this.refilter(cx);
            })
        });
    }

    // Panes

    pub fn pane(&self) -> &Pane { self.panes.iter().find(|p| p.id == self.active).unwrap_or(&self.panes[0]) }
    fn pane_mut(&mut self) -> &mut Pane {
        let i = self.panes.iter().position(|p| p.id == self.active).unwrap_or(0);
        &mut self.panes[i]
    }
    fn find(&mut self, id: u64) -> Option<&mut Pane> { self.panes.iter_mut().find(|p| p.id == id) }
    pub fn comparing(&self) -> bool { self.panes.len() > 1 }
    pub fn letter(&self, id: u64) -> char {
        (b'A' + self.panes.iter().position(|p| p.id == id).unwrap_or(0) as u8) as char
    }

    pub fn activate(&mut self, id: u64) {
        if self.active == id { return }
        self.active = id;
        if self.pane().slot(&self.selected).is_none() { self.selected = "site".into(); }
        if !self.pane().state.url.is_empty() { self.address = self.pane().state.url.clone(); }
    }

    pub fn next_pairing(&mut self, step: usize) {
        let i = self.panes.iter().position(|p| p.id == self.active).unwrap_or(0);
        self.activate(self.panes[(i + step) % self.panes.len()].id);
    }

    pub fn toggle_compare(&mut self) {
        if self.comparing() {
            let keep = self.active;
            self.panes.retain(|p| p.id == keep);
            self.tell_compare();
        } else {
            self.add_pane();
        }
    }

    /// Another pane with the same page, starting from the active one's choices.
    pub fn add_pane(&mut self) {
        if self.panes.len() >= MAX_PANES || !self.has_page { return }
        let mut pane = Pane::new(self.next_pane);
        self.next_pane += 1;
        // What was picked belongs to the other page's elements.
        pane.choices = self.pane().choices.clone();
        for pick in &self.pane().picks { pane.choices.forget(&pick.id); }
        pane.web.set_phone(self.device == Device::Mobile);
        pane.web.load(&self.pane().state.url, self.access(&self.pane().state.url).as_deref());
        self.active = pane.id;
        self.selected = "site".into();
        self.panes.push(pane);
        self.tell_compare();
    }

    pub fn remove_pane(&mut self, id: u64) {
        if !self.comparing() { return }
        let i = self.panes.iter().position(|p| p.id == id).unwrap_or(0);
        self.panes.remove(i);
        if self.active == id { self.activate(self.panes[i.min(self.panes.len() - 1)].id); }
        self.tell_compare();
    }

    fn tell_compare(&self) {
        for p in &self.panes { p.web.run(&format!("window.__ts.setCompare({})", self.comparing())); }
    }

    /// "Fraunces / Inter"
    pub fn pairing_name(&self, pane: &Pane) -> String {
        let name = |role: &str| {
            let chosen = pane.choices.fonts.get(role).or(pane.choices.fonts.get("site")).and_then(|id| self.family(id));
            chosen.map(|f| f.name.clone())
                .or_else(|| pane.slots.iter().find(|s| s.id == role).map(Slot::display_name))
                .unwrap_or("Original".into())
        };
        let (head, body) = (name("head"), name("body"));
        if head == body { head } else { format!("{head} / {body}") }
    }

    // Browsing

    fn access(&self, url: &str) -> Option<String> { if url.starts_with("file://") || url.starts_with('/') { self.read_access.clone() } else { None } }

    pub fn load(&mut self, input: &str, cx: &mut Cx) {
        let input = input.trim().to_string();
        if input.is_empty() { return }
        self.notice = None;
        self.failure = None;
        if input.starts_with('/') || input.starts_with('~') || input.starts_with("file://") {
            let path = input.strip_prefix("file://").unwrap_or(&input);
            let path = match path.strip_prefix('~') {
                Some(rest) => format!("{}{rest}", std::env::var("HOME").unwrap_or_default()),
                None => path.to_string(),
            };
            return self.load_local(PathBuf::from(path));
        }
        let url = if input.contains("://") { input.clone() } else {
            let host = input.split('/').next().unwrap_or("");
            let local = ["localhost", "127.", "0.0.0.0", "192.168."].iter().any(|p| host.starts_with(p))
                || host.ends_with(".local") || host.ends_with(".test");
            format!("{}://{input}", if local { "http" } else { "https" })
        };
        // A space or a missing dot is a search or a typo, not an address.
        let host = url.split("://").nth(1).unwrap_or("").split(['/', ':']).next().unwrap_or("");
        let plausible = !host.contains(' ') && (host.contains('.') || host == "localhost");
        if !plausible || !self.panes.iter().all(|p| p.web.load(&url, None)) {
            self.notice = Some(Notice {
                message: format!("“{input}” doesn’t look like a web address."),
                action: Some(("Edit Address", NoticeAction::EditAddress)),
            });
            return;
        }
        self.address = url;
        self.has_page = true;
        cx.blur();
    }

    pub fn choose_site(&mut self, cx: &mut Cx) {
        let panel = OpenPanel::any().types(&["html", "htm"]).prompt("Open");
        cx.open_panel(panel, &self.me(), |this: &mut App, e, _| {
            if let Some(path) = e.paths.iter().next() { this.load_local(PathBuf::from(path)); }
        });
    }

    fn load_local(&mut self, picked: PathBuf) {
        self.notice = None;
        self.failure = None;
        let name = picked.file_name().unwrap_or_default().to_string_lossy().to_string();
        let (file, folder) = if picked.is_dir() {
            let Some(index) = ["index.html", "index.htm"].iter().map(|n| picked.join(n)).find(|p| p.exists()) else {
                self.notice = Some(Notice {
                    message: format!("“{name}” has no index.html. Choose an HTML file or a site folder."),
                    action: Some(("Choose Again…", NoticeAction::ChooseSite)),
                });
                return;
            };
            (index, picked)
        } else if picked.exists() {
            let folder = picked.parent().map(PathBuf::from).unwrap_or_default();
            (picked, folder)
        } else {
            self.notice = Some(Notice { message: format!("“{name}” isn’t there."), action: Some(("Choose Again…", NoticeAction::ChooseSite)) });
            return;
        };
        self.address = file.to_string_lossy().to_string();
        self.read_access = Some(folder.to_string_lossy().to_string());
        self.has_page = true;
        for p in &self.panes { p.web.load(&self.address, self.read_access.as_deref()); }
    }

    pub fn run_notice(&mut self, action: NoticeAction, cx: &mut Cx) {
        self.notice = None;
        match action {
            NoticeAction::EditAddress => cx.focus("address"),
            NoticeAction::Reload => self.reload(cx),
            NoticeAction::ChooseSite => self.choose_site(cx),
        }
    }

    pub fn reload(&mut self, cx: &mut Cx) {
        if self.failure.is_some() { return self.load(&self.address.clone(), cx) }
        for p in &self.panes { p.web.reload(); }
    }
    pub fn reload_or_stop(&mut self, cx: &mut Cx) {
        if self.pane().state.loading { self.panes.iter().for_each(|p| p.web.stop()) } else { self.reload(cx) }
    }
    pub fn back(&mut self) { self.panes.iter().for_each(|p| p.web.back()) }
    pub fn forward(&mut self) { self.panes.iter().for_each(|p| p.web.forward()) }

    pub fn set_device(&mut self, device: Device) {
        self.device = device;
        // The phone's user agent applies from the next load; the page reflows to the width now.
        for p in &self.panes { p.web.set_phone(device == Device::Mobile); }
    }

    // What pages report

    pub fn web_event(&mut self, id: u64, event: WebEvent, cx: &mut Cx) {
        let comparing = self.comparing();
        match event {
            WebEvent::State => {
                let Some(pane) = self.find(id) else { return };
                let state = pane.web.state();
                if state == pane.state { return }
                let moved = state.url != pane.state.url && !state.url.is_empty();
                pane.state = state;
                // Typing in the address field isn't overwritten.
                if moved && id == self.active && !cx.is_focused("address") {
                    self.address = self.pane().state.url.trim_start_matches("file://").to_string();
                }
            }
            WebEvent::Committed => {
                if let Some(pane) = self.find(id) {
                    pane.page += 1;
                    pane.registered.clear();
                    pane.applied.clear();
                    pane.styled.clear();
                    pane.slots.clear();
                    pane.levels.clear();
                    // Picks point at elements of the old page.
                    for pick in std::mem::take(&mut pane.picks) { pane.choices.forget(&pick.id); }
                }
                if id == self.active { self.failure = None; }
            }
            WebEvent::Failed { message, provisional } if id == self.active => {
                if provisional { self.failure = Some(message) } else {
                    self.notice = Some(Notice {
                        message: format!("The page didn’t finish loading. {message}"),
                        action: Some(("Reload", NoticeAction::Reload)),
                    });
                }
            }
            WebEvent::Failed { .. } => {}
            WebEvent::Link(url) if comparing => {
                for p in self.panes.iter().filter(|p| p.id != id && p.state.url != url) { p.web.load(&url, self.access(&url).as_deref()); }
            }
            WebEvent::Link(_) => {}
            WebEvent::Message(m) => self.message(id, &m, cx),
        }
    }

    fn message(&mut self, id: u64, m: &Value, cx: &mut Cx) {
        match string(m, "type").as_str() {
            "roles" => self.roles(id, m, cx),
            "focus" if self.comparing() => self.activate(id),
            "scroll" if self.comparing() => {
                let Some(ratio) = number(m, "ratio") else { return };
                // Panes scrolled to follow this one report back: ignore those echoes.
                if self.last_scroll.is_some_and(|(from, at)| from != id && at.elapsed() < Duration::from_millis(250)) { return }
                self.last_scroll = Some((id, Instant::now()));
                for p in self.panes.iter().filter(|p| p.id != id) { p.web.run(&format!("window.__ts.scrollToRatio({ratio})")); }
            }
            "picked" => {
                let Some(mut slot) = m.get("pick").and_then(|p| Slot::from_json(p, "id")) else { return };
                self.activate(id);
                self.selected = slot.id.clone();
                let Some(pane) = self.find(id) else { return };
                match pane.picks.iter_mut().find(|p| p.id == slot.id) {
                    // Picked again after an edit: its original words are the ones kept.
                    Some(old) => { slot.text = old.text.clone(); *old = slot }
                    None => pane.picks.push(slot),
                }
                self.set_picking(false);
                (self.section, self.show_panel) = (Section::Text, true);
            }
            "pickCancel" => self.set_picking(false),
            "scope" => {
                let role = string(m, "id");
                if let Some(pick) = self.find(id).and_then(|p| p.picks.iter_mut().find(|p| p.id == role)) {
                    pick.count = int(m, "count", 1);
                    pick.similar = int(m, "similarCount", pick.similar);
                    pick.sizes = m.get("sizes").and_then(Value::as_array).unwrap_or(&[]).iter().filter_map(Value::as_f64).collect();
                }
                self.sync(id, &role, cx);
            }
            _ => {}
        }
    }

    fn roles(&mut self, id: u64, m: &Value, cx: &mut Cx) {
        let (comparing, picking) = (self.comparing(), self.picking);
        let list = |key: &str| m.get(key).and_then(Value::as_array).unwrap_or(&[]).to_vec();
        let Some(pane) = self.find(id) else { return };
        if pane.slots.is_empty() {
            pane.web.run(&format!("window.__ts.setCompare({comparing}); window.__ts.setPicking({picking})"));
        }
        pane.slots = list("roles").iter().filter_map(|d| Slot::from_json(d, "role")).collect();
        pane.levels = list("levels").iter().filter_map(|d| Some(Level {
            key: optional(d, "key")?,
            role: optional(d, "role").unwrap_or("head".into()),
            name: string(d, "name"),
            count: int(d, "count", 0),
            size: number(d, "size").unwrap_or(0.0),
        })).collect();
        if let Some(s) = m.get("stack") {
            pane.stack = SiteStack {
                tailwind: int(s, "tailwind", 0),
                next: flag(s, "next"),
                next_font: flag(s, "nextFont"),
                head_var: optional(s, "headVar"),
                body_var: optional(s, "bodyVar"),
                google_link: flag(s, "googleLink"),
                platform: optional(s, "platform"),
            };
        }
        // Choices carry over to each new page.
        let carry: Vec<String> = pane.all_slots().into_iter()
            .filter(|s| !s.is_pick() && pane.choices.changed(&s.id) && !pane.styled.contains(&s.id))
            .map(|s| s.id).collect();
        pane.styled.extend(carry.iter().cloned());
        if id == self.active && self.pane().slot(&self.selected).is_none() { self.selected = "site".into(); }
        for role in carry { self.sync(id, &role, cx); }
    }

    // Choosing text

    pub fn slot(&self) -> Option<Slot> { self.pane().slot(&self.selected) }

    pub fn select(&mut self, id: &str) {
        self.selected = id.to_string();
        if id.starts_with("pick") { self.reveal(id); }
    }

    /// Style one heading level or body size on its own, over Headlines or Body.
    pub fn select_level(&mut self, key: &str, name: &str) {
        match self.pane().picks.iter().find(|p| p.level.as_deref() == Some(key)).map(|p| p.id.clone()) {
            Some(id) => self.select(&id),
            None => self.pane().web.run(&format!("window.__ts.pickLevel({}, {})", js(key), js(name))),
        }
    }

    pub fn set_picking(&mut self, on: bool) {
        if self.picking == on || (on && !self.has_page) { return }
        self.picking = on;
        for p in &self.panes { p.web.run(&format!("window.__ts.setPicking({on})")); }
    }

    pub fn reveal(&self, id: &str) { self.pane().web.run(&format!("window.__ts.revealPick({})", js(id))); }

    pub fn remove_pick(&mut self, id: &str) {
        let pane = self.pane_mut();
        pane.picks.retain(|p| p.id != id);
        pane.choices.forget(id);
        pane.web.run(&format!("window.__ts.removePick({})", js(id)));
        if self.selected == id { self.selected = "site".into(); }
    }

    pub fn set_scope(&mut self, id: &str, all: bool) {
        let pane = self.pane_mut();
        if let Some(p) = pane.picks.iter_mut().find(|p| p.id == id) { p.all = all; }
        pane.web.run(&format!(
            "const r = window.__ts.setPickScope({id}, {all}); if (r) window.webkit.messageHandlers.cambiar.postMessage(Object.assign({{}}, r, {{ type: 'scope', id: {id} }})); window.__ts.flashPick({id})",
            id = js(id)
        ));
    }

    pub fn set_words(&mut self, id: &str, words: &str) {
        let pane = self.pane_mut();
        let original = pane.picks.iter().find(|p| p.id == id).map(|p| p.text.clone()).unwrap_or_default();
        let new = (words != original).then(|| words.to_string());
        pane.web.run(&format!("window.__ts.setPickText({}, {})", js(id), new.as_deref().map_or("null".into(), js)));
        pane.choices.edits.entry(id.to_string()).or_default().text = new;
    }

    pub fn set_hidden(&mut self, id: &str, hidden: bool) {
        let pane = self.pane_mut();
        pane.choices.edits.entry(id.to_string()).or_default().hidden = hidden;
        pane.web.run(&format!("window.__ts.setPickHidden({}, {hidden})", js(id)));
    }

    pub fn rescan(&self) { self.panes.iter().for_each(|p| p.web.run("window.__ts.rescan()")) }

    // Choosing fonts

    pub fn family(&self, id: &str) -> Option<&Family> {
        match id.strip_prefix("local:") {
            Some(name) => self.installed.iter().find(|f| f.name == name),
            None => self.google.iter().find(|f| f.name == id),
        }
    }
    pub fn chosen(&self, slot: &str) -> Option<&Family> { self.pane().choices.fonts.get(slot).and_then(|id| self.family(id)) }
    pub fn families(&self) -> &[Family] { if self.source == Source::Google { &self.google } else { &self.installed } }

    pub fn refilter(&mut self, cx: &mut Cx) {
        let query = self.search.trim().to_lowercase();
        self.filtered = self.families().iter().enumerate()
            .filter(|(_, f)| (self.category == Category::All || f.category == self.category) && f.name.to_lowercase().contains(&query))
            .map(|(i, _)| i).collect();
        self.load_previews(cx);
    }

    /// Fetches the names on screen, and a screen beyond, in their own typefaces.
    pub fn load_previews(&mut self, cx: &mut Cx) {
        if !self.font_list || self.source != Source::Google { return }
        let first = (cx.scroll_offset("fonts").y / FONT_ROW).max(0.0) as usize;
        let names: Vec<String> = self.filtered.iter().skip(first.saturating_sub(4)).take(44)
            .map(|i| self.google[*i].name.clone()).filter(|n| !self.asked.contains(n)).collect();
        for name in names {
            self.asked.insert(name.clone());
            let me = self.me();
            fonts::load_preview(cx, &name.clone(), move |path, cx| {
                if let (Some(path), true) = (path, me.is_alive(cx)) {
                    me.update(cx, |this, _| this.previews.insert(name, path));
                }
            });
        }
    }

    pub fn open_fonts(&mut self, cx: &mut Cx) {
        if self.slot().is_none() { return }
        self.font_list = true;
        self.refilter(cx);
        self.show_chosen(cx);
        cx.focus("fonts");
    }

    fn position(&self) -> Option<usize> {
        let id = self.pane().choices.fonts.get(&self.selected)?;
        self.filtered.iter().position(|i| self.families()[*i].id() == *id)
    }

    /// Keeps the chosen font's row in view.
    pub fn show_chosen(&mut self, cx: &mut Cx) {
        let Some(i) = self.position() else { return };
        let (top, view) = (i as f32 * FONT_ROW, cx.anchor("fonts").map_or(480.0, |r| r.h));
        let now = cx.scroll_offset("fonts").y;
        if top < now || top + FONT_ROW > now + view {
            cx.scroll_to("fonts", pt(0.0, (top - view / 2.0 + FONT_ROW / 2.0).max(0.0)), false);
        }
    }

    /// The previous or next font in the list, whether it's open or not.
    pub fn step_font(&mut self, step: isize, cx: &mut Cx) {
        if self.filtered.is_empty() || self.slot().is_none() { return }
        let last = self.filtered.len() as isize - 1;
        let i = self.position().map_or(if step > 0 { 0 } else { last }, |i| (i as isize + step).clamp(0, last));
        let id = self.families()[self.filtered[i as usize]].id();
        self.choose(Some(id), cx);
        if self.font_list {
            self.show_chosen(cx);
            self.load_previews(cx);
        }
    }

    pub fn choose(&mut self, font: Option<String>, cx: &mut Cx) {
        let (role, id) = (self.selected.clone(), self.active);
        if self.pane().choices.fonts.get(&role) == font.as_ref() { return }
        self.font_errors.remove(&role);
        let fonts = &mut self.pane_mut().choices.fonts;
        match font {
            Some(f) => { fonts.insert(role.clone(), f); }
            None => { fonts.remove(&role); }
        }
        self.sync(id, &role, cx);
        self.preload(&role, cx);
    }

    /// Fetches the fonts beside the chosen one, so stepping with the arrows feels instant.
    fn preload(&mut self, role: &str, cx: &mut Cx) {
        let Some(i) = self.position().filter(|_| self.source == Source::Google) else { return };
        let wanted = self.pane().slot(role).map(|s| s.variants).unwrap_or_default();
        for n in [Some(i + 1), i.checked_sub(1), Some(i + 2)].into_iter().flatten() {
            if let Some(f) = self.filtered.get(n).map(|i| self.google[*i].clone()) { fonts::load_faces(cx, &f, &wanted, |_, _| {}); }
        }
    }

    pub fn update_settings(&mut self, role: &str, change: impl FnOnce(&mut TypeSettings), cx: &mut Cx) {
        let id = self.active;
        change(self.pane_mut().choices.settings.entry(role.to_string()).or_default());
        self.sync(id, role, cx);
    }

    pub fn set_size(&mut self, slot: &Slot, px: f64, cx: &mut Cx) {
        let scale = px.clamp(4.0, 400.0) / slot.size.max(1.0);
        self.update_settings(&slot.id, |s| s.scale = scale, cx);
    }

    pub fn nudge_size(&mut self, step: f64, cx: &mut Cx) {
        if let Some(slot) = self.slot().filter(|s| !s.is_site()) {
            let now = slot.size * self.pane().choices.settings(&slot.id).scale;
            self.set_size(&slot, (now + step).round(), cx);
        }
    }

    // Restoring

    pub fn restore(&mut self, role: Option<&str>, cx: &mut Cx) {
        let id = self.active;
        self.undo.push((id, self.pane().choices.clone()));
        let mut next = self.pane().choices.clone();
        match role { Some(role) => next.forget(role), None => next = Choices::default() }
        self.apply(id, next, cx);
    }

    pub fn undo(&mut self, cx: &mut Cx) {
        if let Some((id, choices)) = self.undo.pop() { self.apply(id, choices, cx); }
    }

    /// Replaces a pane's choices, on the page too.
    fn apply(&mut self, id: u64, next: Choices, cx: &mut Cx) {
        let Some(pane) = self.find(id) else { return };
        let old = std::mem::replace(&mut pane.choices, next);
        let roles: Vec<String> = pane.all_slots().into_iter().map(|s| s.id)
            .filter(|r| old.changed(r) || pane.choices.changed(r)).collect();
        for role in &roles {
            let edit = pane.choices.edits.get(role).cloned().unwrap_or_default();
            if old.edits.get(role).cloned().unwrap_or_default() != edit {
                let words = edit.text.as_deref().map_or("null".into(), js);
                pane.web.run(&format!("window.__ts.setPickText({r}, {words}); window.__ts.setPickHidden({r}, {})", edit.hidden, r = js(role)));
            }
        }
        for role in roles {
            self.font_errors.remove(&role);
            self.sync(id, &role, cx);
        }
    }

    // Putting choices on the page

    /// Sends one kind of text's font and settings to a page, fetching the font first if needed.
    pub fn sync(&mut self, id: u64, role: &str, cx: &mut Cx) {
        let Some(pane) = self.panes.iter().find(|p| p.id == id) else { return };
        let font = pane.choices.fonts.get(role).cloned();
        let family = font.as_deref().and_then(|f| self.family(f)).cloned();
        let Some(family) = family.filter(|f| f.source == Source::Google) else { return self.configure(id, role, vec![]) };
        let variants = pane.slot(role).map(|s| s.variants).unwrap_or_default();
        let weight = pane.choices.settings(role).weight;
        let wanted = TypeSettings::wanted(&variants, weight);
        let files = format!("{}@{weight:?}", family.name);
        if pane.applied.get(role) == Some(&files) { return self.configure(id, role, vec![]) }
        let (page, role, me) = (pane.page, role.to_string(), self.me());
        self.busy = Some(family.name.clone());
        fonts::load_faces(cx, &family.clone(), &wanted, move |result, cx| {
            if !me.is_alive(cx) { return }
            me.update(cx, |this, _| {
                if this.busy.as_ref() == Some(&family.name) { this.busy = None; }
                // Another font was chosen, or another page opened, while this one loaded.
                let current = this.find(id).is_some_and(|p| p.page == page && p.choices.fonts.get(&role) == font.as_ref());
                if !current { return }
                match result {
                    Ok(faces) => {
                        this.configure(id, &role, faces);
                        if let Some(pane) = this.find(id) { pane.applied.insert(role, files); }
                    }
                    Err(e) => { this.font_errors.insert(role, format!("Couldn’t load {}. {e}", family.name)); }
                }
            })
        });
    }

    fn configure(&mut self, id: u64, role: &str, faces: Vec<Face>) {
        let Some(pane) = self.panes.iter().find(|p| p.id == id) else { return };
        let s = pane.choices.settings(role);
        let family = pane.choices.fonts.get(role).and_then(|f| self.family(f)).cloned();
        let Some(pane) = self.find(id) else { return };
        let mut name = String::new();
        let config = if family.is_none() && s.is_default() { "null".to_string() } else {
            let mut c = vec![format!("scale:{},tracking:{}", s.scale, s.tracking)];
            c.push(format!("generic:{}", js(family.as_ref().map_or("sans-serif", |f| f.category.css()))));
            if let Some(f) = &family {
                // Downloaded fonts get a name of their own, so they never meet the site's.
                name = if f.source == Source::Google { format!("__ts_{}", f.name) } else { f.name.clone() };
                c.push(format!("name:{}", js(&name)));
            }
            if let Some(v) = s.line_height { c.push(format!("lineHeight:{v}")); }
            if let Some(v) = s.weight { c.push(format!("weight:{v}")); }
            format!("{{{}}}", c.join(","))
        };
        let new: Vec<String> = faces.iter().filter(|f| pane.registered.insert(f.key.clone())).map(Face::js).collect();
        // Faces load asynchronously in the page: the count lets a later choice win.
        pane.web.run(&format!(
            "const role = {role}, seq = window.__cambiarSeq || (window.__cambiarSeq = {{}}), n = seq[role] = (seq[role] || 0) + 1;
             const go = () => {{ if (seq[role] === n) window.__ts.configure(role, {config}) }};
             const faces = [{}]; if (faces.length) window.__ts.addFaces({}, faces).then(go); else go()",
            new.join(","), js(&name), role = js(role)
        ));
    }

    // Styles a font lacks

    pub fn missing_note(&self, slot: &Slot, family: &Family) -> Option<String> {
        let wanted = TypeSettings::wanted(&slot.variants, self.pane().choices.settings(&slot.id).weight);
        let mut missing: Vec<Variant> = wanted.into_iter().filter(|v| !family.variants.contains(v)).collect();
        missing.sort();
        missing.dedup();
        let names: Vec<String> = missing.iter().map(|v| v.name()).collect();
        let list = match names.as_slice() {
            [] => return None,
            [one] => one.clone(),
            [most @ .., last] if names.len() <= 4 => format!("{} or {last}", most.join(", ")),
            _ => format!("{} or {} more", names[..3].join(", "), names.len() - 3),
        };
        let what = if slot.is_site() { "this page" } else { "this text" };
        Some(format!("{} has no {list}, which {what} uses. That text uses the closest style it has.", family.name))
    }

    // Code

    pub fn current_format(&self) -> Format { self.format.unwrap_or(Format::suggested(&self.pane().stack)) }
    pub fn changed(&self) -> bool { self.pane().all_slots().iter().any(|s| self.pane().choices.changed(&s.id)) }
    pub fn code(&self) -> String {
        let pane = self.pane();
        export::code(self.current_format(), &pane.all_slots(), &pane.choices, &pane.stack, &|id| self.family(id).cloned())
    }
    pub fn copy_code(&mut self, cx: &mut Cx) {
        pasteboard::general().set(&[pasteboard::Item::Text(&self.code())]);
        self.copied = true;
        self.copied_timer = Some(cx.after(Duration::from_secs(2), &self.me(), |this: &mut App, _| this.copied = false));
    }
}
