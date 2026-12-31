//! The right side: type settings, and the font list.

use super::*;

impl App {
    pub(super) fn inspector(&self, t: Theme, h: f32) -> Node {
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

    pub(super) fn fonts(&self, t: Theme, h: f32) -> Node {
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
