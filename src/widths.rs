//! The list of page widths under the toolbar's arrow: common devices, the user's own, and Custom,
//! which opens a field to type one.

use crate::app::App;
use crate::model::{Device, WIDTHS};
use crate::ui::Theme;
use coffee::*;

pub struct Widths { app: Entity<App>, pub id: Option<PopoverId>, custom: bool, focused: bool, typed: Option<String> }

impl Widths {
    pub fn new(app: Entity<App>, custom: bool) -> Widths { Widths { app, id: None, custom, focused: false, typed: None } }

    fn close(&self, cx: &mut Cx) {
        // It fades for a moment; the arrow can open another meanwhile.
        self.app.update(cx, |app, _| app.widths_open = None);
        if let Some(id) = self.id { cx.close_popover(id); }
    }

    /// Uses the width in the field, moved by `step`, and gives it back.
    fn apply(&mut self, step: i64, cx: &mut Cx) -> u32 {
        let app = self.app.read(cx);
        let now = app.page_width(app.room);
        let typed = self.typed.take().and_then(|t| t.trim().trim_end_matches("px").trim().parse::<f64>().ok()).map_or(now as i64, |w| w.round() as i64);
        let width = (typed + step).clamp(240, 3840) as u32;
        if width != now { self.app.update(cx, |app, _| app.set_device(Device::of_width(width))); }
        width
    }

    fn choose(&self, device: Device, cx: &mut Cx) {
        self.app.update(cx, |app, _| app.set_device(device));
        self.close(cx);
    }
}

fn line(t: Theme, key: String, on: bool, name: &str, detail: String) -> Node {
    row().key(key).h(26).px(8).gap(6).items_center().rounded(6).ax(Role::Button).ax_selected(on).label(name).hover(move |n| n.bg(t.fill))
        .child(row().w(14).shrink(0.0).child(on.then(|| symbol("checkmark").size(11).weight(700).color(t.accent))))
        .child(text(name).color(t.text).truncate().grow())
        .child(text(detail).size(12).font(Font::TABULAR).color(t.dim))
}

impl View for Widths {
    fn render(&mut self, cx: &mut Cx) -> Node {
        let t = Theme::of(cx);
        // Its tab may be closed from the keyboard while this is open.
        if !self.app.is_alive(cx) { return row(); }
        let app = self.app.read(cx);
        let (device, now, listed, own) = (app.device, app.page_width(app.room), app.listed(), app.widths.clone());
        let rule = || row().h(1).mx(8).my(5).shrink(0.0).bg(t.line);
        let pick = |name: &str, width: u32| {
            let d = Device::of_width(width);
            line(t, format!("width-{width}"), device == d, name, width.to_string()).on_click(move |this: &mut Widths, _, cx| this.choose(d, cx))
        };
        let mut list = col().w(236).self_start().p(6)
            .on_key("escape", |this: &mut Widths, _, cx| this.close(cx))
            .child(line(t, "width-fill".into(), device == Device::Desktop, "Fill the Window", String::new()).on_click(|this: &mut Widths, _, cx| this.choose(Device::Desktop, cx)));
        for sizes in WIDTHS {
            list = list.child(rule()).children(sizes.iter().map(|(name, width)| pick(name, *width)));
        }
        if !own.is_empty() {
            list = list.child(rule()).children(own.iter().map(|width| {
                let width = *width;
                pick("My Width", width).child(row().key(format!("forget-{width}")).w(18).h(18).items_center().justify_center().rounded_full().ax(Role::Button)
                    .label(format!("Remove {width}")).tooltip("Remove from this list").hover(move |n| n.bg(t.line))
                    .child(symbol("xmark").size(8).weight(700).color(t.dim))
                    .on_click(move |this: &mut Widths, _, cx| this.app.update(cx, |app, _| app.keep_width(width, false))))
            }));
        }
        list = list.child(rule());
        let custom = matches!(device, Device::Custom(_)) && !listed;
        if !self.custom {
            return list.child(line(t, "custom".into(), custom, "Custom…", String::new()).on_click(|this: &mut Widths, _, _| this.custom = true));
        }
        if !std::mem::replace(&mut self.focused, true) {
            // The field has to be on screen before it can take the keyboard.
            cx.after(std::time::Duration::from_millis(60), &cx.entity::<Widths>(), |_: &mut Widths, cx| cx.focus("width")).detach();
        }
        let can_save = !listed || self.typed.is_some();
        list.child(row().h(32).px(8).gap(6).items_center()
            .child(row().w(14).shrink(0.0).child(custom.then(|| symbol("checkmark").size(11).weight(700).color(t.accent))))
            .child(text("Custom").color(t.text).grow())
            .child(row().w(62).h(24).px(7).items_center().rounded(6).bg(t.card).border(1, t.line).tooltip("240 to 3840. ↑ and ↓ nudge it")
                .child(input(self.typed.as_deref().unwrap_or(&now.to_string())).key("width").label("Page Width").grow().h(17).size(13).font(Font::TABULAR).color(t.text)
                    .on_change(|this: &mut Widths, e, _| this.typed = Some(e.text.to_string()))
                    .on_key("enter", |this: &mut Widths, _, cx| { this.apply(0, cx); })
                    .on_key("up", |this: &mut Widths, _, cx| { this.apply(1, cx); })
                    .on_key("down", |this: &mut Widths, _, cx| { this.apply(-1, cx); })))
            .child(row().key("save-width").h(24).px(10).items_center().rounded(6).bg(t.fill).label("Save").ax(Role::Button).tooltip("Keep this width in the list")
                .child(text("Save").size(12).weight(500).color(if can_save { t.text } else { t.faint }))
                .when(can_save, |n| n.hover(move |n| n.bg(t.line)).on_click(|this: &mut Widths, _, cx| {
                    let width = this.apply(0, cx);
                    this.app.update(cx, |app, _| if !app.listed() { app.keep_width(width, true) });
                }))))
    }
}
