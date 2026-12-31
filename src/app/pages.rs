//! Opening and moving between pages, and what the pages report back.

use super::*;
use crate::shot;
use crate::web::WebEvent;
use coffee::json::Value;

impl App {
    pub(super) fn access(&self, url: &str) -> Option<String> { if url.starts_with("file://") || url.starts_with('/') { self.read_access.clone() } else { None } }

    pub fn load(&mut self, input: &str, cx: &mut Cx) {
        let input = input.trim().to_string();
        if input.is_empty() { return }
        self.notice = None;
        self.failure = None;
        if input.starts_with('/') || input.starts_with('~') || input.starts_with("file://") {
            let path = file_path(&input).unwrap_or(input);
            let path = match path.strip_prefix('~') {
                Some(rest) => format!("{}{rest}", std::env::var("HOME").unwrap_or_default()),
                None => path,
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
        mac::save_text("pageWidths", &list.join(","));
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
                    self.address = self.pane().state.address();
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
                let Some(mut slot) = m.get("pick").and_then(Slot::pick) else { return };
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
        pane.slots = list("roles").iter().filter_map(Slot::role).collect();
        pane.levels = list("levels").iter().filter_map(|d| Some(Level {
            key: optional(d, "key").filter(|k| is_level(k))?,
            role: optional(d, "role").unwrap_or("head".into()),
            name: string(d, "name"),
            count: int(d, "count", 0),
            size: number(d, "size").unwrap_or(0.0),
        })).collect();
        if let Some(s) = m.get("stack") {
            pane.stack = SiteStack {
                tailwind: int(s, "tailwind", 0).clamp(0, 4),
                next: flag(s, "next"),
                next_font: flag(s, "nextFont"),
                head_var: variable(s, "headVar"),
                body_var: variable(s, "bodyVar"),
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
}
