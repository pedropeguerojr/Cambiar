//! A short welcome shown on first launch: four pages, each showing one idea, with Skip on every
//! page. Help ▸ Welcome to Cambiar shows it again.

use crate::ui::Theme;
use coffee::sys::{nsstring, string_from};
use coffee::sys::objc::{send, Id};
use coffee::*;
use std::time::Duration;

/// Fonts that ship with every Mac, so the demos never wait on a download.
const FONTS: [&str; 8] = ["Avenir Next", "Didot", "Futura", "Baskerville", "Rockwell", "Gill Sans", "American Typewriter", "Optima"];
const PAGES: usize = 4;
const SEEN: &str = "didShowWelcome";

pub struct Welcome {
    sheet: Option<WindowId>,
    page: usize,
    /// Which way the page is coming in from, while it is.
    entering: f32,
    font: usize,
    sample: usize,
    tried: bool,
}

fn defaults() -> Id {
    // SAFETY: a class method without arguments.
    unsafe { class!("NSUserDefaults").send(sel!("standardUserDefaults"), ()) }
}
pub fn seen() -> bool {
    // SAFETY: NSUserDefaults with its documented types.
    unsafe { send(defaults(), sel!("boolForKey:"), (nsstring(SEEN),)) }
}
pub fn saved_text(key: &str) -> String {
    // SAFETY: NSUserDefaults with its documented types.
    unsafe { let s: Id = send(defaults(), sel!("stringForKey:"), (nsstring(key),)); if s.is_null() { String::new() } else { string_from(s) } }
}
pub fn save_text(key: &str, text: &str) {
    // SAFETY: as above.
    unsafe { let _: () = send(defaults(), sel!("setObject:forKey:"), (nsstring(text), nsstring(key))); }
}
pub fn still() -> bool {
    // SAFETY: NSWorkspace with its documented types.
    unsafe {
        let workspace: Id = class!("NSWorkspace").send(sel!("sharedWorkspace"), ());
        send(workspace, sel!("accessibilityDisplayShouldReduceMotion"), ())
    }
}

impl Welcome {
    pub fn new() -> Welcome { Welcome { sheet: None, page: 0, entering: 0.0, font: 0, sample: 0, tried: false } }

    pub fn start(&mut self, me: Entity<Welcome>, sheet: WindowId, cx: &mut Cx) {
        self.sheet = Some(sheet);
        // The first page's headline changes font on its own, unless motion is reduced.
        if !still() {
            cx.every(Duration::from_millis(1600), &me, |this: &mut Welcome, _| if this.page == 0 { this.font = (this.font + 1) % FONTS.len() }).detach();
        }
    }

    fn go(&mut self, page: usize, cx: &mut Cx) {
        if page == self.page { return }
        self.entering = if still() { 0.0 } else if page > self.page { 1.0 } else { -1.0 };
        self.page = page;
        cx.after(Duration::from_millis(20), &cx.entity::<Welcome>(), |this: &mut Welcome, _| this.entering = 0.0).detach();
    }

    fn next(&mut self, cx: &mut Cx) { if self.page + 1 == PAGES { self.finish(cx) } else { self.go(self.page + 1, cx) } }

    fn finish(&mut self, cx: &mut Cx) {
        // SAFETY: NSUserDefaults with its documented types.
        unsafe { let _: () = send(defaults(), sel!("setBool:forKey:"), (true, nsstring(SEEN))); }
        if let Some(sheet) = self.sheet { cx.close_window(sheet); }
    }

    fn step(&mut self, by: usize) {
        self.tried = true;
        self.sample = (self.sample + by) % FONTS.len();
    }
}

impl View for Welcome {
    fn render(&mut self, cx: &mut Cx) -> Node {
        let t = Theme::of(cx);
        let page = match self.page { 0 => self.hello(t), 1 => scope(t), 2 => self.keys(t), _ => ship(t) };
        let last = self.page + 1 == PAGES;
        let dots = row().gap(3).children((0..PAGES).map(|i| {
            row().key(format!("dot-{i}")).p(4).label(format!("Page {} of {PAGES}", i + 1)).ax(Role::Button).ax_selected(i == self.page)
                .on_click(move |this: &mut Welcome, _, cx| this.go(i, cx))
                .child(row().w(7).h(7).rounded_full().bg(if i == self.page { t.text } else { t.line }))
        }));
        col().size_full().bg(t.card)
            .on_key("escape", |this: &mut Welcome, _, cx| this.finish(cx))
            .on_key("enter", |this: &mut Welcome, _, cx| this.next(cx))
            .on_key("right", |this: &mut Welcome, _, cx| if this.page + 1 < PAGES { this.go(this.page + 1, cx) })
            .on_key("left", |this: &mut Welcome, _, cx| if this.page > 0 { this.go(this.page - 1, cx) })
            .on_key("up", |this: &mut Welcome, _, _| if this.page == 2 { this.step(FONTS.len() - 1) })
            .on_key("down", |this: &mut Welcome, _, _| if this.page == 2 { this.step(1) })
            .child(col().grow().w_full().clip().child(
                page.key(format!("page-{}", self.page)).grow().w_full().px(40).items_center().justify_center()
                    .offset(self.entering * 60.0, 0.0).opacity(if self.entering == 0.0 { 1.0 } else { 0.0 }).transition(Spring::SMOOTH)))
            .child(row().p(20).gap(10).items_center()
                .child(dots)
                .child(spacer())
                .child((!last).then(|| row().key("skip").px(8).py(5).rounded(6).ax(Role::Button).label("Skip").hover(move |n| n.bg(t.hover))
                    .child(text("Skip").color(t.dim)).on_click(|this: &mut Welcome, _, cx| this.finish(cx))))
                .child((self.page > 0).then(|| native::button("Back").key("back").on_change(|this: &mut Welcome, _, cx| this.go(this.page - 1, cx))))
                .child(native::default_button(if last { "Get Started" } else { "Continue" }).key("next").on_change(|this: &mut Welcome, _, cx| this.next(cx))))
    }
}

fn words(t: Theme, title: &str, body: &str) -> Node {
    col().gap(10).items_center()
        .child(text(title).size(26).bold().color(t.text).text_center())
        .child(text(body).size(15).color(t.dim).text_center().line_height(1.35).max_w(460))
}

impl Welcome {
    fn hello(&self, t: Theme) -> Node {
        let font = FONTS[self.font];
        col().gap(34)
            .child(col().h(110).gap(8).items_center().justify_center()
                .child(text("Make it yours.").size(54).font(Font::family(font)).color(t.text))
                .child(text(font).size(12).mono().color(t.dim)))
            .child(words(t, "Welcome to Cambiar", "Try any font on any website, live, and see how it feels before you change a line of code."))
    }

    fn keys(&self, t: Theme) -> Node {
        let font = Font::family(FONTS[self.sample]);
        let cap = |name: &str, icon: &str, by: usize| row().key(name).w(40).h(36).rounded(10).bg(t.fill).items_center().justify_center().label(name).ax(Role::Button)
            .hover(move |n| n.bg(t.line)).child(symbol(icon).size(14).weight(600).color(t.text)).on_click(move |this: &mut Welcome, _, _| this.step(by));
        col().gap(30)
            .child(col().gap(18).items_center()
                .child(col().w(484).p(22).gap(6).rounded(14).bg(t.group).border(1, t.line)
                    .child(text("The best coffee in town").size(34).weight(600).font(font.clone()).color(t.text).truncate())
                    .child(text("Small-batch roasts, brewed slowly, served all day.").size(16).font(font).color(t.dim).truncate()))
                .child(row().gap(10).items_center()
                    .child(cap("Previous font", "arrow.up", FONTS.len() - 1))
                    .child(cap("Next font", "arrow.down", 1))
                    .child(text(if self.tried { FONTS[self.sample] } else { "Press ↑ or ↓" }).size(12).mono().w(190).color(if self.tried { t.text } else { t.dim }))))
            .child(words(t, "Try Fonts With Your Arrow Keys", "Click the font on the right, then press ↑ and ↓ to run through Google Fonts or the fonts on your Mac, live on the page."))
    }
}

fn scope(t: Theme) -> Node {
    let step = |icon: &str, title: &str, body: &str| col().w(140).gap(10).items_center()
        .child(stack().w(64).h(64).child(native::glass(32.0).key(format!("glass-{title}")).w(64).h(64))
            .child(row().w(64).h(64).items_center().justify_center().above_native().child(symbol(icon).size(24).weight(500).color(t.accent))))
        .child(text(title).weight(600).color(t.text))
        .child(text(body).size(12).color(t.dim).text_center().line_height(1.3));
    let arrow = || row().h(64).items_center().child(symbol("arrow.right").size(17).color(t.faint));
    col().gap(34)
        .child(row().gap(20).items_start()
            .child(step("globe", "Entire Site", "One font for every word on the page."))
            .child(arrow())
            .child(step("textformat", "By Text Style", "Headlines and body text on their own."))
            .child(arrow())
            .child(step("cursorarrow.rays", "Any Text", "Click a nav link or a title to style just that.")))
        .child(words(t, "Start Broad, Then Fine-Tune", "Pick one font for the whole site first. When you want more control, give headlines, body text or anything you click its own font, size and spacing."))
}

fn ship(t: Theme) -> Node {
    let line = |icon: &str, title: &str, body: &str| row().gap(14).items_start()
        .child(row().w(30).justify_center().pt(1).child(symbol(icon).size(17).weight(500).color(t.accent)))
        .child(col().grow().gap(2).child(text(title).weight(600).color(t.text)).child(text(body).color(t.dim).line_height(1.3)));
    col().gap(30)
        .child(col().w(460).gap(14)
            .child(line("square.split.2x1", "Compare pairings", "Put up to four side by side. They scroll together."))
            .child(line("chevron.left.forwardslash.chevron.right", "Export code", "CSS, Tailwind or Next.js, matched to how your site loads fonts."))
            .child(line("terminal", "Hand off to your coding agent", "Claude Code, Codex or Cursor can read your picks and apply them. Set it up any time in Type ▸ Connect an AI Agent.")))
        .child(words(t, "Then Take It Live", "When a pairing feels right, take it straight to your site’s code."))
}
