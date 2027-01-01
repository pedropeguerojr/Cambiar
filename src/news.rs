//! What's New, shown once after an update that has something to show. People new to Cambiar get the
//! welcome instead. Help ▸ What's New in Cambiar shows it again.

use crate::mac::{self, still};
use crate::ui::Theme;
use crate::welcome::{self, stage, window, words};
use coffee::*;
use std::time::Duration;

/// The version this is the news of. Change it along with the page, and only when there is news: a
/// release that leaves it alone shows nothing to those who have seen it.
const NEWS: &str = "1.0.1";
const SEEN: &str = "newsSeen";

/// The fonts in the picture's font manager. They ship with every Mac.
const FONTS: [&str; 3] = ["Didot", "Rockwell", "Marker Felt"];
/// A row in the picture's list of installed fonts: three fit.
const ROW: f32 = 30.0;

pub struct News {
    sheet: Option<WindowId>,
    /// The font that's turned on in the picture, if one is.
    on: Option<usize>,
    /// The font Cambiar shows. It follows a beat later.
    shown: Option<usize>,
    /// The next one to turn on by itself.
    next: usize,
    /// Whether someone has used a switch, which stops them moving on their own.
    touched: bool,
    ease: Spring,
}

/// Whether to show it at launch.
pub fn due() -> bool { is_due(welcome::seen(), &mac::saved_text(SEEN)) }

fn is_due(welcomed: bool, seen: &str) -> bool { welcomed && seen != NEWS }

/// Nothing is news to someone who just arrived.
pub fn skip() { mac::save_text(SEEN, NEWS) }

impl News {
    pub fn new() -> News {
        // With motion reduced it stays on the finished picture.
        let on = still().then_some(0);
        News { sheet: None, on, shown: on, next: 0, touched: false, ease: if still() { Spring::NONE } else { Spring { duration: 0.5, damping: 1.0 } } }
    }

    pub fn start(&mut self, me: Entity<News>, sheet: WindowId, cx: &mut Cx) {
        self.sheet = Some(sheet);
        if still() { return }
        cx.after(Duration::from_millis(900), &me, |this: &mut News, cx| this.play(cx)).detach();
        cx.every(Duration::from_millis(2400), &me, |this: &mut News, cx| this.play(cx)).detach();
    }

    /// Turns the next font on, or the one that's on back off.
    fn play(&mut self, cx: &mut Cx) {
        if self.touched { return }
        if self.on.is_some() { return self.turn(None, cx) }
        self.turn(Some(self.next), cx);
        self.next = (self.next + 1) % FONTS.len();
    }

    fn turn(&mut self, to: Option<usize>, cx: &mut Cx) {
        self.on = to;
        cx.after(Duration::from_millis(350), &cx.entity::<News>(), move |this: &mut News, _| if this.on == to { this.shown = to }).detach();
    }

    fn finish(&mut self, cx: &mut Cx) {
        skip();
        if let Some(sheet) = self.sheet { cx.close_window(sheet); }
    }

    /// A font manager, with a switch for each font.
    fn manager(&self, t: Theme) -> Node {
        window(t, 236.0, 222.0).child(row().h(46).px(18).items_center().child(text("Your Font Manager").size(13).weight(600).color(t.text)))
            .child(row().h(1).w_full().bg(t.line))
            .child(col().pt(14).children(FONTS.iter().enumerate().map(|(i, font)| {
                let on = self.on == Some(i);
                row().key(format!("switch-{i}")).h(48).px(18).items_center().label(font).ax(Role::Checkbox).ax_selected(on)
                    .on_click(move |this: &mut News, _, cx| {
                        this.touched = true;
                        let to = (this.on != Some(i)).then_some(i);
                        this.turn(to, cx);
                    })
                    .child(text(font).size(17).font(Font::family(font)).color(if on { t.text } else { t.dim })).child(spacer())
                    .child(stack().w(36).h(22).rounded_full().bg(if on { t.accent } else { t.line }).transition(self.ease)
                        .child(row().key(format!("knob-{i}")).absolute().left(2).top(2).w(18).h(18).rounded_full().bg(rgb(0xffffff))
                            .offset(if on { 14.0 } else { 0.0 }, 0.0).transition(self.ease)))
            })))
    }

    /// Cambiar: a page over the list of installed fonts, where the new one turns up.
    fn cambiar(&self, t: Theme) -> Node {
        let layer = |key: String, on: bool, content: Node| content.key(key).absolute().left(0).top(0)
            .opacity(if on { 1.0 } else { 0.0 }).content_blur(if on { 0.0 } else { 6.0 }).transition(self.ease);
        let headline = |font: Option<&'static str>| {
            let line = text("Good Morning").size(38).color(t.text);
            row().w(308).h(96).items_center().justify_center().child(match font { Some(font) => line.font(Font::family(font)), None => line })
        };
        let name = |font: &'static str, color: Color| row().w(284).h(ROW).px(10).items_center()
            .child(text(font).size(16).font(Font::family(font)).color(color));
        let here = self.shown.is_some();
        window(t, 310.0, 222.0).clip()
            .child(stack().w(308).h(96).child(layer("plain".into(), !here, headline(None)))
                .children(FONTS.iter().enumerate().map(|(i, font)| layer(format!("head-{i}"), self.shown == Some(i), headline(Some(font))))))
            .child(col().w_full().h(126).bg(t.group).border_t(1, t.line).px(12).pt(8)
                .child(row().h(24).px(10).items_center().child(text("Installed").size(11).weight(600).color(t.dim)))
                .child(stack().w(284).h(90)
                    .child(stack().key("new").absolute().left(0).top(0).w(284).h(ROW).rounded(8).bg(t.accent)
                        .opacity(if here { 1.0 } else { 0.0 }).transition(self.ease)
                        .children(FONTS.iter().enumerate().map(|(i, font)| layer(format!("new-{i}"), self.shown == Some(i), name(font, rgb(0xffffff))))))
                    // The ones already there make room.
                    .child(col().key("others").absolute().left(0).top(0).offset(0.0, if here { ROW } else { 0.0 }).transition(self.ease)
                        .child(name("Avenir Next", t.text)).child(name("Baskerville", t.text)))))
    }
}

impl View for News {
    fn render(&mut self, cx: &mut Cx) -> Node {
        let t = Theme::of(cx);
        col().size_full().bg(t.card)
            .on_key("escape", |this: &mut News, _, cx| this.finish(cx))
            .on_key("enter", |this: &mut News, _, cx| this.finish(cx))
            .child(col().grow().w_full().items_center()
                .child(stage(t, col().pt(30).gap(20).items_center()
                    .child(text("What’s New in Cambiar").size(15).weight(600).color(t.dim))
                    .child(row().gap(20).child(self.manager(t)).child(self.cambiar(t)))))
                .child(words(t, "Turn On a Font, Use It Right Away", "Fonts from your font manager now appear under Installed while Cambiar is open. Turn one off, and the original comes back.")))
            .child(row().p(20).justify_center().child(native::default_button("Continue").key("continue").on_change(|this: &mut News, _, cx| this.finish(cx))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_those_updating_see_it_and_only_once() {
        assert!(is_due(true, ""), "1.0.0 kept no record of the news");
        assert!(is_due(true, "0.9"));
        assert!(!is_due(true, NEWS));
        assert!(!is_due(false, ""), "new here: the welcome comes first");
    }
}
