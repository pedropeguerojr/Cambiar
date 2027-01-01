//! One WKWebView and the bridge to the script injected into its pages.
//! The page's messages and the web view's state reach the app as `WebEvent`s.

use crate::model::file_path;
use coffee::json::Value;
use coffee::sys::objc::{ivar_get, ivar_set, send, send_super, Class, ClassBuilder, Id, Sel, Strong, NIL};
use coffee::sys::{nsstring, string_from, CGPoint, CGRect};
use coffee::{class, sel, Rect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;

const SCRIPT: &str = include_str!("injected.js");
const KEYS: [&str; 6] = ["URL", "title", "loading", "estimatedProgress", "canGoBack", "canGoForward"];
const PHONE_AGENT: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";

#[link(name = "WebKit", kind = "framework")]
unsafe extern "C" {}

/// What a web view reports, with the id of the pane it belongs to.
pub enum WebEvent {
    /// A message from the injected script.
    Message(Value),
    /// The address, title, progress or history changed: read it with `WebView::state`.
    State,
    /// A new page replaced the old one.
    Committed,
    /// `provisional`: the page never opened. Otherwise it opened but didn't finish.
    Failed { message: String, provisional: bool },
    /// A link was followed.
    Link(String),
}

type Sink = Box<dyn Fn(u64, WebEvent)>;
thread_local! {
    static SINK: RefCell<Option<Sink>> = const { RefCell::new(None) };
}

/// Where every web view's events go. Set once, in setup.
pub fn on_event(f: impl Fn(u64, WebEvent) + 'static) {
    SINK.with(|s| *s.borrow_mut() = Some(Box::new(f)));
}

fn emit(delegate: Id, event: WebEvent) {
    let pane = ivar_get(delegate, c"pane") as u64;
    SINK.with(|s| {
        if let Some(f) = &*s.borrow() {
            f(pane, event)
        }
    });
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct WebState {
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub progress: f64,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

impl WebState {
    /// The address as the address field shows it: a file by its path.
    pub fn address(&self) -> String { file_path(&self.url).unwrap_or_else(|| self.url.clone()) }

    /// "example.com", without the www.
    pub fn host(&self) -> String {
        if self.url.starts_with("file:") { return String::new() }
        self.url.split("://").nth(1).and_then(|u| u.split(['/', '?', '#']).next()).unwrap_or("").trim_start_matches("www.").to_string()
    }
}

pub struct WebView {
    view: Strong,
    delegate: Strong,
}

impl WebView {
    pub fn new(pane: u64) -> WebView {
        // SAFETY: WebKit and Foundation messages with their documented types, on the main thread.
        unsafe {
            let delegate = Strong::own(delegate_class().alloc_init());
            ivar_set(delegate.id(), c"pane", pane as *mut c_void);

            let config = Strong::own(class!("WKWebViewConfiguration").alloc_init());
            let content = Strong::own(class!("WKUserContentController").alloc_init());
            let script: Id = class!("WKUserScript").send(sel!("alloc"), ());
            let script: Id = send(
                script,
                sel!("initWithSource:injectionTime:forMainFrameOnly:"),
                (nsstring(SCRIPT), 1isize, true),
            );
            let script = Strong::own(script);
            let _: () = send(content.id(), sel!("addUserScript:"), (script.id(),));
            let _: () = send(content.id(), sel!("addScriptMessageHandler:name:"), (delegate.id(), nsstring("cambiar")));
            let _: () = send(config.id(), sel!("setUserContentController:"), (content.id(),));
            let _: () = send(
                config.id(),
                sel!("setApplicationNameForUserAgent:"),
                (nsstring("Version/18.0 Safari/605.1.15"),),
            );

            let view: Id = view_class().send(sel!("alloc"), ());
            let view: Id = send(view, sel!("initWithFrame:configuration:"), (CGRect::new(0.0, 0.0, 800.0, 600.0), config.id()));
            let view = Strong::own(view);
            let _: () = send(view.id(), sel!("setAllowsBackForwardNavigationGestures:"), (true,));
            let _: () = send(view.id(), sel!("setInspectable:"), (true,));
            let _: () = send(view.id(), sel!("setNavigationDelegate:"), (delegate.id(),));
            let _: () = send(view.id(), sel!("setUIDelegate:"), (delegate.id(),));
            for key in KEYS {
                let _: () = send(
                    view.id(),
                    sel!("addObserver:forKeyPath:options:context:"),
                    (delegate.id(), nsstring(key), 0usize, NIL),
                );
            }
            WebView { view, delegate }
        }
    }

    /// The NSView, retained once more for `native::keyed` to own.
    pub fn retained(&self) -> *mut c_void {
        let copy = self.view.clone();
        let id = copy.id();
        std::mem::forget(copy);
        id
    }

    pub fn state(&self) -> WebState {
        // SAFETY: property reads on a live WKWebView; nil strings read as empty.
        unsafe {
            let v = self.view.id();
            let url: Id = send(v, sel!("URL"), ());
            let url: Id = if url.is_null() { NIL } else { send(url, sel!("absoluteString"), ()) };
            WebState {
                url: string(url),
                title: string(send(v, sel!("title"), ())),
                loading: send(v, sel!("isLoading"), ()),
                progress: send(v, sel!("estimatedProgress"), ()),
                can_go_back: send(v, sel!("canGoBack"), ()),
                can_go_forward: send(v, sel!("canGoForward"), ()),
            }
        }
    }

    /// Opens a web address, or with `read_access` a `file://` one that may read that folder.
    /// False when it isn't an address at all.
    pub fn load(&self, address: &str, read_access: Option<&str>) -> bool {
        // SAFETY: as above; NSURL initialisers return nil for what they can't parse.
        unsafe {
            if let Some(folder) = read_access {
                let path = file_path(address).unwrap_or_else(|| address.to_string());
                let url: Id = class!("NSURL").send(sel!("fileURLWithPath:"), (nsstring(&path),));
                let folder: Id = class!("NSURL").send(sel!("fileURLWithPath:"), (nsstring(folder),));
                let _: Id = send(self.view.id(), sel!("loadFileURL:allowingReadAccessToURL:"), (url, folder));
                return true;
            }
            let url: Id = class!("NSURL").send(sel!("URLWithString:"), (nsstring(address),));
            if url.is_null() {
                return false;
            }
            let host: Id = send(url, sel!("host"), ());
            if host.is_null() {
                return false;
            }
            let request: Id = class!("NSURLRequest").send(sel!("requestWithURL:"), (url,));
            let _: Id = send(self.view.id(), sel!("loadRequest:"), (request,));
            true
        }
    }

    /// Runs JavaScript in the page. Results come back as messages, not from here.
    pub fn run(&self, js: &str) {
        // SAFETY: a nil completion handler is allowed. The trailing 0 gives it a plain result.
        unsafe {
            let _: () = send(
                self.view.id(),
                sel!("evaluateJavaScript:completionHandler:"),
                (nsstring(&format!("if (window.__ts) {{ {js} }}; 0")), NIL),
            );
        }
    }

    /// Gives the page fonts from this Mac. They may be paid ones, so this happens in a world of the
    /// app's own: the site's scripts can't get at the files.
    pub fn add_fonts(&self, name: &str, faces: &[String]) {
        let source = format!(
            "for (const f of [{}]) document.fonts.add(new FontFace({}, Uint8Array.from(atob(f.data), c => c.charCodeAt(0)), {{ weight: f.weight, style: f.style }})); 0",
            faces.join(","), crate::model::js(name)
        );
        // SAFETY: a nil frame is the main one, and a nil completion handler is allowed.
        unsafe {
            let world: Id = class!("WKContentWorld").send(sel!("defaultClientWorld"), ());
            let _: () = send(
                self.view.id(),
                sel!("evaluateJavaScript:inFrame:inContentWorld:completionHandler:"),
                (nsstring(&source), NIL, world, NIL),
            );
        }
    }

    pub fn back(&self) { self.simple(sel!("goBack")) }
    pub fn forward(&self) { self.simple(sel!("goForward")) }
    pub fn reload(&self) { self.simple(sel!("reload")) }
    pub fn stop(&self) {
        // SAFETY: takes nothing and returns nothing.
        unsafe { send(self.view.id(), sel!("stopLoading"), ()) }
    }

    fn simple(&self, action: Sel) {
        // SAFETY: goBack, goForward and reload take nothing and return an object or nil.
        let _: Id = unsafe { send(self.view.id(), action, ()) };
    }

    pub fn set_phone(&self, phone: bool) {
        let agent = if phone { nsstring(PHONE_AGENT) } else { NIL };
        // SAFETY: nil restores the default agent.
        unsafe { send(self.view.id(), sel!("setCustomUserAgent:"), (agent,)) }
    }

    /// Where the app's own controls lie over the page, in the web view's points from its top left.
    pub fn set_covered(&self, rects: Vec<Rect>) {
        COVERED.with(|c| c.borrow_mut().insert(self.view.id() as usize, rects));
    }

    pub fn set_corner(&self, radius: f64) {
        // SAFETY: a layer-backed view's CALayer and its properties.
        unsafe {
            let _: () = send(self.view.id(), sel!("setWantsLayer:"), (true,));
            let layer: Id = send(self.view.id(), sel!("layer"), ());
            let _: () = send(layer, sel!("setCornerRadius:"), (radius,));
            let _: () = send(layer, sel!("setMasksToBounds:"), (radius > 0.0,));
        }
    }

    /// The width the page lays out at, scaled down to fit the view; `None` for the view's own.
    pub fn set_viewport(&self, width: Option<f32>) {
        VIEWPORT.with(|v| { let mut v = v.borrow_mut(); match width { Some(w) => { v.insert(self.view.id() as usize, w); } None => { v.remove(&(self.view.id() as usize)); } } });
    }

    pub fn view(&self) -> *mut c_void { self.view.id() }
}

impl Drop for WebView {
    fn drop(&mut self) {
        COVERED.with(|c| c.borrow_mut().remove(&(self.view.id() as usize)));
        VIEWPORT.with(|c| c.borrow_mut().remove(&(self.view.id() as usize)));
        // SAFETY: undoes what `new` registered. The content controller holds the delegate strongly.
        unsafe {
            let v = self.view.id();
            for key in KEYS {
                let _: () = send(v, sel!("removeObserver:forKeyPath:"), (self.delegate.id(), nsstring(key)));
            }
            let _: () = send(v, sel!("setNavigationDelegate:"), (NIL,));
            let _: () = send(v, sel!("setUIDelegate:"), (NIL,));
            let config: Id = send(v, sel!("configuration"), ());
            let content: Id = send(config, sel!("userContentController"), ());
            let _: () = send(content, sel!("removeScriptMessageHandlerForName:"), (nsstring("cambiar"),));
        }
    }
}

fn string(ns: Id) -> String {
    if ns.is_null() { String::new() } else { string_from(ns) }
}

thread_local! {
    /// The page width each web view lays out at, when it isn't its own.
    static VIEWPORT: RefCell<HashMap<usize, f32>> = RefCell::new(HashMap::new());
    /// For each web view, the parts of it that have a control of the app's on top.
    static COVERED: RefCell<HashMap<usize, Vec<Rect>>> = RefCell::new(HashMap::new());
}

/// Keeps a web view's page at its layout width as the view changes size, each frame.
pub fn fit(view: *mut c_void, _: &coffee::Cx) {
    // SAFETY: Coffee passes a live web view of ours.
    unsafe {
        let frame: CGRect = send(view, sel!("frame"), ());
        let zoom = VIEWPORT.with(|v| v.borrow().get(&(view as usize)).map_or(1.0, |w| (frame.size.width / *w as f64).min(1.0)));
        let now: f64 = send(view, sel!("pageZoom"), ());
        if zoom > 0.0 && (now - zoom).abs() > 0.0005 { let _: () = send(view, sel!("setPageZoom:"), (zoom,)); }
    }
}

/// A web view that lets clicks through to the controls floating over it. Coffee draws those itself,
/// so AppKit would otherwise give the page every click on them.
fn view_class() -> Class {
    thread_local! {
        static CLASS: Class = ClassBuilder::new(c"CambiarWebView", class!("WKWebView"))
            .method(sel!("hitTest:"), hit_test as *const c_void, c"@@:{CGPoint=dd}")
            .register();
    }
    CLASS.with(|c| *c)
}

extern "C" fn hit_test(this: Id, _: Sel, point: CGPoint) -> Id {
    // SAFETY: `hitTest:` takes the superview's coordinates; WKWebView's own run down from its top.
    unsafe {
        let parent: Id = send(this, sel!("superview"), ());
        let at: CGPoint = send(this, sel!("convertPoint:fromView:"), (point, parent));
        let (x, y) = (at.x as f32, at.y as f32);
        let covered = COVERED.with(|c| {
            c.borrow().get(&(this as usize)).is_some_and(|rects| {
                rects.iter().any(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h)
            })
        });
        if covered { NIL } else { send_super(this, class!("WKWebView"), sel!("hitTest:"), (point,)) }
    }
}

fn delegate_class() -> Class {
    thread_local! {
        static CLASS: Class = ClassBuilder::new(c"CambiarWebDelegate", class!("NSObject"))
            .ivar_ptr(c"pane")
            .method(sel!("userContentController:didReceiveScriptMessage:"), message as *const c_void, c"v@:@@")
            .method(sel!("observeValueForKeyPath:ofObject:change:context:"), observed as *const c_void, c"v@:@@@^v")
            .method(sel!("webView:didCommitNavigation:"), committed as *const c_void, c"v@:@@")
            .method(sel!("webView:didFailProvisionalNavigation:withError:"), failed_early as *const c_void, c"v@:@@@")
            .method(sel!("webView:didFailNavigation:withError:"), failed as *const c_void, c"v@:@@@")
            .method(sel!("webView:decidePolicyForNavigationAction:decisionHandler:"), decide as *const c_void, c"v@:@@@?")
            .method(
                sel!("webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:"),
                create as *const c_void,
                c"@@:@@@@",
            )
            .register();
    }
    CLASS.with(|c| *c)
}

extern "C" fn message(this: Id, _: Sel, _: Id, message: Id) {
    // SAFETY: WKScriptMessage properties; only JSON-safe bodies are serialised.
    let json = unsafe {
        let frame: Id = send(message, sel!("frameInfo"), ());
        let main: bool = send(frame, sel!("isMainFrame"), ());
        let body: Id = send(message, sel!("body"), ());
        let valid: bool = main && class!("NSJSONSerialization").send(sel!("isValidJSONObject:"), (body,));
        if !valid {
            return;
        }
        let data: Id =
            class!("NSJSONSerialization").send(sel!("dataWithJSONObject:options:error:"), (body, 0usize, NIL));
        if data.is_null() {
            return;
        }
        let text: Id = class!("NSString").send(sel!("alloc"), ());
        let text: Id = send(text, sel!("initWithData:encoding:"), (data, 4usize));
        let text = Strong::own(text);
        string(text.id())
    };
    if let Ok(value) = Value::parse(&json) {
        emit(this, WebEvent::Message(value));
    }
}

extern "C" fn observed(this: Id, _: Sel, _: Id, _: Id, _: Id, _: *mut c_void) {
    emit(this, WebEvent::State);
}

extern "C" fn committed(this: Id, _: Sel, _: Id, _: Id) {
    emit(this, WebEvent::Committed);
}

extern "C" fn failed_early(this: Id, _: Sel, _: Id, _: Id, error: Id) {
    fail(this, error, true);
}

extern "C" fn failed(this: Id, _: Sel, _: Id, _: Id, error: Id) {
    fail(this, error, false);
}

fn fail(this: Id, error: Id, provisional: bool) {
    // SAFETY: NSError properties.
    let (code, message) = unsafe {
        let code: isize = send(error, sel!("code"), ());
        (code, string(send(error, sel!("localizedDescription"), ())))
    };
    // A cancelled load, and a load a policy change interrupted, aren't failures.
    if code != -999 && code != 102 {
        emit(this, WebEvent::Failed { message, provisional });
    }
}

/// Where a followed link goes.
struct Target { url: String, request: Id, main: bool, allowed: bool }

/// SAFETY: `action` is a live WKNavigationAction.
unsafe fn target(action: Id) -> Target {
    // SAFETY: WKNavigationAction properties; targetFrame is nil for a new window, and messages to
    // nil answer nil.
    unsafe {
        let request: Id = send(action, sel!("request"), ());
        let url: Id = send(request, sel!("URL"), ());
        let url = if url.is_null() { String::new() } else { string(send(url, sel!("absoluteString"), ())) };
        let frame: Id = send(action, sel!("targetFrame"), ());
        let main = frame.is_null() || send(frame, sel!("isMainFrame"), ());
        let source: Id = send(action, sel!("sourceFrame"), ());
        let origin: Id = if source.is_null() { NIL } else { send(source, sel!("securityOrigin"), ()) };
        let from = if origin.is_null() { String::new() } else { string(send(origin, sel!("protocol"), ())) };
        let allowed = may_open(&from, &url);
        Target { url, request, main, allowed }
    }
}

/// Only a page that is itself on this Mac may link to files here.
fn may_open(from: &str, url: &str) -> bool {
    let file = url.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("file:"));
    !file || from == "file"
}

extern "C" fn decide(this: Id, _: Sel, _: Id, action: Id, handler: *const c_void) {
    const LINK: isize = 0;
    // SAFETY: a block's invoke pointer is its third word (after isa and the two 32-bit flags).
    unsafe {
        let kind: isize = send(action, sel!("navigationType"), ());
        let to = target(action);
        let allow = kind != LINK || to.allowed;
        if allow && kind == LINK && to.main && !to.url.is_empty() {
            emit(this, WebEvent::Link(to.url));
        }
        let invoke: extern "C" fn(*const c_void, isize) = std::mem::transmute(*(handler as *const *const c_void).add(2));
        // WKNavigationActionPolicyCancel is 0, Allow 1.
        invoke(handler, allow as isize);
    }
}

/// Links that ask for a new window open in the same view.
extern "C" fn create(this: Id, _: Sel, view: Id, _: Id, action: Id, _: Id) -> Id {
    // SAFETY: loads the action's own request.
    unsafe {
        let to = target(action);
        if to.allowed {
            let _: Id = send(view, sel!("loadRequest:"), (to.request,));
            emit(this, WebEvent::Link(to.url));
        }
    }
    NIL
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn websites_cannot_open_files() {
        assert!(!may_open("https", "file:///Users/me/a.html") && !may_open("", "FILE:///a"));
        assert!(may_open("file", "file:///Users/me/b.html") && may_open("https", "https://a.com/file:"));
    }
}
