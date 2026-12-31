//! The page or pages, and what floats over them.

use super::*;
use crate::web;

impl App {
    pub(super) fn browser(&self, t: Theme, w: f32, h: f32, glide: Spring) -> Node {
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
}
