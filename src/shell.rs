//! The window: its tabs, each a browser of its own with its own page, pairings and choices.

use crate::app::App;
use crate::fonts;
use crate::news::News;
use crate::ui::{self, Theme, STRIP, TOP};
use crate::welcome::Welcome;
use coffee::*;
use std::cell::Cell;
use std::time::Duration;

pub struct Shell {
    pub tabs: Vec<Entity<App>>,
    pub current: usize,
    window: Option<WindowId>,
    titled: String,
    fonts_changed: Option<Timer>,
    /// Counts readings of the font list: a slow one mustn't replace a newer one.
    font_reading: u32,
}

thread_local! {
    static SHELL: Cell<Option<Entity<Shell>>> = const { Cell::new(None) };
}

/// Runs on the shell once whatever is happening now is done, so a tab can ask for another tab.
pub fn later(f: impl FnOnce(&mut Shell, Entity<Shell>, &mut Cx) + 'static) {
    on_main(move |cx| {
        if let Some(me) = SHELL.get().filter(|s| s.is_alive(cx)) { me.update(cx, |shell, cx| f(shell, me, cx)); }
    });
}

impl Shell {
    pub fn new(first: Entity<App>) -> Shell { Shell { tabs: vec![first], current: 0, window: None, titled: String::new(), fonts_changed: None, font_reading: 0 } }

    pub fn start(&mut self, me: Entity<Shell>, window: WindowId, cx: &mut Cx) {
        SHELL.set(Some(me));
        self.window = Some(window);
        cx.menus(ui::menus(&self.app(), &me));
        fonts::on_installed_change(|| post(|_| later(|shell, me, cx| shell.fonts_changed(me, cx))));
    }

    /// Font managers turn fonts on one after another: reads the list once they've settled.
    fn fonts_changed(&mut self, me: Entity<Shell>, cx: &mut Cx) {
        self.fonts_changed = Some(cx.after(Duration::from_millis(500), &me, move |shell: &mut Shell, cx| {
            shell.font_reading += 1;
            let reading = shell.font_reading;
            cx.spawn(&me, fonts::installed, move |shell: &mut Shell, list, cx| {
                if shell.font_reading != reading { return }
                for tab in shell.tabs.clone() { tab.update(cx, |app, cx| app.installed_changed(list.clone(), cx)); }
            });
        }));
    }

    pub fn app(&self) -> Entity<App> { self.tabs[self.current.min(self.tabs.len() - 1)] }

    pub fn new_tab(&mut self, me: Entity<Shell>, cx: &mut Cx) {
        // The font lists are the same everywhere: start with this tab's rather than loading them again.
        let app = App::beside(self.app().read(cx));
        let tab = cx.new(app);
        tab.update(cx, |app, cx| app.start(tab, cx));
        self.tabs.insert(self.current + 1, tab);
        self.show(self.current + 1, me, cx);
        cx.focus("address");
    }

    pub fn show(&mut self, i: usize, me: Entity<Shell>, cx: &mut Cx) {
        self.current = i.min(self.tabs.len() - 1);
        let strip = if self.tabs.len() > 1 { STRIP } else { 0.0 };
        for tab in &self.tabs { tab.update_if(cx, |app, _| std::mem::replace(&mut app.strip, strip) != strip); }
        cx.blur();
        cx.menus(ui::menus(&self.app(), &me));
    }

    pub fn step(&mut self, by: usize, me: Entity<Shell>, cx: &mut Cx) { self.show((self.current + by) % self.tabs.len(), me, cx) }

    pub fn close(&mut self, i: usize, me: Entity<Shell>, cx: &mut Cx) {
        if self.tabs.len() == 1 {
            if let Some(w) = self.window { cx.close_window(w); }
            return;
        }
        let tab = self.tabs.remove(i);
        let next = if i < self.current || self.current == self.tabs.len() { self.current - 1 } else { self.current };
        self.show(next, me, cx);
        cx.release(tab);
    }

    /// The short welcome, as a sheet on the window.
    pub fn welcome(&mut self, cx: &mut Cx) {
        let Some(window) = self.window else { return };
        if cx.windows().len() > 1 { return }
        let view = cx.new(Welcome::new());
        let sheet = cx.window(Window::new("Welcome to Cambiar").size(640.0, 560.0).resizable(false).transparent_titlebar().hidden(), view);
        view.update(cx, |w, cx| w.start(view, sheet, cx));
        cx.begin_sheet(window, sheet);
    }

    /// What changed in this version, as a sheet on the window.
    pub fn news(&mut self, cx: &mut Cx) {
        let Some(window) = self.window else { return };
        if cx.windows().len() > 1 { return }
        let view = cx.new(News::new());
        let sheet = cx.window(Window::new("What’s New in Cambiar").size(640.0, 560.0).resizable(false).transparent_titlebar().hidden(), view);
        view.update(cx, |n, cx| n.start(view, sheet, cx));
        cx.begin_sheet(window, sheet);
    }
}

impl View for Shell {
    fn render(&mut self, cx: &mut Cx) -> Node {
        let t = Theme::of(cx);
        let me = cx.entity::<Shell>();
        let app = self.app();
        let titles: Vec<String> = self.tabs.iter().map(|tab| tab.read(cx).title()).collect();
        if let (Some(w), title) = (self.window, &titles[self.current])
            && self.titled != *title {
            self.titled = title.clone();
            cx.set_title(w, title);
        }
        let key = |chord: &'static str| move |shell: &mut Shell, _: &Event, cx: &mut Cx| {
            if !shell.app().update(cx, |app, cx| app.key(chord, cx)) { cx.propagate() }
        };
        let width = cx.window_size().w;
        let strip = (self.tabs.len() > 1).then(|| {
            let n = titles.len() as f32;
            let w = (width - 20.0 - 6.0 * (n - 1.0)) / n;
            row().absolute().left(0).top(TOP).w(width).h(STRIP).px(10).gap(6).children(titles.iter().enumerate().map(|(i, title)| {
                let on = i == self.current;
                stack().key(format!("tab-{i}")).w(w).h(STRIP - 6.0).ax(Role::Radio).ax_selected(on).label(title).tooltip(title)
                    .on_click(move |shell: &mut Shell, _, cx| shell.show(i, me, cx))
                    .child(on.then(|| native::glass((STRIP - 6.0) / 2.0).key(format!("tab-glass-{i}")).w(w).h(STRIP - 6.0)))
                    .child(row().w(w).h(STRIP - 6.0).px(5).gap(4).items_center().rounded_full().above_native()
                        .when(!on, |n| n.bg(t.hover).hover(move |n| n.bg(t.fill)))
                        .child(row().key(format!("close-tab-{i}")).w(18).h(18).items_center().justify_center().rounded_full().ax(Role::Button).label("Close Tab")
                            .hover(move |n| n.bg(t.fill))
                            .child(symbol("xmark").size(8).weight(700).color(t.dim))
                            .on_click(move |shell: &mut Shell, _, cx| shell.close(i, me, cx)))
                        .child(text(title).size(12).weight(if on { 600 } else { 400 }).color(if on { t.text } else { t.dim }).truncate().text_center().grow())
                        .child(row().w(18)))
            }))
        });
        stack().size_full()
            .on_key("up", key("up")).on_key("down", key("down")).on_key("enter", key("enter"))
            .on_key("escape", key("escape")).on_key("cmd-z", key("cmd-z"))
            .child(view(&app).key(format!("app-{:?}", self.current)))
            .child(strip)
    }
}
