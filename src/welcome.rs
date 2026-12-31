//! A short welcome shown on first launch: four pages, each showing one idea on a small working
//! picture of the app. Skip is on the first page and Esc closes any of them. Help ▸ Welcome to
//! Cambiar shows it again.

use crate::ui::Theme;
use coffee::sys::{nsstring, string_from};
use coffee::sys::objc::{send, Id};
use coffee::*;
use std::time::{Duration, Instant};

/// Fonts that ship with every Mac, so the demos never wait on a download.
const FONTS: [&str; 8] = ["Avenir Next", "Didot", "Marker Felt", "Futura", "Snell Roundhand", "Rockwell", "Chalkduster", "American Typewriter"];
const PAGES: usize = 4;
const PLAIN: usize = 3;
/// The picture at the top of a page; the words under it start at the same height on every page.
const STAGE: f32 = 330.0;
/// Slow enough to follow with the eye, with no bounce.
const GLIDE: Spring = Spring { duration: 0.7, damping: 1.0 };
const SEEN: &str = "didShowWelcome";

pub struct Welcome {
    sheet: Option<WindowId>,
    page: usize,
    /// Which way the page is coming in from, while it is.
    entering: f32,
    font: usize,
    /// What the control on each of the last three pages shows.
    picks: [usize; 3],
    /// Whether someone has used it, which stops it moving on its own.
    chosen: [bool; 3],
    since: Instant,
    dark: bool,
    /// How things move: not at all when motion is reduced.
    ease: Spring,
    /// Whether the icon has made its entrance.
    landed: bool,
    /// The step the first example's fonts show. It follows its outline a beat later; `PLAIN` is before any.
    shown: usize,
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
    pub fn new() -> Welcome { Welcome { sheet: None, page: 0, entering: 0.0, font: 0, picks: [0; 3], chosen: [false; 3], since: Instant::now(), dark: false, ease: if still() { Spring::NONE } else { GLIDE }, landed: still(), shown: PLAIN } }

    pub fn start(&mut self, me: Entity<Welcome>, sheet: WindowId, cx: &mut Cx) {
        self.sheet = Some(sheet);
        // The name changes font on its own, and each control moves along, unless motion is reduced.
        if !still() {
            cx.after(Duration::from_millis(350), &me, |this: &mut Welcome, _| this.landed = true).detach();
            cx.every(Duration::from_millis(2200), &me, |this: &mut Welcome, _| if this.page == 0 { this.font = (this.font + 1) % FONTS.len() }).detach();
            cx.every(Duration::from_millis(300), &me, |this: &mut Welcome, cx| {
                if this.page > 0 && !this.chosen[this.page - 1] && this.since.elapsed() > Duration::from_millis(3200) {
                    this.pick(this.page - 1, (this.picks[this.page - 1] + 1) % 3, cx);
                }
            }).detach();
        }
    }

    fn go(&mut self, page: usize, cx: &mut Cx) {
        if page == self.page { return }
        self.entering = if still() { 0.0 } else if page > self.page { 1.0 } else { -1.0 };
        self.page = page;
        if page == 1 { self.shown = PLAIN; }
        if page > 0 { self.pick(page - 1, if self.chosen[page - 1] { self.picks[page - 1] } else { 0 }, cx); }
        cx.after(Duration::from_millis(20), &cx.entity::<Welcome>(), |this: &mut Welcome, _| this.entering = 0.0).detach();
    }

    /// Moves a page's control. On the first example the outline goes ahead and the fonts follow.
    fn pick(&mut self, at: usize, to: usize, cx: &mut Cx) {
        self.picks[at] = to;
        self.since = Instant::now();
        if at == 0 {
            let wait = if self.shown == PLAIN { 1100 } else { 550 };
            cx.after(Duration::from_millis(wait), &cx.entity::<Welcome>(), move |this: &mut Welcome, _| if this.picks[0] == to { this.shown = to }).detach();
        }
    }

    fn next(&mut self, cx: &mut Cx) { if self.page + 1 == PAGES { self.finish(cx) } else { self.go(self.page + 1, cx) } }

    fn finish(&mut self, cx: &mut Cx) {
        // SAFETY: NSUserDefaults with its documented types.
        unsafe { let _: () = send(defaults(), sel!("setBool:forKey:"), (true, nsstring(SEEN))); }
        if let Some(sheet) = self.sheet { cx.close_window(sheet); }
    }
}

impl View for Welcome {
    fn render(&mut self, cx: &mut Cx) -> Node {
        let t = Theme::of(cx);
        self.dark = cx.is_dark();
        let page = match self.page { 0 => self.hello(t), 1 => self.scopes(t), 2 => self.compare(t), _ => self.ship(t) };
        let last = self.page + 1 == PAGES;
        let dots = row().gap(1).children((0..PAGES).map(|i| {
            row().key(format!("dot-{i}")).p(4).label(format!("Page {} of {PAGES}", i + 1)).ax(Role::Button).ax_selected(i == self.page)
                .on_click(move |this: &mut Welcome, _, cx| this.go(i, cx))
                .child(row().w(6).h(6).rounded_full().bg(if i == self.page { t.dim } else { t.line }))
        }));
        // Equal sides keep the dots in the middle whatever the buttons say.
        let side = || row().w(150).items_center();
        col().size_full().bg(t.card)
            .on_key("escape", |this: &mut Welcome, _, cx| this.finish(cx))
            .on_key("enter", |this: &mut Welcome, _, cx| this.next(cx))
            .on_key("right", |this: &mut Welcome, _, cx| if this.page + 1 < PAGES { this.go(this.page + 1, cx) })
            .on_key("left", |this: &mut Welcome, _, cx| if this.page > 0 { this.go(this.page - 1, cx) })
            .child(col().grow().w_full().clip().child(
                page.key(format!("page-{}", self.page)).grow().w_full().items_center()
                    .offset(self.entering * 40.0, 0.0).opacity(if self.entering == 0.0 { 1.0 } else { 0.0 }).transition(Spring::SMOOTH)))
            .child(row().p(20).items_center()
                .child(side().child(if self.page == 0 {
                    native::button("Skip").key("skip").on_change(|this: &mut Welcome, _, cx| this.finish(cx))
                } else {
                    native::button("Back").key("back").on_change(|this: &mut Welcome, _, cx| this.go(this.page - 1, cx))
                }))
                .child(spacer()).child(dots).child(spacer())
                .child(side().justify_end().child(native::default_button(if last { "Get Started" } else { "Continue" }).key("next").on_change(|this: &mut Welcome, _, cx| this.next(cx)))))
    }
}

fn words(t: Theme, title: &str, body: &str) -> Node {
    col().pt(30).gap(8).items_center()
        .child(text(title).size(26).bold().color(t.text).text_center())
        .child(text(body).size(15).color(t.dim).text_center().line_height(1.4).max_w(450))
}

fn stage(t: Theme, content: Node) -> Node {
    col().w_full().h(STAGE).shrink(0.0).clip().bg(t.group).items_center().child(content)
}

/// A small window, as the app's own: a white card with a soft shadow.
fn window(t: Theme, w: f32, h: f32) -> Node {
    col().w(w).h(h).shrink(0.0).rounded(14).bg(t.card).border(1, t.line)
        .shadow(Shadow { x: 0.0, y: 10.0, blur: 34.0, spread: 0.0, color: rgba(0x00000024) })
}

/// The sample page's fonts.
#[derive(Clone, Copy)]
struct Look { head: &'static str, body: &'static str }

/// The sample page. Heights come from the sizes alone, so a taller font moves nothing.
fn sample(t: Theme, look: Look) -> Node {
    let part = |words: &str, size: f32, font: &'static str, color: Color| {
        let words = text(words).size(size).color(color);
        row().h((size * 1.5).max(22.0)).px(6).items_center().child(words.font(Font::family(font)))
    };
    let photo = Gradient::linear(135.0, &[(0.0, rgb(0xffb48a)), (0.5, rgb(0xef5a35)), (1.0, rgb(0x6b1230))]);
    col().w_full().px(22).pt(16).gap(4).items_start()
        .child(row().w_full().items_center().gap(6)
            .child(part("Daybreak", 13.0, look.body, t.text)).child(spacer())
            .child(part("Menu", 12.0, look.body, t.dim)).child(part("Visit", 12.0, look.body, t.dim)).child(part("Order", 12.0, look.body, t.text)))
        .child(col().h(26))
        .child(col().child(part("The best", 28.0, look.head, t.text).h(36)).child(part("coffee in town", 28.0, look.head, t.text).h(36)))
        .child(part("Brewed slowly, served all day.", 15.0, look.body, t.dim))
        .child(row().w_full().pt(16).px(6).child(col().grow().h(460).rounded(12).bg_gradient(photo)))
}

impl Welcome {
    /// Three choices with a thumb that glides between them.
    fn control(&self, t: Theme, titles: [&'static str; 3]) -> Node {
        let (at, on, w) = (self.page.max(1) - 1, self.picks[self.page.max(1) - 1], 104.0);
        stack().w(w * 3.0 + 6.0).h(32).shrink(0.0).rounded_full().bg(t.fill)
            .child(row().key("thumb").absolute().left(3).top(3).w(w).h(26).rounded_full().bg(if self.dark { rgba(0xffffff33) } else { t.card })
                .shadow(Shadow { x: 0.0, y: 1.0, blur: 4.0, spread: 0.0, color: rgba(0x00000026) })
                .offset(on as f32 * w, 0.0).transition(self.ease))
            .children(titles.iter().enumerate().map(|(i, title)| {
                row().key(format!("choice-{i}")).absolute().left(3.0 + i as f32 * w).top(3).w(w).h(26).items_center().justify_center()
                    .label(title).ax(Role::Radio).ax_selected(i == on)
                    .on_click(move |this: &mut Welcome, _, cx| { this.chosen[at] = true; this.pick(at, i, cx); })
                    .child(text(title).size(13).weight(500).color(if i == on { t.text } else { t.dim }))
            }))
    }

    /// One of several layers in the same place: they melt into each other as `on` moves.
    fn layer(&self, key: String, on: bool, content: Node) -> Node {
        content.key(key).absolute().left(0).top(0).opacity(if on { 1.0 } else { 0.0 }).content_blur(if on { 0.0 } else { 6.0 }).transition(self.ease)
    }

    fn hello(&self, t: Theme) -> Node {
        col().justify_center()
            .child(image(include_bytes!("../docs/images/icon.png")).w(128).h(128).ax_hidden().key("icon")
                .scale(if self.landed { 1.0 } else { 0.4 }).rotate(if self.landed { 0.0 } else { -28.0 })
                .opacity(if self.landed { 1.0 } else { 0.0 })
                .transition(if self.ease == Spring::NONE { self.ease } else { Spring { duration: 0.75, damping: 0.55 } }))
            .child(col().h(26))
            .child(text("Welcome to").size(22).weight(500).color(t.dim))
            .child(col().h(10))
            // One height for every font, so nothing under the name moves.
            .child(stack().w(560).h(92).label("Cambiar").children(FONTS.iter().enumerate().map(|(i, font)| {
                row().key(format!("name-{i}")).absolute().left(0).top(0).w(560).h(92).items_center().justify_center()
                    .opacity(if i == self.font { 1.0 } else { 0.0 }).transition(if self.ease == Spring::NONE { self.ease } else { Spring { duration: 0.35, damping: 1.0 } })
                    .child(text("Cambiar").size(68).font(Font::family(font)).color(t.text))
            })))
            .child(col().h(4))
            .child(text("Try any font on any website, live, before you change a line of code.").size(15).color(t.dim).text_center().line_height(1.4).max_w(330))
    }

    fn scopes(&self, t: Theme) -> Node {
        // The fonts each piece has worn by each step, the last being the plain page.
        const HEAD: [&str; 4] = ["Avenir Next", "Didot", "Didot", ""];
        const BODY: [&str; 4] = ["Avenir Next", "Avenir Next", "Avenir Next", ""];
        const BUTTON: [&str; 4] = ["Avenir Next", "Avenir Next", "American Typewriter", ""];
        let on = self.picks[0];
        // The outline: round the whole page, its headline, then its button.
        let (x, y, w, h) = [(14.0, 22.0, 470.0, 208.0), (24.0, 30.0, 448.0, 84.0), (26.0, 162.0, 186.0, 56.0)][on];
        let piece = |name: &str, fonts: [&'static str; 4], words: &'static str, size: f32, color: Color, w: f32, h: f32, center: bool| {
            let mut seen: Vec<&'static str> = vec![];
            for f in fonts { if !seen.contains(&f) { seen.push(f) } }
            stack().w(w).h(h).children(seen.into_iter().enumerate().map(|(i, font)| {
                let line = text(words).size(size).color(color);
                let line = if font.is_empty() { line } else { line.font(Font::family(font)) };
                let line = row().w(w).h(h).items_center().child(line);
                self.layer(format!("{name}-{i}"), fonts[self.shown] == font, if center { line.justify_center() } else { line })
            }))
        };
        // Whatever this step leaves alone steps back.
        let place = |key: &'static str, y: f32, mine: bool, content: Node| col().key(key).absolute().left(36).top(y)
            .opacity(if mine { 1.0 } else { 0.28 }).transition(self.ease).child(content);
        let named = ["Avenir Next", "Didot", "American Typewriter"];
        let page = stack().w(498).h(318)
            .child(place("head", 40.0, on < 2, piece("head", HEAD, "Good Morning", 58.0, t.text, 430.0, 60.0, false)))
            .child(place("body", 120.0, on == 0, piece("body", BODY, "Small-batch coffee, brewed slowly all day.", 18.0, t.dim, 430.0, 28.0, false)))
            .child(place("button", 170.0, on != 1, row().rounded_full().bg(rgb(0xd9431f)).child(piece("button", BUTTON, "Order Ahead", 17.0, rgb(0xffffff), 166.0, 40.0, true))))
            .child(row().key("mark").absolute().left(0).top(0).w(w).h(h).offset(x, y).rounded(14).border(2, t.accent).transition(self.ease))
            // The new font's name: on the outline's top right corner, or beside the small button.
            .child(stack().key("tag").absolute().left(0).top(0).w(170).h(24).offset(if on == 2 { x + w + 10.0 } else { x + w - 182.0 }, if on == 2 { y + 16.0 } else { y - 12.0 }).transition(self.ease)
                .children(named.iter().enumerate().map(|(i, font)| self.layer(format!("tag-{i}"), i == self.shown && i == on, (if i == 2 { row() } else { row().justify_end() }).w(170).h(24)
                    .child(row().h(24).px(10).rounded_full().bg(t.accent).items_center().child(text(font).size(12).weight(600).color(rgb(0xffffff))))))));
        col()
            .child(stage(t, col().pt(26).gap(24).items_center()
                .child(self.control(t, ["Entire Site", "Headlines", "Any Text"]))
                .child(window(t, 500.0, 320.0).child(page))))
            .child(words(t, "Start Broad, Then Fine-Tune", "Choose one font for the whole site. Then give headlines, body text or any words you click a font of their own."))
    }

    fn compare(&self, t: Theme) -> Node {
        const FULL: f32 = 284.0;
        let pairs = [("Didot", "Avenir Next"), ("Futura", "Baskerville"), ("American Typewriter", "Gill Sans"), ("Optima", "Optima")];
        let count = self.picks[1] + 2;
        let w = (584.0 - 16.0 * (count - 1) as f32) / count as f32;
        col()
            .child(stage(t, col().w_full().pt(26).gap(24).items_center()
                .child(self.control(t, ["Two", "Three", "Four"]))
                // Every page is laid out once at full size and scaled, so adding one zooms out.
                .child(stack().w(640).h(280).children(pairs.into_iter().enumerate().map(|(i, (head, body))| {
                    let shown = i < count;
                    let x = if shown { 28.0 + i as f32 * (w + 16.0) } else { 660.0 };
                    // The place is on the outside, since a scaled node's own offset is scaled with it.
                    col().key(format!("pair-{i}")).absolute().left(0).top(0).w(FULL).h(640)
                        .offset(x - (FULL - w) / 2.0, 0.0).opacity(if shown { 1.0 } else { 0.0 }).transition(self.ease)
                        .child(window(t, FULL, 640.0).key("page").clip().scale_from(w / FULL, Anchor::Top).transition(self.ease)
                            .child(sample(t, Look { head, body })))
                })))))
            .child(words(t, "Compare Side by Side", "Put up to four font pairings next to each other on the same page. They scroll together, so the best one stands out."))
    }

    fn ship(&self, t: Theme) -> Node {
        // A line of code: how far in it is, and its pieces with whether each is a string.
        type Line = (f32, &'static [(&'static str, bool)]);
        const CODE: [&[Line]; 3] = [
            &[(0.0, &[("body {", false)]), (1.0, &[("font-family: ", false), ("\"Inter\", sans-serif;", true)]), (0.0, &[("}", false)]),
              (0.0, &[("h1, h2, h3 {", false)]), (1.0, &[("font-family: ", false), ("\"Lora\", serif;", true)]), (0.0, &[("}", false)])],
            &[(0.0, &[("@theme {", false)]), (1.0, &[("--font-sans: ", false), ("\"Inter\", sans-serif;", true)]),
              (1.0, &[("--font-heading: ", false), ("\"Lora\", serif;", true)]), (0.0, &[("}", false)])],
            &[(0.0, &[("import { Inter, Lora } from ", false), ("\"next/font/google\";", true)]), (0.0, &[]),
              (0.0, &[("const inter = Inter({ subsets: [", false), ("\"latin\"", true), ("] });", false)]),
              (0.0, &[("const lora = Lora({ subsets: [", false), ("\"latin\"", true), ("] });", false)])],
        ];
        let code = |lines: &[Line]| col().w(498).px(24).pt(20).children(lines.iter().map(|(depth, parts)| {
            row().h(22).pl(depth * 18.0).items_center().children(parts.iter().map(|(words, string)| {
                // Space at the end of a text isn't laid out, so it's added beside it.
                row().pr(if words.ends_with(' ') { 8 } else { 0 }).child(text(words.trim_end()).size(13).mono().color(if *string { t.accent } else { t.text }))
            }))
        }));
        col()
            .child(stage(t, col().pt(26).gap(24).items_center()
                .child(self.control(t, ["CSS", "Tailwind", "Next.js"]))
                .child(window(t, 500.0, 222.0).clip()
                    .child(stack().w(498).h(172).children(CODE.iter().enumerate().map(|(i, lines)| self.layer(format!("code-{i}"), i == self.picks[2], code(lines)))))
                    .child(row().w_full().h(48).px(24).gap(10).items_center().border_t(1, t.line)
                        .child(symbol("sparkles").size(14).weight(500).color(t.accent))
                        .child(text("Or let Claude Code, Codex or Cursor apply it").size(13).color(t.dim))))))
            .child(words(t, "Then Take It Live", "Copy code that matches how your site loads fonts, or hand your picks straight to your coding agent."))
    }
}
