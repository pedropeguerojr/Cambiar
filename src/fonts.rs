//! The Google Fonts catalog and font files, and the fonts installed on this Mac.

use crate::model::*;
use coffee::http::Request;
use coffee::json::Value;
use coffee::sys::objc::{autoreleasepool, send, Id, Strong};
use coffee::sys::{nsstring, string_from};
use coffee::{class, sel, Cx};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

/// Safari's agent gets woff2 split by language, so only Latin has to be fetched.
const SAFARI: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";
const CATALOG: &str = "https://fonts.google.com/metadata/fonts";
/// Where Google keeps the font files; its CSS shouldn't send Cambiar anywhere else.
const FILES: &str = "https://fonts.gstatic.com/";
/// No answer comes near this: the font list, the largest, is under 3 MB.
const LARGEST: u64 = 32 << 20;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn cache_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Caches/Cambiar/coffee")
}

fn cache_path(url: &str, agent: bool, extension: &str) -> PathBuf {
    // FNV-1a: stable between builds, unlike std's hasher.
    let hash = url.bytes().chain([agent as u8]).fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    cache_dir().join(format!("{hash:016x}.{extension}"))
}

fn write(path: &PathBuf, bytes: &[u8]) {
    // Written beside it and renamed, so a half-written file is never read.
    let partial = path.with_extension(format!("part{}", std::process::id()));
    let _ = std::fs::create_dir_all(cache_dir());
    if std::fs::write(&partial, bytes).is_ok() {
        let _ = std::fs::rename(&partial, path);
    }
}

/// A site's favicon, kept on disk.
pub fn load_favicon(cx: &mut Cx, domain: &str, done: impl FnOnce(Option<PathBuf>, &mut Cx) + 'static) {
    let url = format!("https://www.google.com/s2/favicons?domain={domain}&sz=64");
    let path = cache_path(&url, false, "png");
    let week = Some(Duration::from_secs(7 * 86_400));
    fetch(cx, url, false, "png", week, Box::new(move |result, cx| {
        let Ok(bytes) = result else { return done(None, cx) };
        // The cache writes in the background: make sure it's there before it's drawn.
        cx.spawn_app(move || { if !path.exists() { write(&path, &bytes); } path }, |path, cx| done(Some(path), cx));
    }));
}

type Done<T> = Box<dyn FnOnce(Result<T, String>, &mut Cx)>;

/// A file from the disk cache when it's younger than `fresh`, else from the network; an old copy
/// stands in when the network fails.
fn fetch(cx: &mut Cx, url: String, agent: bool, extension: &'static str, fresh: Option<Duration>, done: Done<Vec<u8>>) {
    let path = cache_path(&url, agent, extension);
    let read = path.clone();
    cx.spawn_app(
        move || {
            let age = std::fs::metadata(&read).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
            let current = fresh.is_none_or(|limit| age.is_some_and(|a| a < limit));
            (std::fs::read(&read).ok().filter(|b| !b.is_empty()), current)
        },
        move |(cached, current), cx| {
            if let (Some(bytes), true) = (&cached, current) {
                return done(Ok(bytes.clone()), cx);
            }
            let mut request = Request::get(&url).timeout(Duration::from_secs(20)).max_bytes(LARGEST);
            if agent {
                request = request.header("User-Agent", SAFARI);
            }
            request
                .send(cx, move |result, cx| match result {
                    Ok(r) if r.status == 200 => {
                        let copy = r.body.clone();
                        cx.spawn_app(move || write(&path, &copy), |_, _| {});
                        done(Ok(r.body), cx)
                    }
                    other => match (cached, other) {
                        (Some(bytes), _) => done(Ok(bytes), cx),
                        (None, Ok(r)) => done(Err(format!("Google Fonts answered with error {}.", r.status)), cx),
                        (None, Err(e)) => done(Err(e.message), cx),
                    },
                })
                .detach();
        },
    );
}

pub fn load_catalog(cx: &mut Cx, done: impl FnOnce(Result<Vec<Family>, String>, &mut Cx) + 'static) {
    fetch(cx, CATALOG.into(), false, "json", Some(DAY), Box::new(|result, cx| match result {
        Err(e) => done(Err(e), cx),
        Ok(bytes) => cx.spawn_app(move || parse_catalog(&bytes), done),
    }));
}

fn parse_catalog(bytes: &[u8]) -> Result<Vec<Family>, String> {
    let all = String::from_utf8_lossy(bytes);
    // Some versions of this endpoint put a guard before the JSON.
    let root = Value::parse(&all[all.find('{').ok_or("The font list was empty.")?..])?;
    let mut out: Vec<Family> = root
        .get("familyMetadataList")
        .and_then(Value::as_array)
        .ok_or("The font list wasn’t in a form Cambiar knows.")?
        .iter()
        .filter(|f| {
            f.get("subsets").and_then(Value::as_array).is_none_or(|s| s.iter().any(|v| v.as_str() == Some("latin")))
        })
        .filter_map(|f| {
            let mut variants: Vec<Variant> = match f.get("fonts")? {
                Value::Object(entries) => entries.iter().filter_map(|(k, _)| Variant::parse(k)).collect(),
                _ => Vec::new(),
            };
            variants.sort();
            Some(Family {
                name: optional(f, "family")?,
                category: Category::parse(&string(f, "category")),
                variants,
                popularity: int(f, "popularity", i64::MAX),
                source: Source::Google,
                late: false,
            })
        })
        .collect();
    out.sort_by_key(|f| f.popularity);
    if out.is_empty() { Err("The font list was empty.".into()) } else { Ok(out) }
}

// Font files

pub struct Face { pub key: String, pub data: String, weight: String, style: String, range: Option<String> }

impl Face {
    pub fn js(&self) -> String {
        let range = self.range.as_deref().map_or(String::new(), |r| format!(",range:{}", js(r)));
        format!("{{data:\"{}\",weight:{},style:{}{range}}}", self.data, js(&self.weight), js(&self.style))
    }
}

pub fn choose_variants(available: &[Variant], wanting: &[Variant]) -> Vec<Variant> {
    if available.is_empty() {
        return vec![Variant::REGULAR];
    }
    let score = |v: &Variant, w: &Variant| (if v.italic == w.italic { 0 } else { 1000 }) + (v.weight - w.weight).abs();
    let mut out: Vec<Variant> = wanting
        .iter()
        .chain([&Variant::REGULAR])
        .map(|want| *available.iter().min_by_key(|v| score(v, want)).expect("not empty"))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The CSS2 API's `family=` value: `Playfair+Display:ital,wght@0,400;1,700`.
pub fn family_param(name: &str, variants: &[Variant]) -> String {
    let mut encoded = String::new();
    for b in name.bytes() {
        match b {
            b' ' => encoded.push('+'),
            b if b.is_ascii_alphanumeric() => encoded.push(b as char),
            b => encoded.push_str(&format!("%{b:02X}")),
        }
    }
    let mut sorted = variants.to_vec();
    sorted.sort();
    sorted.dedup();
    if sorted.is_empty() || sorted == [Variant::REGULAR] {
        return encoded;
    }
    let italics = sorted.iter().any(|v| v.italic);
    let list: Vec<String> = sorted
        .iter()
        .map(|v| if italics { format!("{},{}", v.italic as u8, v.weight) } else { v.weight.to_string() })
        .collect();
    format!("{encoded}:{}@{}", if italics { "ital,wght" } else { "wght" }, list.join(";"))
}

struct CssFace { subset: String, url: String, weight: String, style: String, range: Option<String> }

fn parse_css(css: &str) -> Vec<CssFace> {
    let mut faces = Vec::new();
    let mut before = 0;
    while let Some(at) = css[before..].find("@font-face") {
        let start = before + at;
        let Some(open) = css[start..].find('{').map(|i| start + i + 1) else { break };
        let Some(close) = css[open..].find('}').map(|i| open + i) else { break };
        let lead = &css[before..start];
        let subset = match (lead.rfind("/*"), lead.rfind("*/")) {
            (Some(a), Some(b)) if a + 2 <= b => lead[a + 2..b].trim().to_string(),
            _ => String::new(),
        };
        let value = |name: &str| {
            css[open..close].split(';').find_map(|d| {
                let (k, v) = d.split_once(':')?;
                (k.trim() == name).then(|| v.trim().to_string())
            })
        };
        let src = value("src").unwrap_or_default();
        if let Some((url, _)) = src.split_once("url(").and_then(|(_, rest)| rest.split_once(')')) {
            faces.push(CssFace {
                subset,
                url: url.trim_matches(|c| "'\" ".contains(c)).to_string(),
                weight: value("font-weight").unwrap_or("400".into()),
                style: value("font-style").unwrap_or("normal".into()),
                range: value("unicode-range"),
            });
        }
        before = close;
    }
    // Only Latin, when the family is split by language.
    if faces.iter().any(|f| f.subset == "latin") {
        faces.retain(|f| f.subset == "latin");
    } else if faces.iter().any(|f| f.range.as_deref().is_none_or(covers_latin)) {
        faces.retain(|f| f.range.as_deref().is_none_or(covers_latin));
    } else {
        faces.truncate(24);
    }
    faces
}

/// Whether a CSS unicode-range includes "a" (U+0061).
fn covers_latin(range: &str) -> bool {
    range.split(',').any(|part| {
        let part = part.trim().trim_start_matches("U+").trim_start_matches("u+");
        let (lo, hi) = part.split_once('-').map_or((part.replace('?', "0"), part.replace('?', "F")), |(a, b)| (a.into(), b.into()));
        let hex = |s: &str| u32::from_str_radix(s, 16);
        matches!((hex(&lo), hex(&hi)), (Ok(lo), Ok(hi)) if lo <= 0x61 && 0x61 <= hi)
    })
}

fn google_faces(css: &[u8]) -> Vec<CssFace> {
    let mut faces = parse_css(&String::from_utf8_lossy(css));
    faces.retain(|f| f.url.starts_with(FILES));
    faces
}

/// The font files for `family` closest to the styles the page uses.
pub fn load_faces(cx: &mut Cx, family: &Family, wanting: &[Variant], done: impl FnOnce(Result<Vec<Face>, String>, &mut Cx) + 'static) {
    let name = family.name.clone();
    let param = family_param(&name, &choose_variants(&family.variants, wanting));
    let url = format!("https://fonts.googleapis.com/css2?family={param}");
    fetch(cx, url, true, "css", Some(DAY), Box::new(move |css, cx| {
        let faces = match css {
            Ok(css) => google_faces(&css),
            Err(e) => return done(Err(e), cx),
        };
        if faces.is_empty() {
            return done(Err("Google Fonts doesn’t serve this family.".into()), cx);
        }
        // The last file to arrive finishes the job; the first failure ends it.
        let left = faces.len();
        type Gather = (usize, Vec<Face>, Option<Done<Vec<Face>>>);
        let gather: Rc<RefCell<Gather>> = Rc::new(RefCell::new((left, Vec::new(), Some(Box::new(done)))));
        for f in faces {
            let (gather, name) = (gather.clone(), name.clone());
            fetch(cx, f.url.clone(), true, "woff2", None, Box::new(move |bytes, cx| {
                let mut g = gather.borrow_mut();
                let result = match bytes {
                    Err(e) => Err(e),
                    Ok(bytes) => {
                        g.0 -= 1;
                        let key = format!("{name}|{}|{}|{}", f.url, f.weight, f.style);
                        g.1.push(Face { key, data: base64(&bytes), weight: f.weight, style: f.style, range: f.range });
                        if g.0 > 0 {
                            return;
                        }
                        Ok(std::mem::take(&mut g.1))
                    }
                };
                let finish = g.2.take();
                drop(g);
                if let Some(finish) = finish {
                    finish(result, cx);
                }
            }));
        }
    }));
}

/// A tiny font with only the letters of the family's name, for the font list.
pub fn load_preview(cx: &mut Cx, name: &str, done: impl FnOnce(Option<PathBuf>, &mut Cx) + 'static) {
    let param = family_param(name, &[]);
    let url = format!("https://fonts.googleapis.com/css2?family={param}&text={param}");
    fetch(cx, url, false, "css", Some(DAY), Box::new(move |css, cx| {
        let face = css.ok().and_then(|c| google_faces(&c).into_iter().next());
        let Some(face) = face else { return done(None, cx) };
        let path = cache_path(&face.url, false, "ttf");
        fetch(cx, face.url, false, "ttf", None, Box::new(move |bytes, cx| {
            let Ok(bytes) = bytes else { return done(None, cx) };
            // `fetch` saves in the background: make sure the file is there before it's drawn.
            cx.spawn_app(move || { if !path.exists() { write(&path, &bytes) } path }, |path, cx| done(Some(path), cx));
        }));
    }));
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

// Installed fonts

/// Every family on this Mac. Slow enough to run in the background.
pub fn installed() -> Vec<Family> {
    autoreleasepool(|| {
        // SAFETY: NSFontManager's documented messages; reading fonts is safe off the main thread.
        unsafe {
            let manager: Id = class!("NSFontManager").send(sel!("sharedFontManager"), ());
            let mut names: Vec<String> = items(send(manager, sel!("availableFontFamilies"), ()))
                .into_iter()
                .map(string_from)
                .filter(|n| !n.starts_with('.') && !n.starts_with("LastResort"))
                .collect();
            names.sort_by_key(|n| n.to_lowercase());
            names.into_iter().enumerate().map(|(i, name)| installed_family(manager, i, name)).collect()
        }
    })
}

/// One style of an installed family: its PostScript name, and whether it's condensed or expanded.
struct Member { postscript: String, variant: Variant, odd_width: bool }

/// # Safety
/// `manager` is the shared NSFontManager.
unsafe fn members(manager: Id, family: &str) -> Vec<Member> {
    // SAFETY: each member is [PostScript name, style name, weight 0 to 15, traits].
    unsafe {
        items(send(manager, sel!("availableMembersOfFontFamily:"), (nsstring(family),)))
            .into_iter()
            .map(|m| items(m))
            .filter(|m| m.len() >= 4)
            .map(|m| {
                let weight: isize = send(m[2], sel!("integerValue"), ());
                let traits: usize = send(m[3], sel!("unsignedIntegerValue"), ());
                let weight = match weight { ..=2 => 100, 3 => 200, 4 => 300, 5 => 400, 6 | 7 => 500, 8 => 600, 9 => 700, 10 => 800, _ => 900 };
                // NSExpandedFontMask is 1 << 5, NSCondensedFontMask 1 << 6.
                Member { postscript: string_from(m[0]), variant: Variant { italic: traits & 1 != 0, weight }, odd_width: traits & (3 << 5) != 0 }
            })
            .collect()
    }
}

/// # Safety
/// `manager` is the shared NSFontManager.
unsafe fn installed_family(manager: Id, i: usize, name: String) -> Family {
    // SAFETY: as the caller promises.
    let members = unsafe { members(manager, &name) };
    let mut category = Category::Sans;
    if let Some(first) = members.first() {
        // SAFETY: NSFont and its descriptor's documented properties.
        unsafe {
            let font: Id = class!("NSFont").send(sel!("fontWithName:size:"), (nsstring(&first.postscript), 12.0f64));
            if !font.is_null() {
                let descriptor: Id = send(font, sel!("fontDescriptor"), ());
                let bits: u32 = send(descriptor, sel!("symbolicTraits"), ());
                category = match bits >> 28 {
                    _ if bits & (1 << 10) != 0 => Category::Monospace,
                    1..=5 | 7 => Category::Serif,
                    9 | 12 => Category::Display,
                    10 => Category::Handwriting,
                    _ => Category::Sans,
                };
            }
        }
    }
    let mut variants: Vec<Variant> = members.iter().map(|m| m.variant).collect();
    variants.sort();
    variants.dedup();
    if variants.is_empty() {
        variants.push(Variant::REGULAR);
    }
    Family { name, category, variants, popularity: i as i64, source: Source::Installed, late: false }
}

/// Marks the families in `new` that `old` didn't have, or had with other styles, as late.
pub fn mark_late(old: &[Family], new: &mut [Family]) {
    let old: HashMap<&str, &Family> = old.iter().map(|f| (f.name.as_str(), f)).collect();
    for f in new {
        f.late = old.get(f.name.as_str()).is_none_or(|o| o.late || o.variants != f.variants);
    }
}

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    static kCTFontManagerRegisteredFontsChangedNotification: Id;
    fn CTFontCopyAvailableTables(font: Id, options: u32) -> Id;
    fn CTFontCopyTable(font: Id, tag: u32, options: u32) -> Id;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFNotificationCenterGetLocalCenter() -> Id;
    fn CFNotificationCenterAddObserver(
        center: Id, observer: *const c_void, callback: extern "C" fn(Id, *mut c_void, Id, *const c_void, Id),
        name: Id, object: *const c_void, behavior: isize,
    );
    fn CFArrayGetCount(array: Id) -> isize;
    fn CFArrayGetValueAtIndex(array: Id, i: isize) -> *const c_void;
}

/// Calls `f`, on any thread, each time fonts are turned on or off on this Mac. Call it once.
pub fn on_installed_change(f: fn()) {
    static CHANGED: OnceLock<fn()> = OnceLock::new();
    extern "C" fn changed(_: Id, _: *mut c_void, _: Id, _: *const c_void, _: Id) {
        if let Some(f) = CHANGED.get() { f() }
    }
    if CHANGED.set(f).is_err() { return }
    const DELIVER_IMMEDIATELY: isize = 4;
    // SAFETY: the callback is a plain function that lives as long as the app.
    unsafe {
        CFNotificationCenterAddObserver(
            CFNotificationCenterGetLocalCenter(), (&raw const CHANGED).cast(), changed,
            kCTFontManagerRegisteredFontsChangedNotification, std::ptr::null(), DELIVER_IMMEDIATELY,
        );
    }
}

/// The styles of a font on this Mac closest to those the page uses, as font files.
pub fn load_installed(cx: &mut Cx, family: &Family, wanting: &[Variant], done: impl FnOnce(Result<Vec<Face>, String>, &mut Cx) + 'static) {
    let (name, variants) = (family.name.clone(), choose_variants(&family.variants, wanting));
    cx.spawn_app(move || installed_faces(&name, &variants), done);
}

fn installed_faces(name: &str, variants: &[Variant]) -> Result<Vec<Face>, String> {
    autoreleasepool(|| {
        // SAFETY: as `installed`.
        let members = unsafe { members(class!("NSFontManager").send(sel!("sharedFontManager"), ()), name) };
        variants.iter().map(|v| {
            let member = members.iter().filter(|m| m.variant == *v).min_by_key(|m| m.odd_width);
            let (member, data) = member.and_then(|m| Some((m, font_file(&m.postscript)?)))
                .ok_or("Its file can’t be read. Check that it’s still turned on, and that Cambiar may open the folder it’s in.")?;
            Ok(Face {
                key: format!("local:{}", member.postscript),
                data: base64(&data),
                weight: v.weight.to_string(),
                style: if v.italic { "italic" } else { "normal" }.into(),
                range: None,
            })
        }).collect()
    })
}

/// One style as a font file of its own, wherever it's kept: it may be one of many in a collection.
fn font_file(postscript: &str) -> Option<Vec<u8>> {
    // SAFETY: NSFont is CTFont. The array holds plain numbers, not objects; both copies are owned.
    let tables: Vec<(u32, Vec<u8>)> = unsafe {
        let font: Id = class!("NSFont").send(sel!("fontWithName:size:"), (nsstring(postscript), 12.0f64));
        if font.is_null() { return None }
        let tags = CTFontCopyAvailableTables(font, 0);
        if tags.is_null() { return None }
        let tags = Strong::own(tags);
        (0..CFArrayGetCount(tags.id())).filter_map(|i| {
            let tag = CFArrayGetValueAtIndex(tags.id(), i) as usize as u32;
            let data = CTFontCopyTable(font, tag, 0);
            if data.is_null() { return None }
            let data = Strong::own(data);
            let (bytes, n): (*const u8, usize) = (send(data.id(), sel!("bytes"), ()), send(data.id(), sel!("length"), ()));
            Some((tag, if n == 0 { vec![] } else { std::slice::from_raw_parts(bytes, n).to_vec() }))
        }).collect()
    };
    (!tables.is_empty()).then(|| join_tables(tables))
}

/// A font file (sfnt) from its tables.
fn join_tables(mut tables: Vec<(u32, Vec<u8>)>) -> Vec<u8> {
    tables.sort_by_key(|t| t.0);
    let n = tables.len() as u16;
    let postscript = tables.iter().any(|t| [*b"CFF ", *b"CFF2"].contains(&t.0.to_be_bytes()));
    let power = n.max(1).ilog2() as u16;
    let range = 16u16 << power;
    let mut out = if postscript { b"OTTO".to_vec() } else { vec![0, 1, 0, 0] };
    for v in [n, range, power, (n * 16).saturating_sub(range)] { out.extend(v.to_be_bytes()); }
    let mut at = 12 + 16 * tables.len();
    for (tag, data) in &tables {
        let sum = data.chunks(4).fold(0u32, |sum, c| {
            let mut word = [0; 4];
            word[..c.len()].copy_from_slice(c);
            sum.wrapping_add(u32::from_be_bytes(word))
        });
        for v in [*tag, sum, at as u32, data.len() as u32] { out.extend(v.to_be_bytes()); }
        at += data.len().next_multiple_of(4);
    }
    for (_, data) in &tables {
        out.extend(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

/// # Safety
/// `array` is an NSArray or nil.
unsafe fn items(array: Id) -> Vec<Id> {
    if array.is_null() {
        return Vec::new();
    }
    // SAFETY: indexes below count.
    unsafe {
        let count: usize = send(array, sel!("count"), ());
        (0..count).map(|i| send(array, sel!("objectAtIndex:"), (i,))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn family(name: &str, late: bool, weights: &[i64]) -> Family {
        let variants = weights.iter().map(|w| Variant { italic: false, weight: *w as _ }).collect();
        Family { name: name.into(), category: Category::Sans, variants, popularity: 0, source: Source::Installed, late }
    }

    #[test]
    fn fonts_turned_on_later_are_marked() {
        let old = [family("Same", false, &[400]), family("Grew", false, &[400]), family("Late", true, &[400])];
        let mut new = [family("Same", false, &[400]), family("Grew", false, &[400, 700]), family("Late", false, &[400]), family("New", false, &[400])];
        mark_late(&old, &mut new);
        assert_eq!(new.map(|f| f.late), [false, true, true, true]);
    }

    #[test]
    fn a_style_in_a_collection_becomes_a_file_of_its_own() {
        // Helvetica comes in one file with all its styles.
        let file = font_file("Helvetica-Bold").expect("comes with macOS");
        assert_eq!(file[..4], [0, 1, 0, 0]);
        let long = |at: usize| u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        let count = u16::from_be_bytes([file[4], file[5]]) as usize;
        let tables: Vec<&[u8]> = (0..count).map(|i| &file[12 + 16 * i..][..4]).collect();
        assert!(tables.is_sorted() && tables.contains(&b"glyf".as_slice()) && tables.contains(&b"cmap".as_slice()));
        assert!((0..count).all(|i| long(12 + 16 * i + 8) % 4 == 0 && long(12 + 16 * i + 8) + long(12 + 16 * i + 12) <= file.len()));
        assert!(font_file("No Such Font").is_none());
    }

    #[test]
    fn base64_pads() {
        assert_eq!(["", "f", "fo", "foo", "foob"].map(|s| base64(s.as_bytes())), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
    }

    #[test]
    fn family_params() {
        let v = |weight, italic| Variant { italic, weight };
        assert_eq!(family_param("Open Sans", &[Variant::REGULAR]), "Open+Sans");
        assert_eq!(family_param("Lora", &[v(700, false), v(400, false)]), "Lora:wght@400;700");
        assert_eq!(family_param("Lora", &[v(700, true), v(400, false)]), "Lora:ital,wght@0,400;1,700");
    }

    #[test]
    fn css_keeps_latin() {
        let css = "/* cyrillic */\n@font-face { font-family: 'X'; font-style: italic; font-weight: 400; src: url(https://a/1.woff2) format('woff2'); unicode-range: U+0400-045F; }\n/* latin */\n@font-face { font-family: 'X'; font-style: normal; font-weight: 700; src: url(https://a/2.woff2) format('woff2'); unicode-range: U+0000-00FF; }";
        let faces = parse_css(css);
        assert_eq!(faces.len(), 1);
        assert_eq!((faces[0].url.as_str(), faces[0].weight.as_str(), faces[0].style.as_str()), ("https://a/2.woff2", "700", "normal"));
        assert!(covers_latin("U+0-FF") && covers_latin("U+00??") && !covers_latin("U+0400-045F"));
    }

    #[test]
    fn only_google_files() {
        let css = |url: &str| format!("@font-face {{ src: url({url}) format('woff2'); }}");
        assert_eq!(google_faces(css("https://fonts.gstatic.com/s/a.woff2").as_bytes()).len(), 1);
        assert!(google_faces(css("https://fonts.gstatic.com.evil.test/a.woff2").as_bytes()).is_empty());
    }

    #[test]
    fn closest_styles() {
        let v = |weight| Variant { italic: false, weight };
        assert_eq!(choose_variants(&[v(400), v(700)], &[v(600), v(300)]), vec![v(400), v(700)]);
        assert_eq!(choose_variants(&[], &[]), vec![Variant::REGULAR]);
    }
}
