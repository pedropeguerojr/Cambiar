//! Cambiar: try any font on any website.

mod app;
mod export;
mod fonts;
mod model;
mod ui;
mod web;

use app::App;
use coffee::*;

coffee::app!(|cx| {
    let root = cx.new(App::new());
    web::on_event(move |pane, event| {
        // Web views report at any time, including while the app is in the middle of something.
        on_main(move |cx| {
            if root.is_alive(cx) { root.update(cx, |app, cx| app.web_event(pane, event, cx)); }
        });
    });
    root.update(cx, |app, cx| app.start(root, cx));
    cx.menus_from(&root, ui::menus);
    let window = Window::new("Cambiar").size(1440, 900).min_size(900, 600).transparent_titlebar().traffic_lights(20, 19);
    // CAMBIAR_URL opens a page at launch without taking the front, for checking the app.
    let test = std::env::var("CAMBIAR_URL").ok();
    cx.window(if test.is_some() { window.activate(false) } else { window }, root);
    match test {
        Some(url) => root.update(cx, |app, cx| app.load(&url, cx)),
        None => cx.focus("address"),
    }
});
