//! Screenshots of a page with its fonts: WebKit's snapshots, stitched when the page is taller than
//! the screen, as PNG.

use coffee::sys::block::Callback;
use coffee::sys::objc::{send, Id, Strong, NIL};
use coffee::sys::{nsstring, string_from, CGRect};
use coffee::{class, on_main, sel, Cx, Rect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { EntirePage, VisibleArea, Area }

impl Kind {
    pub const ALL: [(Kind, &'static str, &'static str); 3] = [
        (Kind::EntirePage, "Entire Page", "doc.viewfinder"),
        (Kind::VisibleArea, "Visible Area", "macwindow"),
        (Kind::Area, "Select an Area…", "rectangle.dashed"),
    ];
}

/// A CGImage.
pub struct Image(Strong);

/// A whole page being captured, one screen at a time.
pub struct Capture { pub token: u64, pub pane: u64, pub viewport: f64, pub total: f64, pub shots: Vec<(f64, Image)> }

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGColorSpaceSRGB: Id;
    fn CGColorSpaceCreateWithName(name: Id) -> *mut c_void;
    fn CGColorSpaceRelease(space: *mut c_void);
    fn CGBitmapContextCreate(data: *mut c_void, w: usize, h: usize, bits: usize, row: usize, space: *mut c_void, info: u32) -> *mut c_void;
    fn CGBitmapContextCreateImage(ctx: *mut c_void) -> Id;
    fn CGContextRelease(ctx: *mut c_void);
    fn CGContextSetRGBFillColor(ctx: *mut c_void, r: f64, g: f64, b: f64, a: f64);
    fn CGContextFillRect(ctx: *mut c_void, rect: CGRect);
    fn CGContextSetInterpolationQuality(ctx: *mut c_void, quality: i32);
    fn CGContextDrawImage(ctx: *mut c_void, rect: CGRect, image: Id);
    fn CGImageGetWidth(image: Id) -> usize;
    fn CGImageGetHeight(image: Id) -> usize;
}

type Done = Box<dyn FnOnce(Result<Image, String>, &mut Cx)>;
thread_local! {
    static WAITING: RefCell<HashMap<u64, Done>> = RefCell::new(HashMap::new());
}

/// What's on screen in a web view, or part of it in the view's points.
pub fn snapshot(web: Id, rect: Option<Rect>, done: impl FnOnce(Result<Image, String>, &mut Cx) + 'static) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let ticket = NEXT.fetch_add(1, Ordering::Relaxed);
    WAITING.with(|w| w.borrow_mut().insert(ticket, Box::new(done)));
    let answer = Callback::new2(move |image, error| {
        // SAFETY: an NSImage or nil, and an NSError or nil, on the main thread.
        let result = unsafe {
            let cg: Id = if image.is_null() { NIL } else {
                send(image, sel!("CGImageForProposedRect:context:hints:"), (std::ptr::null_mut::<c_void>(), NIL, NIL))
            };
            if !cg.is_null() { Ok(Image(Strong::retain(cg))) }
            else if error.is_null() { Err("The page gave no picture.".to_string()) }
            else { Err(string_from(send(error, sel!("localizedDescription"), ()))) }
        };
        if let Some(done) = WAITING.with(|w| w.borrow_mut().remove(&ticket)) { on_main(move |cx| done(result, cx)); }
    });
    // SAFETY: WebKit copies the block it's given.
    unsafe {
        let config = Strong::own(class!("WKSnapshotConfiguration").alloc_init());
        if let Some(r) = rect {
            let _: () = send(config.id(), sel!("setRect:"), (CGRect::new(r.x as f64, r.y as f64, r.w as f64, r.h as f64),));
        }
        let _: () = send(config.id(), sel!("setAfterScreenUpdates:"), (true,));
        let block = answer.block2();
        let _: () = send(web, sel!("takeSnapshotWithConfiguration:completionHandler:"), (config.id(), block.as_ptr()));
    }
}

/// One tall picture from screens taken down a page.
pub fn stitch(capture: &Capture) -> Result<Image, String> {
    let failed = || "The page is too large to put in one picture.".to_string();
    let first = &capture.shots.first().ok_or_else(failed)?.1;
    // SAFETY: Core Graphics on live images; the context and colour space are released here.
    unsafe {
        let per_point = CGImageGetHeight(first.0.id()) as f64 / capture.viewport;
        // Shrunk if the picture would be huge.
        let scale = (32_000.0 / (capture.total * per_point)).min(1.0);
        let width = (CGImageGetWidth(first.0.id()) as f64 * scale).round();
        let height = (capture.total * per_point * scale).round();
        let space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        // 1: premultiplied, alpha last.
        let ctx = CGBitmapContextCreate(std::ptr::null_mut(), width as usize, height as usize, 8, 0, space, 1);
        CGColorSpaceRelease(space);
        if ctx.is_null() { return Err(failed()) }
        CGContextSetRGBFillColor(ctx, 1.0, 1.0, 1.0, 1.0);
        CGContextFillRect(ctx, CGRect::new(0.0, 0.0, width, height));
        CGContextSetInterpolationQuality(ctx, 3);
        // Later screens first, so the first one, with the site's header, ends up on top.
        for (y, image) in capture.shots.iter().rev() {
            let h = CGImageGetHeight(image.0.id()) as f64 * scale;
            // Core Graphics counts up from the bottom.
            CGContextDrawImage(ctx, CGRect::new(0.0, height - y * per_point * scale - h, width, h), image.0.id());
        }
        let image = CGBitmapContextCreateImage(ctx);
        CGContextRelease(ctx);
        if image.is_null() { Err(failed()) } else { Ok(Image(Strong::own(image))) }
    }
}

pub fn png(image: &Image) -> Option<Vec<u8>> {
    // SAFETY: AppKit messages with their documented types; the bytes are copied while the data lives.
    unsafe {
        let rep: Id = class!("NSBitmapImageRep").send(sel!("alloc"), ());
        let rep = Strong::own(send(rep, sel!("initWithCGImage:"), (image.0.id(),)));
        let none: Id = class!("NSDictionary").send(sel!("dictionary"), ());
        let data: Id = send(rep.id(), sel!("representationUsingType:properties:"), (4usize, none));
        if data.is_null() { return None }
        let (bytes, len): (*const u8, usize) = (send(data, sel!("bytes"), ()), send(data, sel!("length"), ()));
        Some(std::slice::from_raw_parts(bytes, len).to_vec())
    }
}

/// "2026-12-08 at 10.15.32", like the system's screenshot names.
pub fn stamp() -> String {
    // SAFETY: Foundation messages with their documented types.
    unsafe {
        let f = Strong::own(class!("NSDateFormatter").alloc_init());
        let _: () = send(f.id(), sel!("setDateFormat:"), (nsstring("yyyy-MM-dd 'at' HH.mm.ss"),));
        let now: Id = class!("NSDate").send(sel!("date"), ());
        string_from(send(f.id(), sel!("stringFromDate:"), (now,)))
    }
}

pub fn show_in_finder(path: &str) {
    // SAFETY: as above.
    unsafe {
        let url: Id = class!("NSURL").send(sel!("fileURLWithPath:"), (nsstring(path),));
        let urls: Id = class!("NSArray").send(sel!("arrayWithObject:"), (url,));
        let workspace: Id = class!("NSWorkspace").send(sel!("sharedWorkspace"), ());
        let _: () = send(workspace, sel!("activateFileViewerSelectingURLs:"), (urls,));
    }
}


const POST: &str = "window.webkit.messageHandlers.cambiar.postMessage";

/// Goes down the page once, since many load pictures and fade sections in as they come into view,
/// then reports the first screen.
pub fn begin_script(token: u64) -> String {
    format!("(async () => {{
        const wait = ms => new Promise(r => setTimeout(r, ms));
        for (const img of document.images) if (img.loading === 'lazy') img.loading = 'eager';
        const height = Math.max(document.documentElement.scrollHeight, document.body ? document.body.scrollHeight : 0);
        const viewport = innerHeight, long = height > viewport + 1, total = long ? Math.min(height, 40000) : viewport;
        window.__cambiarShot = {{ start: scrollY, hidden: [] }};
        if (long) {{
            for (let y = 0; y < total; y += viewport * 0.8) {{ scrollTo({{ top: y, behavior: 'instant' }}); await wait(80); }}
            scrollTo({{ top: 0, behavior: 'instant' }}); await wait(950);
        }}
        {POST}({{ type: 'shot', token: {token}, y: long ? scrollY : 0, viewport, total }});
    }})()")
}

/// The next screen down. After the first, what stays put is hidden so it isn't repeated down the
/// page; sticky only counts when it sticks for the whole page, not within one section.
pub fn next_script(token: u64, y: f64, first: bool, total: f64) -> String {
    let hide = if first {
        format!("for (const el of document.querySelectorAll('body *')) {{
            const p = getComputedStyle(el).position;
            const wide = p === 'sticky' && el.parentElement && el.parentElement.offsetHeight > {total} * 0.6;
            if (p === 'fixed' || wide) {{ window.__cambiarShot.hidden.push([el, el.style.getPropertyValue('visibility'), el.style.getPropertyPriority('visibility')]); el.style.setProperty('visibility', 'hidden', 'important'); }}
        }}")
    } else { String::new() };
    format!("{hide} scrollTo({{ top: {y}, behavior: 'instant' }});
        setTimeout(() => {POST}({{ type: 'shot', token: {token}, y: scrollY, viewport: innerHeight, total: {total} }}), 160)")
}

/// Puts the page back as it was.
pub const END_SCRIPT: &str = "const s = window.__cambiarShot; if (s) {
    for (const [el, v, p] of s.hidden) { if (v) el.style.setProperty('visibility', v, p); else el.style.removeProperty('visibility'); }
    scrollTo({ top: s.start, behavior: 'instant' }); window.__cambiarShot = null }";
