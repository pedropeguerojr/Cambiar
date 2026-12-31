//! Cambiar: try any font on any website.

mod agent;
mod app;
mod export;
mod fonts;
mod model;
mod shell;
mod shot;
mod ui;
mod web;
mod welcome;
mod widths;

use app::App;
use coffee::*;
use shell::Shell;

coffee::app!(|cx| {
    let first = cx.new(App::new());
    let shell = cx.new(Shell::new(first));
    web::on_event(move |pane, event| {
        // Web views report at any time, including while the app is in the middle of something.
        on_main(move |cx| {
            if !shell.is_alive(cx) { return }
            let tabs = shell.read(cx).tabs.clone();
            let tab = tabs.into_iter().find(|tab| tab.read(cx).owns(pane));
            if let Some(tab) = tab { tab.update(cx, |app, cx| app.web_event(pane, event, cx)); }
        });
    });
    first.update(cx, |app, cx| app.start(first, cx));
    let window = Window::new("Cambiar").size(1440, 900).min_size(900, 600).transparent_titlebar().traffic_lights(20, 19);
    // CAMBIAR_URL opens a page at launch without taking the front, for checking the app.
    let test = std::env::var("CAMBIAR_URL").ok();
    let window = cx.window(if test.is_some() { window.activate(false) } else { window }, shell);
    shell.update(cx, |s, cx| s.start(shell, window, cx));
    agent::start(shell, cx);
    match test {
        Some(url) => first.update(cx, |app, cx| app.load(&url, cx)),
        None => {
            cx.focus("address");
            cx.on_launched(&shell, |shell: &mut Shell, _, cx| if !welcome::seen() { shell.welcome(cx) });
        }
    }
});
