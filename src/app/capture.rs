//! Screenshots of the active pairing.

use super::*;
use crate::shot::{self, Kind};
use coffee::json::Value;

impl App {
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
    pub(super) fn screen_ready(&mut self, id: u64, m: &Value, _: &mut Cx) {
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

    pub(super) fn end_capture(&mut self, token: u64, result: Result<shot::Image, String>, cx: &mut Cx) {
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
