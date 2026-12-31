//! The app's state and everything it does. `ui.rs` draws it.

use crate::export::{self, Format};
use crate::fonts::{self, Face};
use crate::model::*;
use crate::shot::{self, Capture, Kind};
use crate::web::{WebEvent, WebState, WebView};
use coffee::json::Value;
use coffee::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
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

/// Web views report by pane, so panes are numbered across every tab.
static NEXT_PANE: AtomicU64 = AtomicU64::new(1);

pub fn saved_widths() -> Vec<u32> { crate::welcome::saved_text("pageWidths").split(',').filter_map(|w| w.parse().ok()).collect() }

/// What ⌘Z takes back.
enum Undo {
    Restored(u64, Choices),
    /// The pane itself is kept, page and pairing intact.
    Removed { pane: Box<Pane>, at: usize, active: bool },
}

impl Pane {
    fn new() -> Pane {
        let id = NEXT_PANE.fetch_add(1, Ordering::Relaxed);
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

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum NoticeAction { EditAddress, Reload, ChooseSite, ShowInFinder(String) }

#[derive(Clone, PartialEq, Debug)]
pub struct Notice { pub message: String, pub problem: bool, pub action: Option<(&'static str, NoticeAction)> }

#[derive(Clone, PartialEq, Debug)]
pub enum Catalog { Loading, Ready, Failed(String) }

pub struct App {
    me: Option<Entity<App>>,
    /// Room under the toolbar for the tabs.
    pub strip: f32,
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
    /// The panels to bring back, left and right, after showing only the page.
    tucked: (bool, bool),
    /// The panels as last drawn, to ease from.
    drawn: (bool, bool),
    settle: Option<Timer>,
    drawn_in: Size,
    /// Page widths the user keeps in the widths menu.
    pub widths: Vec<u32>,
    /// The room for each page, as last drawn.
    pub room: f32,
    pub widths_open: Option<PopoverId>,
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
    pub code_shows_agent: bool,
    pub agent: usize,
    undo: Vec<Undo>,
    // Screenshots
    pub selecting_area: bool,
    pub area: Option<(Point, Point)>,
    capture: Option<Capture>,
    capture_limit: Option<Timer>,
    notice_timer: Option<Timer>,
    /// Pages ease to a new layout until then, but not as the window is resized.
    pub easing_until: Option<Instant>,
    pub favicons: HashMap<String, PathBuf>,
    last_scroll: Option<(u64, Instant)>,
}

impl App {
    pub fn new() -> App {
        let first = Pane::new();
        App {
            me: None,
            strip: 0.0,
            active: first.id,
            panes: vec![first],
            selected: "site".into(),
            address: String::new(),
            has_page: false,
            read_access: None,
            device: Device::Desktop,
            section: Section::Text,
            show_panel: true,
            show_inspector: true,
            tucked: (false, false),
            drawn: (true, true),
            settle: None,
            drawn_in: Size::default(),
            widths: saved_widths(),
            room: 0.0,
            widths_open: None,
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
            code_shows_agent: false,
            agent: 0,
            undo: vec![],
            selecting_area: false,
            area: None,
            capture: None,
            capture_limit: None,
            notice_timer: None,
            easing_until: None,
            favicons: HashMap::new(),
            last_scroll: None,
        }
    }

    /// A new tab beside `other`, with the font lists it already has.
    pub fn beside(other: &App) -> App {
        App {
            catalog: other.catalog.clone(),
            google: other.google.clone(),
            installed: other.installed.clone(),
            installed_ready: other.installed_ready,
            previews: other.previews.clone(),
            asked: other.previews.keys().cloned().collect(),
            favicons: other.favicons.clone(),
            show_panel: other.show_panel,
            show_inspector: other.show_inspector,
            tucked: other.tucked,
            drawn: (other.show_panel, other.show_inspector),
            ..App::new()
        }
    }

    pub fn start(&mut self, me: Entity<App>, cx: &mut Cx) {
        self.me = Some(me);
        for site in crate::ui::SUGGESTED.iter().filter(|s| !self.favicons.contains_key(**s)) {
            fonts::load_favicon(cx, site, move |path, cx| {
                if let (Some(path), true) = (path, me.is_alive(cx)) { me.update(cx, |this, _| this.favicons.insert(site.to_string(), path)); }
            });
        }
        if self.catalog == Catalog::Ready { self.refilter(cx) } else { self.load_fonts(cx) }
        if self.installed_ready { return }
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
            self.ease();
            self.panes.retain(|p| p.id == keep);
            self.tell_compare();
        } else {
            self.add_pane();
        }
    }

    /// Another pane with the same page, starting from the active one's choices.
    pub fn add_pane(&mut self) {
        if self.panes.len() >= MAX_PANES || !self.has_page { return }
        let mut pane = Pane::new();
        self.ease();
        // What was picked belongs to the other page's elements.
        pane.choices = self.pane().choices.clone();
        for pick in &self.pane().picks { pane.choices.forget(&pick.id); }
        pane.web.set_phone(self.device.is_phone());
        pane.web.load(&self.pane().state.url, self.access(&self.pane().state.url).as_deref());
        self.active = pane.id;
        self.selected = "site".into();
        self.panes.push(pane);
        self.tell_compare();
    }

    pub fn remove_pane(&mut self, id: u64) {
        if !self.comparing() { return }
        let i = self.panes.iter().position(|p| p.id == id).unwrap_or(0);
        self.ease();
        let pane = Box::new(self.panes.remove(i));
        self.undo.push(Undo::Removed { pane, at: i, active: self.active == id });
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
                problem: true,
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
                    problem: true,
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
            self.notice = Some(Notice { problem: true, message: format!("“{name}” isn’t there."), action: Some(("Choose Again…", NoticeAction::ChooseSite)) });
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
            NoticeAction::ShowInFinder(path) => shot::show_in_finder(&path),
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
        self.ease();
        self.device = device;
        // The phone's user agent applies from the next load; the page reflows to the width now.
        for p in &self.panes { p.web.set_phone(device.is_phone()); }
    }

    /// The width pages are laid out at, given the room there is for each.
    pub fn page_width(&self, room: f32) -> u32 { self.device.viewport(self.comparing()).unwrap_or(room).round() as u32 }

    /// The list of page widths, under its arrow; `custom` goes straight to typing one.
    pub fn open_widths(&mut self, custom: bool, cx: &mut Cx) {
        // A click on the arrow while the list is open closes it, and it's still on its way out.
        if self.widths_open.is_some() { return }
        self.widths = saved_widths();
        let Some(anchor) = cx.anchor("widths") else { return };
        let list = cx.new(crate::widths::Widths::new(self.me(), custom || (matches!(self.device, Device::Custom(_)) && !self.listed())));
        let id = cx.popover(Popover::new(anchor, Edge::Bottom), list);
        list.update(cx, |list, _| list.id = Some(id));
        self.widths_open = Some(id);
        cx.on_popover_closed(id, &self.me(), move |this: &mut App, _| if this.widths_open == Some(id) { this.widths_open = None });
    }

    /// Whether the width in use is one in the list.
    pub fn listed(&self) -> bool {
        let now = self.page_width(self.room);
        self.widths.contains(&now) || WIDTHS.iter().any(|sizes| sizes.iter().any(|s| s.1 == now))
    }

    /// Keeps a width in the menu, or takes it out.
    pub fn keep_width(&mut self, width: u32, keep: bool) {
        // Another tab may have changed the list.
        self.widths = saved_widths();
        self.widths.retain(|w| *w != width);
        if keep { self.widths.push(width); }
        self.widths.sort();
        let list: Vec<String> = self.widths.iter().map(u32::to_string).collect();
        crate::welcome::save_text("pageWidths", &list.join(","));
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
                if let Some(token) = self.capture.as_ref().filter(|c| c.pane == id).map(|c| c.token) {
                    self.end_capture(token, Err("The page changed while it was being captured.".into()), cx);
                }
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
                        problem: true,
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
                // What was picked is styled on the right, even if only the page was showing.
                (self.section, self.show_panel, self.show_inspector) = (Section::Text, true, true);
            }
            "shot" => self.screen_ready(id, m, cx),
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
        if on { (self.section, self.show_panel, self.selecting_area) = (Section::Text, true, false); }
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
        self.undo.push(Undo::Restored(id, self.pane().choices.clone()));
        let mut next = self.pane().choices.clone();
        match role { Some(role) => next.forget(role), None => next = Choices::default() }
        self.apply(id, next, cx);
    }

    pub fn undo(&mut self, cx: &mut Cx) {
        match self.undo.pop() {
            Some(Undo::Restored(id, choices)) => self.apply(id, choices, cx),
            Some(Undo::Removed { pane, at, active }) if self.panes.len() < MAX_PANES => {
                self.ease();
                let id = pane.id;
                // The others may have moved on to another page since.
                pane.web.set_phone(self.device.is_phone());
                let url = self.panes[0].state.url.clone();
                if !url.is_empty() && pane.state.url != url { pane.web.load(&url, self.access(&url).as_deref()); }
                self.panes.insert(at.min(self.panes.len()), *pane);
                if active { self.activate(id); }
                self.tell_compare();
            }
            _ => {}
        }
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

    pub fn missing(&self, slot: &Slot, family: &Family) -> Vec<Variant> {
        let wanted = TypeSettings::wanted(&slot.variants, self.pane().choices.settings(&slot.id).weight);
        let mut missing: Vec<Variant> = wanted.into_iter().filter(|v| !family.variants.contains(v)).collect();
        missing.sort();
        missing.dedup();
        missing
    }

    pub fn missing_note(&self, slot: &Slot, family: &Family) -> Option<String> {
        let missing = self.missing(slot, family);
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
    pub fn code(&self) -> String { self.code_as(self.current_format()) }
    pub fn code_as(&self, format: Format) -> String {
        if !self.changed() { return "Nothing changed yet.".into() }
        let pane = self.pane();
        export::code(format, &pane.all_slots(), &pane.choices, &pane.stack, &|id| self.family(id).cloned())
    }
    pub fn copy_code(&mut self, cx: &mut Cx) { self.copy(&self.code(), cx) }
    pub fn copy(&mut self, words: &str, cx: &mut Cx) {
        pasteboard::general().set(&[pasteboard::Item::Text(words)]);
        self.copied = true;
        self.copied_timer = Some(cx.after(Duration::from_secs(2), &self.me(), |this: &mut App, _| this.copied = false));
    }

    // The tab

    /// What the tab is called: the page's title, its site, or its file.
    pub fn title(&self) -> String {
        let s = &self.panes[0].state;
        if !s.title.is_empty() { return s.title.clone() }
        if s.url.is_empty() { return "New Tab".into() }
        if let Some(path) = s.url.strip_prefix("file://") { return path.rsplit('/').next().unwrap_or("Cambiar").to_string() }
        s.host()
    }

    pub fn owns(&self, pane: u64) -> bool { self.panes.iter().any(|p| p.id == pane) }

    fn ease(&mut self) { if !crate::welcome::still() { self.easing_until = Some(Instant::now() + Duration::from_millis(700)); } }

    /// Keys with nothing else to go to. False if this one isn't used.
    pub fn key(&mut self, chord: &str, cx: &mut Cx) -> bool {
        match chord {
            "up" if self.font_list => self.step_font(-1, cx),
            "down" if self.font_list => self.step_font(1, cx),
            "enter" if self.font_list => self.font_list = false,
            "escape" if self.selecting_area => (self.selecting_area, self.area) = (false, None),
            "escape" if self.picking => self.set_picking(false),
            "escape" if self.font_list => self.font_list = false,
            "escape" => cx.blur(),
            "cmd-z" => self.undo(cx),
            _ => return false,
        }
        true
    }

    // Panels

    pub fn only_page(&self) -> bool { !self.show_panel && !self.show_inspector }

    /// Hides everything around the page, or brings back what was there. A panel that came back by
    /// itself in between doesn't make this forget the other one.
    pub fn toggle_only_page(&mut self) {
        if self.only_page() {
            let back = std::mem::take(&mut self.tucked);
            (self.show_panel, self.show_inspector) = if back == (false, false) { (true, true) } else { back };
        } else {
            self.tucked = (self.show_panel || self.tucked.0, self.show_inspector || self.tucked.1);
            (self.show_panel, self.show_inspector) = (false, false);
        }
    }
    /// Whether things are easing to a new layout. However a panel was shown or hidden, it starts
    /// here; one on its way out stays drawn until it's gone.
    pub fn easing(&mut self, cx: &mut Cx) -> bool {
        let shown = (self.show_panel, self.show_inspector);
        if std::mem::replace(&mut self.drawn, shown) != shown {
            self.ease();
            self.settle = Some(cx.after(Duration::from_millis(720), &self.me(), |this: &mut App, _| this.easing_until = None));
        }
        self.easing_until.is_some_and(|until| Instant::now() < until)
    }

    /// How things move this time. Coffee eases only from places it saw while there was a transition,
    /// so at rest there's one too short to see; none at all while the window is resized.
    pub fn motion(&mut self, window: Size, cx: &mut Cx) -> (bool, Spring) {
        let resized = std::mem::replace(&mut self.drawn_in, window) != window;
        let easing = self.easing(cx);
        (easing, if easing { Spring { duration: 0.42, damping: 1.0 } } else if resized { Spring::NONE } else { Spring { duration: 0.001, damping: 1.0 } })
    }
    pub fn toggle_panel(&mut self) { self.show_panel ^= true; self.tucked.0 = false; }
    pub fn toggle_inspector(&mut self) { self.show_inspector ^= true; self.tucked.1 = false; }

    // Screenshots, of the active pairing

    pub fn screenshot(&mut self, kind: Kind, cx: &mut Cx) {
        if !self.has_page || self.failure.is_some() || self.capture.is_some() { return }
        match kind {
            Kind::Area => {
                self.set_picking(false);
                (self.selecting_area, self.area) = (true, None);
            }
            Kind::VisibleArea => self.shoot(None, cx),
            Kind::EntirePage => {
                static TOKEN: AtomicU64 = AtomicU64::new(1);
                let token = TOKEN.fetch_add(1, Ordering::Relaxed);
                self.capture = Some(Capture { token, pane: self.active, viewport: 0.0, total: 0.0, shots: vec![] });
                self.pane().web.run(&shot::begin_script(token));
                // A page that stops answering, or navigates away, doesn't leave this hanging.
                self.capture_limit = Some(cx.after(Duration::from_secs(90), &self.me(), move |this: &mut App, cx| this.end_capture(token, Err("The page took too long.".into()), cx)));
            }
        }
    }

    pub fn capturing(&self) -> bool { self.capture.is_some() }

    /// A dragged-out area, in the page's points on screen.
    pub fn shoot_area(&mut self, cx: &mut Cx) {
        let Some((a, b)) = self.area.take() else { return };
        let r = Rect::new(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs());
        if r.w < 4.0 || r.h < 4.0 { return }
        self.selecting_area = false;
        self.shoot(Some(r), cx);
    }

    fn shoot(&mut self, rect: Option<Rect>, _: &mut Cx) {
        let me = self.me();
        shot::snapshot(self.pane().web.view(), rect, move |result, cx| {
            if me.is_alive(cx) { me.update(cx, |this, cx| this.save_picture(result, cx)); }
        });
    }

    /// The page has scrolled to the next screen of a whole-page screenshot.
    fn screen_ready(&mut self, id: u64, m: &Value, _: &mut Cx) {
        let (token, y) = (number(m, "token").unwrap_or(0.0) as u64, number(m, "y").unwrap_or(0.0));
        let Some(c) = self.capture.as_mut().filter(|c| c.token == token && c.pane == id) else { return };
        (c.viewport, c.total) = (number(m, "viewport").unwrap_or(1.0).max(1.0), number(m, "total").unwrap_or(1.0));
        let me = self.me();
        let Some(web) = self.find(id).map(|p| p.web.view()) else { return };
        shot::snapshot(web, None, move |result, cx| {
            if !me.is_alive(cx) { return }
            me.update(cx, |this, cx| {
                let Some(c) = this.capture.as_mut().filter(|c| c.token == token) else { return };
                let image = match result { Ok(image) => image, Err(e) => return this.end_capture(token, Err(e), cx) };
                // At the bottom, the page can't scroll any further.
                let stuck = c.shots.last().is_some_and(|(last, _)| y <= *last + 0.5);
                if !stuck { c.shots.push((y, image)); }
                if stuck || y + c.viewport >= c.total - 1.0 {
                    let picture = shot::stitch(c);
                    return this.end_capture(token, picture, cx);
                }
                let (next, first, total) = (y + c.viewport, c.shots.len() == 1, c.total);
                if let Some(p) = this.find(id) { p.web.run(&shot::next_script(token, next, first, total)); }
            });
        });
    }

    fn end_capture(&mut self, token: u64, result: Result<shot::Image, String>, cx: &mut Cx) {
        let Some(c) = self.capture.take_if(|c| c.token == token) else { return };
        self.capture_limit = None;
        if let Some(p) = self.find(c.pane) { p.web.run(shot::END_SCRIPT); }
        self.save_picture(result, cx);
    }

    fn save_picture(&mut self, result: Result<shot::Image, String>, cx: &mut Cx) {
        let png = match result.and_then(|image| shot::png(&image).ok_or("The picture couldn’t be made into a PNG.".into())) {
            Ok(png) => png,
            Err(e) => return self.alert("Couldn’t Take the Screenshot", &e, cx),
        };
        // For checking the app without a panel.
        if let Some(path) = std::env::var_os("CAMBIAR_CAPTURE_OUT") { let _ = std::fs::write(path, &png); return }
        let host = self.pane().state.host();
        let name = format!("{} {}.png", if host.is_empty() { "Cambiar" } else { &host }, shot::stamp());
        let desktop = format!("{}/Desktop", std::env::var("HOME").unwrap_or_default());
        cx.save_panel(SavePanel::new().name(&name).types(&["png"]).directory(desktop).sheet(), &self.me(), move |this: &mut App, e, cx| {
            let Some(path) = e.paths.first() else { return };
            match std::fs::write(path, &png) {
                Ok(()) => {
                    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                    this.notice = Some(Notice {
                        message: format!("Saved “{name}”"),
                        problem: false,
                        action: Some(("Show in Finder", NoticeAction::ShowInFinder(path.to_string_lossy().to_string()))),
                    });
                    this.notice_timer = Some(cx.after(Duration::from_secs(5), &this.me(), |this: &mut App, _| if this.notice.as_ref().is_some_and(|n| !n.problem) { this.notice = None }));
                }
                Err(e) => this.alert("Couldn’t Save the Screenshot", &e.to_string(), cx),
            }
        });
    }

    fn alert(&self, title: &str, why: &str, cx: &mut Cx) {
        cx.alert(Alert::new(title).message(why).button("OK"), &self.me(), |_: &mut App, _, _| {});
    }
}
