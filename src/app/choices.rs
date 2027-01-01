//! Choosing text and fonts, undoing it, and putting it all on the page.

use super::*;
use crate::fonts::Face;

impl App {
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
    /// Fonts were turned on or off on this Mac.
    pub fn installed_changed(&mut self, mut list: Vec<Family>, cx: &mut Cx) {
        if self.installed_ready { fonts::mark_late(&self.installed, &mut list); }
        if self.installed_ready && self.installed == list { return }
        let old = std::mem::replace(&mut self.installed, list);
        self.installed_ready = true;
        // Text set in a font that came, went or gained a style follows along.
        let mut affected = vec![];
        for pane in &self.panes {
            for (role, id) in &pane.choices.fonts {
                let Some(name) = id.strip_prefix("local:") else { continue };
                let before = old.iter().find(|f| f.name == name).map(|f| (f.late, &f.variants));
                if before != self.family(id).map(|f| (f.late, &f.variants)) { affected.push((pane.id, role.clone())); }
            }
        }
        for (id, role) in affected {
            self.font_errors.remove(&role);
            if let Some(pane) = self.find(id) { pane.applied.remove(&role); }
            self.sync(id, &role, cx);
        }
        self.refilter(cx);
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
        let Some(family) = family.filter(|f| f.source == Source::Google || f.late) else { return self.configure(id, role, vec![]) };
        let variants = pane.slot(role).map(|s| s.variants).unwrap_or_default();
        let weight = pane.choices.settings(role).weight;
        let wanted = TypeSettings::wanted(&variants, weight);
        let files = format!("{}@{weight:?}", family.id());
        if pane.applied.get(role) == Some(&files) { return self.configure(id, role, vec![]) }
        let (page, role, me) = (pane.page, role.to_string(), self.me());
        self.busy = Some(family.name.clone());
        let chosen = family.clone();
        let done = move |result: Result<Vec<Face>, String>, cx: &mut Cx| {
            if !me.is_alive(cx) { return }
            me.update(cx, |this, _| {
                if this.busy.as_ref() == Some(&family.name) { this.busy = None; }
                // Another font was chosen, or another page opened, while this one loaded.
                let current = this.find(id).is_some_and(|p| p.page == page && p.choices.fonts.get(&role) == font.as_ref());
                if !current { return }
                match result {
                    Ok(faces) => {
                        this.font_errors.remove(&role);
                        this.configure(id, &role, faces);
                        if let Some(pane) = this.find(id) { pane.applied.insert(role, files); }
                    }
                    Err(e) => { this.font_errors.insert(role, format!("Couldn’t load {}. {e}", family.name)); }
                }
            })
        };
        if chosen.late { fonts::load_installed(cx, &chosen, &wanted, done) } else { fonts::load_faces(cx, &chosen, &wanted, done) }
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
                name = f.page_name();
                c.push(format!("name:{}", js(&name)));
            }
            if let Some(v) = s.line_height { c.push(format!("lineHeight:{v}")); }
            if let Some(v) = s.weight { c.push(format!("weight:{v}")); }
            format!("{{{}}}", c.join(","))
        };
        let mut new: Vec<String> = faces.iter().filter(|f| pane.registered.insert(f.key.clone())).map(Face::js).collect();
        // In place before the page is told to use them: it runs what it's sent in order.
        if family.is_some_and(|f| f.late) && !new.is_empty() { pane.web.add_fonts(&name, &std::mem::take(&mut new)); }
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
}
