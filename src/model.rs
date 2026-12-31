//! What the app knows about a page's text and the choices made for it.

use coffee::json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category { All, Sans, Serif, Display, Handwriting, Monospace }

impl Category {
    pub const ALL: [Category; 6] =
        [Category::All, Category::Sans, Category::Serif, Category::Display, Category::Handwriting, Category::Monospace];

    /// Google's name for it, which is also what the filter shows.
    pub fn title(self) -> &'static str {
        match self {
            Category::All => "All",
            Category::Sans => "Sans Serif",
            Category::Serif => "Serif",
            Category::Display => "Display",
            Category::Handwriting => "Handwriting",
            Category::Monospace => "Monospace",
        }
    }
    pub fn parse(s: &str) -> Category {
        Category::ALL.into_iter().find(|c| *c != Category::All && c.title() == s).unwrap_or(Category::Sans)
    }
    pub fn short(self) -> &'static str {
        match self {
            Category::Sans => "Sans",
            Category::Handwriting => "Script",
            Category::Monospace => "Mono",
            c => c.title(),
        }
    }
    pub fn css(self) -> &'static str {
        match self {
            Category::Serif => "serif",
            Category::Monospace => "monospace",
            Category::Handwriting => "cursive",
            _ => "sans-serif",
        }
    }
}

/// A weight and style. Ordered upright first, then by weight.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Variant { pub italic: bool, pub weight: i32 }

impl Variant {
    pub const REGULAR: Variant = Variant { italic: false, weight: 400 };
    /// Google's keys: "400", "700i".
    pub fn parse(key: &str) -> Option<Variant> {
        let (number, italic) = key.strip_suffix('i').map_or((key, false), |k| (k, true));
        Some(Variant { italic, weight: number.parse().ok()? })
    }
    pub fn name(self) -> String {
        let weight = weight_name(self.weight);
        match (self.italic, self.weight) {
            (false, _) => weight.into(),
            (true, 400) => "Italic".into(),
            (true, _) => format!("{weight} Italic"),
        }
    }
}

pub fn weight_name(w: i32) -> &'static str {
    match w {
        ..150 => "Thin",
        ..250 => "Extra Light",
        ..350 => "Light",
        ..450 => "Regular",
        ..550 => "Medium",
        ..650 => "Semibold",
        ..750 => "Bold",
        ..850 => "Extra Bold",
        _ => "Black",
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source { Google, Installed }

#[derive(Clone, PartialEq, Debug)]
pub struct Family {
    pub name: String,
    pub category: Category,
    pub variants: Vec<Variant>,
    pub popularity: i64,
    pub source: Source,
}

impl Family {
    /// Installed families are prefixed so they never collide with Google's.
    pub fn id(&self) -> String {
        match self.source {
            Source::Google => self.name.clone(),
            Source::Installed => format!("local:{}", self.name),
        }
    }
    pub fn styles(&self) -> String {
        if self.variants.len() == 1 { "1 style".into() } else { format!("{} styles", self.variants.len()) }
    }
    pub fn css_stack(&self) -> String {
        format!("\"{}\", {}", self.name, self.category.css())
    }
}

/// How the site sets its fonts, read from the page, so export can match it.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct SiteStack {
    pub tailwind: i64,
    pub next: bool,
    pub next_font: bool,
    pub head_var: Option<String>,
    pub body_var: Option<String>,
    pub google_link: bool,
    pub platform: Option<String>,
}

impl SiteStack {
    /// "Next.js with next/font, Tailwind 4", or nothing when nothing was recognised.
    pub fn summary(&self) -> Option<String> {
        let mut parts = vec![];
        if self.next { parts.push(if self.next_font { "Next.js with next/font" } else { "Next.js" }.to_string()); }
        if self.tailwind > 0 { parts.push(format!("Tailwind {}", self.tailwind)); }
        let mut vars: Vec<&str> = [&self.head_var, &self.body_var].into_iter().flatten().map(String::as_str).collect();
        vars.sort();
        vars.dedup();
        if !vars.is_empty() { parts.push(format!("{}{}", if vars.len() == 1 { "the font variable " } else { "font variables " }, vars.join(", "))); }
        if self.google_link { parts.push("a Google Fonts link".into()); }
        if parts.is_empty() { None } else { Some(parts.join(", ")) }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Device { Desktop, Tablet, Mobile, Custom(u32) }

/// Widths to choose from, by the devices that have them.
pub const WIDTHS: [&[(&str, u32)]; 3] = [
    &[("Small Android", 360), ("iPhone SE", 375), ("iPhone 14", 390), ("iPhone 17", 402), ("iPhone 17 Pro Max", 440)],
    &[("iPad mini", 744), ("iPad Air 11″", 820), ("iPad Pro 13″", 1032)],
    &[("Small Laptop", 1280), ("Laptop", 1440), ("Large Display", 1920)],
];

impl Device {
    pub const ALL: [(Device, &'static str, &'static str); 3] = [
        (Device::Desktop, "Desktop", "desktopcomputer"),
        (Device::Tablet, "Tablet", "ipad"),
        (Device::Mobile, "Mobile", "iphone"),
    ];
    /// The width the page is laid out at; none fills the pane. Compared panes are narrow, so
    /// desktop is laid out at a laptop's width there and scaled down.
    pub fn viewport(self, comparing: bool) -> Option<f32> {
        match self {
            Device::Desktop => comparing.then_some(1280.0),
            Device::Tablet => Some(820.0),
            Device::Mobile => Some(390.0),
            Device::Custom(w) => Some(w as f32),
        }
    }
    /// A width of one's own, or the device it belongs to.
    pub fn of_width(width: u32) -> Device {
        match width.clamp(240, 3840) { 820 => Device::Tablet, 390 => Device::Mobile, w => Device::Custom(w) }
    }
    pub fn is_phone(self) -> bool { self.viewport(false).is_some_and(|w| w < 600.0) }
}

/// Text that can have its own font: "site", "head", "body", or something picked ("pick3").
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Slot {
    pub id: String,
    pub stack: String,
    pub primary: String,
    pub chars: i64,
    pub variants: Vec<Variant>,
    pub sample: String,
    pub size: f64,
    pub sizes: Vec<f64>,
    pub leading: f64,
    // Picked text only.
    pub selector: Option<String>,
    pub count: i64,
    pub similar: i64,
    pub all: bool,
    pub tag: String,
    pub layered: i64,
    pub text: String,
    /// A text style rather than picked text: a heading level ("h2") or a body size ("b16").
    pub level: Option<String>,
    pub level_name: Option<String>,
}

impl Slot {
    pub fn from_json(d: &Value, id: &str) -> Option<Slot> {
        let stack = string(d, "stack");
        Some(Slot {
            id: d.get(id)?.as_str()?.to_string(),
            primary: d.get("primary").and_then(Value::as_str).unwrap_or(&stack).to_string(),
            stack,
            chars: int(d, "chars", 0),
            variants: strings(d, "variants").iter().filter_map(|k| Variant::parse(k)).collect(),
            sample: string(d, "sample"),
            size: number(d, "size").unwrap_or(16.0),
            sizes: d.get("sizes").and_then(Value::as_array).unwrap_or(&[]).iter().filter_map(Value::as_f64).collect(),
            leading: number(d, "leading").unwrap_or(1.2),
            selector: optional(d, "label"),
            count: int(d, "count", 1),
            similar: int(d, "similarCount", 1),
            all: flag(d, "scopeAll"),
            tag: string(d, "tag"),
            layered: int(d, "layered", 0),
            text: string(d, "text"),
            level: optional(d, "level"),
            level_name: optional(d, "levelName"),
        })
    }

    pub fn is_site(&self) -> bool { self.id == "site" }
    pub fn is_pick(&self) -> bool { self.id.starts_with("pick") }

    pub fn title(&self) -> String {
        match self.id.as_str() {
            "site" => "Entire Site".into(),
            "head" => "All Headlines".into(),
            "body" => "All Body Text".into(),
            _ => match (&self.level, &self.level_name) {
                (Some(_), Some(name)) => name.clone(),
                (Some(level), None) => format!("Heading {}", &level[1..]),
                _ if self.sample.is_empty() => self.selector.clone().unwrap_or("Selection".into()),
                _ => format!("“{}”", self.sample),
            },
        }
    }

    /// "Heading 1 · 48px"
    pub fn kind(&self) -> String {
        let kind = match self.tag.as_str() {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => format!("Heading {}", &self.tag[1..]),
            "a" => "Link".into(),
            "button" => "Button".into(),
            "p" => "Paragraph".into(),
            "li" => "List item".into(),
            "label" => "Label".into(),
            _ => "Text".into(),
        };
        format!("{kind} · {}px", fmt(self.size))
    }

    pub fn css_selector(&self) -> &str {
        match self.id.as_str() {
            "site" => "body, h1, h2, h3, h4, h5, h6, button, input, select, textarea",
            "head" => "h1, h2, h3, h4, h5, h6",
            "body" => "body",
            _ => self.selector.as_deref().unwrap_or("*"),
        }
    }

    pub fn display_name(&self) -> String {
        match self.primary.to_lowercase().as_str() {
            "-apple-system" | "system-ui" | "blinkmacsystemfont" | "ui-sans-serif" => "System UI".into(),
            "sans-serif" => "Default Sans".into(),
            "serif" => "Default Serif".into(),
            "monospace" | "ui-monospace" => "Default Mono".into(),
            "" => "—".into(),
            _ => self.primary.clone(),
        }
    }
}

/// A heading level or body size the page uses.
#[derive(Clone, PartialEq, Debug)]
pub struct Level { pub key: String, pub role: String, pub name: String, pub count: i64, pub size: f64 }

#[derive(Clone, Default, PartialEq, Debug)]
pub struct PickEdit { pub text: Option<String>, pub hidden: bool }

#[derive(Clone, PartialEq, Debug)]
pub struct TypeSettings {
    /// Multiplies every original size, so headings keep their proportions.
    pub scale: f64,
    pub line_height: Option<f64>,
    /// Percent of the font size, as in Figma.
    pub tracking: f64,
    pub weight: Option<i32>,
}

impl Default for TypeSettings {
    fn default() -> Self { TypeSettings { scale: 1.0, line_height: None, tracking: 0.0, weight: None } }
}

impl TypeSettings {
    pub fn is_default(&self) -> bool {
        (self.scale - 1.0).abs() < 0.001 && self.line_height.is_none() && self.tracking == 0.0 && self.weight.is_none()
    }
    /// The faces to load: the ones the text uses, or the chosen weight.
    pub fn wanted(variants: &[Variant], weight: Option<i32>) -> Vec<Variant> {
        let Some(weight) = weight else { return variants.to_vec() };
        let mut out = vec![Variant { italic: false, weight }];
        if variants.iter().any(|v| v.italic) {
            out.push(Variant { italic: true, weight });
        }
        out
    }
}

/// The type choices for one page, by slot id.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Choices {
    /// Slot id to family id.
    pub fonts: BTreeMap<String, String>,
    pub settings: BTreeMap<String, TypeSettings>,
    pub edits: BTreeMap<String, PickEdit>,
}

impl Choices {
    pub fn changed(&self, id: &str) -> bool {
        self.fonts.contains_key(id)
            || self.settings.get(id).is_some_and(|s| !s.is_default())
            || self.edits.get(id).is_some_and(|e| *e != PickEdit::default())
    }
    pub fn settings(&self, id: &str) -> TypeSettings { self.settings.get(id).cloned().unwrap_or_default() }
    pub fn forget(&mut self, id: &str) {
        self.fonts.remove(id);
        self.settings.remove(id);
        self.edits.remove(id);
    }
}

/// At most two decimals, and none for whole numbers.
pub fn fmt(v: f64) -> String { format!("{}", (v * 100.0).round() / 100.0) }

pub fn js(s: &str) -> String { Value::String(s.to_string()).to_string() }

pub fn string(d: &Value, key: &str) -> String { optional(d, key).unwrap_or_default() }
pub fn optional(d: &Value, key: &str) -> Option<String> { Some(d.get(key)?.as_str()?.to_string()) }
pub fn number(d: &Value, key: &str) -> Option<f64> { d.get(key)?.as_f64() }
pub fn int(d: &Value, key: &str, missing: i64) -> i64 { number(d, key).map_or(missing, |n| n as i64) }
/// NSJSONSerialization writes JavaScript's true as true, or as 1 where it lost the type.
pub fn flag(d: &Value, key: &str) -> bool {
    d.get(key).is_some_and(|v| v.as_bool().unwrap_or(v.as_f64() == Some(1.0)))
}
fn strings(d: &Value, key: &str) -> Vec<String> {
    d.get(key).and_then(Value::as_array).unwrap_or(&[]).iter().filter_map(|v| v.as_str().map(String::from)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_find_their_device() {
        assert_eq!(Device::of_width(820), Device::Tablet);
        assert_eq!(Device::of_width(1100).viewport(false), Some(1100.0));
        assert_eq!(Device::of_width(5), Device::Custom(240));
        assert!(Device::of_width(430).is_phone() && !Device::of_width(744).is_phone() && !Device::Desktop.is_phone());
    }
}
