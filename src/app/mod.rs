//! One tab: its state, its panes and its panels. What it does is in the files beside this one, and
//! `ui` draws it.

mod capture;
mod choices;
mod pages;

use crate::export::{self, Format};
use crate::fonts;
use crate::mac;
use crate::model::*;
use crate::shot::Capture;
use crate::web::{WebState, WebView};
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

pub fn saved_widths() -> Vec<u32> { mac::saved_text("pageWidths").split(',').filter_map(|w| w.parse().ok()).collect() }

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
            // Fonts changed meanwhile, and a newer list got here first.
            if this.installed_ready { return }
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
        if !self.pane().state.url.is_empty() { self.address = self.pane().state.address(); }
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
        if let Some(path) = file_path(&s.url) { return path.rsplit('/').next().unwrap_or("Cambiar").to_string() }
        s.host()
    }

    pub fn owns(&self, pane: u64) -> bool { self.panes.iter().any(|p| p.id == pane) }

    fn ease(&mut self) { if !mac::still() { self.easing_until = Some(Instant::now() + Duration::from_millis(700)); } }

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
}
