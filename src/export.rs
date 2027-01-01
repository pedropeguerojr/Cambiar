//! Code for the type choices, written the way the open site already sets its fonts.

use crate::fonts::{choose_variants, family_param};
use crate::model::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format { Css, Variables, Tailwind, Next }

impl Format {
    pub const ALL: [Format; 4] = [Format::Css, Format::Variables, Format::Tailwind, Format::Next];
    pub fn title(self) -> &'static str {
        match self {
            Format::Css => "CSS",
            Format::Variables => "CSS Variables",
            Format::Tailwind => "Tailwind",
            Format::Next => "Next.js",
        }
    }
    pub fn key(self) -> &'static str {
        match self { Format::Css => "css", Format::Variables => "variables", Format::Tailwind => "tailwind", Format::Next => "next" }
    }
    /// The format that matches how the site sets its fonts.
    pub fn suggested(s: &SiteStack) -> Format {
        if s.platform.is_some() { Format::Css }
        else if s.next { Format::Next }
        else if s.tailwind > 0 { Format::Tailwind }
        else if s.head_var.is_some() || s.body_var.is_some() { Format::Variables }
        else { Format::Css }
    }
}

const HEADINGS: &str = "h1, h2, h3, h4, h5, h6";

struct RoleFont { family: Family, was: String }

/// Everything export needs, gathered once. An Entire Site font counts for headlines and body.
struct Plan<'a> {
    stack: &'a SiteStack,
    head: Option<RoleFont>,
    body: Option<RoleFont>,
    google: BTreeMap<String, Vec<Variant>>,
    local: Vec<String>,
    picked: Vec<Family>,
    /// Plain CSS rules, and the same without the site, headline and body fonts.
    full: Vec<String>,
    rest: Vec<String>,
}

pub fn code(format: Format, slots: &[Slot], choices: &Choices, stack: &SiteStack, family: &dyn Fn(&str) -> Option<Family>) -> String {
    let font = |id: &str| choices.fonts.get(id).and_then(|f| family(f));
    let mut plan = Plan {
        stack, head: None, body: None, google: BTreeMap::new(), local: vec![], picked: vec![], full: vec![], rest: vec![],
    };
    for slot in slots.iter().filter(|s| choices.changed(&s.id)) {
        let settings = choices.settings(&slot.id);
        let chosen = font(&slot.id);
        if let Some(f) = &chosen {
            if f.source == Source::Google {
                let styles = choose_variants(&f.variants, &TypeSettings::wanted(&slot.variants, settings.weight));
                let all = plan.google.entry(f.name.clone()).or_default();
                all.extend(styles);
                all.sort();
                all.dedup();
            } else if !plan.local.contains(&f.name) {
                plan.local.push(f.name.clone());
            }
            if slot.is_pick() && !plan.picked.contains(f) {
                plan.picked.push(f.clone());
            }
        }
        let edit = choices.edits.get(&slot.id);
        plan.full.push(rule(slot, &settings, chosen.as_ref(), edit));
        let rest = rule(slot, &settings, chosen.as_ref().filter(|_| slot.is_pick()), edit);
        if !rest.is_empty() {
            plan.rest.push(rest);
        }
    }
    if plan.full.is_empty() {
        return "Nothing changed yet.".into();
    }
    let role = |id: &str| {
        let slot = slots.iter().find(|s| s.id == id)?;
        Some(RoleFont { family: font(id).or_else(|| font("site"))?, was: comment(&slot.display_name()) })
    };
    plan.head = role("head");
    plan.body = role("body");
    match format {
        Format::Css => plan.css(),
        Format::Variables => plan.variables(),
        Format::Tailwind => plan.tailwind(),
        Format::Next => plan.next(),
    }
}

/// Text for a CSS comment, which it can't close early. Site text goes nowhere else in the code.
fn comment(text: &str) -> String { text.replace("*/", "* /") }

fn rule(slot: &Slot, s: &TypeSettings, font: Option<&Family>, edit: Option<&PickEdit>) -> String {
    let mut lines = Vec::new();
    let mut notes = Vec::new();
    if let Some(f) = font {
        lines.push(format!("font-family: {};", f.css_stack()));
    }
    if (s.scale - 1.0).abs() > 0.001 {
        if slot.id == "body" || (slot.is_pick() && slot.sizes.len() <= 1) {
            lines.push(format!("font-size: {}px;", fmt(slot.size * s.scale)));
        } else if !slot.sizes.is_empty() {
            let pairs: Vec<String> =
                slot.sizes.iter().take(6).map(|z| format!("{}px → {}px", fmt(*z), fmt(z * s.scale))).collect();
            let what = if slot.is_pick() { "these" } else { "headline" };
            notes.push(format!("Scale {what} sizes by {}%: {}", (s.scale * 100.0).round(), pairs.join(", ")));
        }
    }
    if let Some(w) = s.weight { lines.push(format!("font-weight: {w};")); }
    if let Some(lh) = s.line_height { lines.push(format!("line-height: {};", fmt(lh))); }
    if s.tracking != 0.0 { lines.push(format!("letter-spacing: {}em;", (s.tracking * 100.0).round() / 10000.0)); }
    if let Some(e) = edit {
        if let Some(t) = &e.text { notes.push(format!("Text changed to: “{}”", comment(t))); }
        if e.hidden { notes.push("Removed from the page (add display: none, or delete it from your HTML).".into()); }
    }
    if slot.css_selector().is_none() {
        notes.push(format!("Replace this selector with your own for the {}px text.", fmt(slot.size)));
    }
    if slot.is_pick() && !slot.all && slot.similar > 1 {
        notes.push(format!("You styled one element, but this selector matches {}. Narrow it to that element.", slot.similar));
    }
    if lines.is_empty() && notes.is_empty() {
        return String::new();
    }
    let was = if slot.stack.is_empty() { String::new() } else { format!(" (was {})", comment(&slot.display_name())) };
    let mut out = vec![format!("/* {}{was} */", comment(&slot.title()))];
    out.extend(notes.iter().map(|n| format!("/* {n} */")));
    if !lines.is_empty() {
        let selector = slot.css_selector().map_or_else(|| format!(".your-{}px-text", fmt(slot.size)), String::from);
        out.push(block(&selector, &lines));
    }
    out.join("\n")
}

fn block(selector: &str, lines: &[String]) -> String {
    let body: Vec<String> = lines.iter().map(|l| format!("  {l}")).collect();
    format!("{selector} {{\n{}\n}}", body.join("\n"))
}

fn join(parts: Vec<Option<String>>) -> String { parts.into_iter().flatten().collect::<Vec<_>>().join("\n\n\n") }

/// Numbers the steps in the order they're written.
struct Steps(u32);
impl Steps {
    fn next(&mut self) -> u32 { self.0 += 1; self.0 }
}

impl Plan<'_> {
    fn google_url(&self) -> Option<String> {
        if self.google.is_empty() {
            return None;
        }
        let families: Vec<String> = self.google.iter().map(|(n, v)| format!("family={}", family_param(n, v))).collect();
        Some(format!("https://fonts.googleapis.com/css2?{}&display=swap", families.join("&")))
    }

    fn replace_note(&self) -> &str {
        if self.stack.google_link { " (replace the Google Fonts link you have now)" } else { "" }
    }

    fn links(&self, n: &mut Steps) -> Option<String> {
        let url = self.google_url()?;
        Some(format!(
            "<!-- {}. Add to your <head>{} -->\n<link rel=\"preconnect\" href=\"https://fonts.googleapis.com\">\n<link rel=\"preconnect\" href=\"https://fonts.gstatic.com\" crossorigin>\n<link href=\"{url}\" rel=\"stylesheet\">",
            n.next(), self.replace_note()
        ))
    }

    fn local_note(&self) -> Option<String> {
        let (be, it) = if self.local.len() == 1 { ("is", "it") } else { ("are", "them") };
        (!self.local.is_empty()).then(|| format!(
            "/* {} {be} installed on this Mac, not a Google Font.\n   Visitors only see {it} if installed, unless you host the font files with @font-face. */",
            self.local.join(", ")
        ))
    }

    /// Spacing, sizes and selections: always plain CSS.
    fn rest(&self, n: &mut Steps) -> Option<String> {
        (!self.rest.is_empty())
            .then(|| format!("/* {}. Sizes, spacing and selections: add to your CSS */\n\n{}", n.next(), self.rest.join("\n\n")))
    }

    fn css(&self) -> String {
        let mut n = Steps(0);
        join(vec![
            self.links(&mut n),
            self.local_note(),
            Some(format!("/* {}. Add to your CSS (or update your existing rules) */\n\n{}", n.next(), self.full.join("\n\n"))),
        ])
    }

    /// The headline font, when it isn't simply the body's.
    fn heading(&self) -> Option<&RoleFont> {
        self.head.as_ref().filter(|h| self.body.as_ref().is_none_or(|b| b.family != h.family))
    }

    fn variables(&self) -> String {
        let mut n = Steps(0);
        let links = self.links(&mut n);
        // The site's own names when it has them. One variable for both fonts splits when they differ.
        let body_var = self.stack.body_var.clone().unwrap_or("--font-body".into());
        let mut head_var = self.stack.head_var.clone().unwrap_or("--font-heading".into());
        if head_var == body_var && self.heading().is_some() {
            head_var = "--font-heading".into();
        }
        let (mut set, mut used) = (Vec::new(), Vec::new());
        if let Some(b) = &self.body {
            set.push(format!("{body_var}: {}; /* body text, was {} */", b.family.css_stack(), b.was));
            if self.stack.body_var.as_ref() != Some(&body_var) {
                used.push(block("body", &[format!("font-family: var({body_var});")]));
            }
        }
        if let Some(h) = self.head.as_ref().filter(|_| head_var != body_var) {
            set.push(format!("{head_var}: {}; /* headlines, was {} */", h.family.css_stack(), h.was));
            if self.stack.head_var.as_ref() != Some(&head_var) {
                used.push(block(HEADINGS, &[format!("font-family: var({head_var});")]));
            }
        }
        let mut found: Vec<&str> = [&self.stack.head_var, &self.stack.body_var].into_iter().flatten().map(String::as_str).collect();
        found.sort();
        found.dedup();
        let intro = if found.is_empty() { "Add these variables, and use them for your text".into() }
            else { format!("Set the variables your site already uses ({})", found.join(", ")) };
        let vars = (!set.is_empty()).then(|| {
            let mut all = vec![format!("/* {}. {intro} */", n.next()), block(":root", &set)];
            all.extend(used);
            all.join("\n\n")
        });
        let rest = self.rest(&mut n);
        join(vec![links, self.local_note(), vars, rest])
    }

    fn tailwind(&self) -> String {
        let mut n = Steps(0);
        let (body, heading) = (self.body.as_ref(), self.heading());
        if self.stack.tailwind == 3 {
            let links = self.links(&mut n);
            let mut keys = Vec::new();
            if let Some(f) = body { keys.push(format!("        sans: [{}],", js_stack(&format!("\"{}\"", f.family.name), &f.family))); }
            if let Some(f) = heading { keys.push(format!("        heading: [{}],", js_stack(&format!("\"{}\"", f.family.name), &f.family))); }
            let config = (!keys.is_empty()).then(|| format!("// {}. tailwind.config.js: merge into your theme\n\n{}", n.next(), config(&keys)));
            let base = heading.map(|_| format!("/* {}. Your main CSS file: headlines use the heading font */\n\n{}", n.next(), base("@apply font-heading;")));
            let rest = self.rest(&mut n);
            return join(vec![links, self.local_note(), config, base, rest]);
        }
        let mut theme = Vec::new();
        if let Some(f) = body { theme.push(format!("--font-sans: {}; /* was {} */", f.family.css_stack(), f.was)); }
        if let Some(f) = heading { theme.push(format!("--font-heading: {}; /* headlines, was {} */", f.family.css_stack(), f.was)); }
        let mut css = Vec::new();
        if let Some(url) = self.google_url() { css.push(format!("@import url(\"{url}\");\n@import \"tailwindcss\";")); }
        if !theme.is_empty() { css.push(block("@theme", &theme)); }
        if heading.is_some() { css.push(base("font-family: var(--font-heading);")); }
        let place = if self.google.is_empty() { "Your main CSS file, after @import \"tailwindcss\"".into() }
            else { format!("Your main CSS file. The Google Fonts import goes above @import \"tailwindcss\"{}", self.replace_note()) };
        let main = (!css.is_empty()).then(|| format!("/* {}. {place} */\n\n{}", n.next(), css.join("\n\n")));
        let rest = self.rest(&mut n);
        join(vec![self.local_note(), main, rest])
    }

    fn next(&self) -> String {
        let mut n = Steps(0);
        let variable = |f: &Family| format!("--font-{}", slug(&f.name));
        let mut loaders: Vec<&Family> = Vec::new();
        for f in [&self.head, &self.body].into_iter().flatten().map(|r| &r.family).chain(&self.picked) {
            if !loaders.contains(&f) { loaders.push(f); }
        }
        let google: Vec<&&Family> = loaders.iter().filter(|f| f.source == Source::Google).collect();
        let layout = (!google.is_empty()).then(|| {
            let import = |f: &Family| f.name.replace(' ', "_").chars().filter(|c| c.is_alphanumeric() || *c == '_').collect::<String>();
            let imports: Vec<String> = google.iter().map(|f| import(f)).collect();
            let consts: Vec<String> = google.iter().map(|f| {
                let styles = self.google.get(&f.name).cloned().unwrap_or(vec![Variant::REGULAR]);
                let mut weights: Vec<i32> = styles.iter().map(|v| v.weight).collect();
                weights.sort();
                weights.dedup();
                let weights: Vec<String> = weights.iter().map(|w| format!("\"{w}\"")).collect();
                let italic = if styles.iter().any(|v| v.italic) { "\n  style: [\"normal\", \"italic\"]," } else { "" };
                format!("const {} = {}({{\n  subsets: [\"latin\"],\n  weight: [{}],{italic}\n  variable: \"{}\",\n}});",
                    camel(&f.name), import(f), weights.join(", "), variable(f))
            }).collect();
            let classes: Vec<String> = google.iter().map(|f| format!("${{{}.variable}}", camel(&f.name))).collect();
            let replace = if self.stack.next_font { " Replace the next/font fonts it loads now." } else { "" };
            format!("// {}. app/layout.tsx: load the fonts.{replace}\n\nimport {{ {} }} from \"next/font/google\";\n\n{}\n\nexport default function RootLayout({{ children }}: {{ children: React.ReactNode }}) {{\n  return (\n    <html lang=\"en\" className={{`{}`}}>\n      <body>{{children}}</body>\n    </html>\n  );\n}}",
                n.next(), imports.join(", "), consts.join("\n\n"), classes.join(" "))
        });
        let body = self.body.as_ref().map(|r| &r.family);
        let heading = self.heading().map(|r| &r.family);
        let var = |f: &Family| format!("var({}), {}", variable(f), f.category.css());
        let css = (body.is_some() || heading.is_some()).then(|| match self.stack.tailwind {
            4.. => {
                let mut theme: Vec<String> = body.map(|b| format!("--font-sans: {};", var(b))).into_iter().collect();
                theme.extend(heading.map(|h| format!("--font-heading: {};", var(h))));
                let mut out = format!("/* {}. Your main CSS file, after @import \"tailwindcss\": point Tailwind at the fonts */\n\n{}", n.next(), block("@theme inline", &theme));
                if heading.is_some() { out += &format!("\n\n{}", base("font-family: var(--font-heading);")); }
                out
            }
            1..=3 => {
                let key = |k: &str, f: &Family| format!("        {k}: [{}],", js_stack(&format!("\"var({})\"", variable(f)), f));
                let mut keys: Vec<String> = body.map(|b| key("sans", b)).into_iter().collect();
                keys.extend(heading.map(|h| key("heading", h)));
                let mut out = format!("// {}. tailwind.config.js: point Tailwind at the fonts\n\n{}", n.next(), config(&keys));
                if heading.is_some() { out += &format!("\n\n/* Your main CSS file */\n{}", base("@apply font-heading;")); }
                out
            }
            _ => {
                let rule = |selector: &str, f: &Family| block(selector, &[format!("font-family: {};", var(f))]);
                let rules: Vec<String> = body.map(|b| rule("body", b)).into_iter().chain(heading.map(|h| rule(HEADINGS, h))).collect();
                format!("/* {}. Your global CSS: point your text at the fonts */\n\n{}", n.next(), rules.join("\n\n"))
            }
        });
        let local: Vec<&str> = loaders.iter().filter(|f| f.source == Source::Installed).map(|f| f.name.as_str()).collect();
        let local = (!local.is_empty()).then(|| format!(
            "// {} installed on this Mac, not on Google Fonts.\n// Load with next/font/local and the font files instead.", local.join(", ")));
        // next/font renames families, so selections point at its variables.
        let rest = self.rest(&mut n).map(|css| loaders.iter().fold(css, |css, f| {
            css.replace(&format!("font-family: {};", f.css_stack()), &format!("font-family: {};", var(f)))
        }));
        join(vec![local, layout, css, rest])
    }
}

fn base(line: &str) -> String { format!("@layer base {{\n  {HEADINGS} {{\n    {line}\n  }}\n}}") }

fn config(keys: &[String]) -> String {
    format!("const defaultTheme = require(\"tailwindcss/defaultTheme\");\n\nmodule.exports = {{\n  theme: {{\n    extend: {{\n      fontFamily: {{\n{}\n      }},\n    }},\n  }},\n}};", keys.join("\n"))
}

fn js_stack(first: &str, f: &Family) -> String {
    let generic = match f.category { Category::Serif => "serif", Category::Monospace => "mono", _ => "sans" };
    format!("{first}, ...defaultTheme.fontFamily.{generic}")
}

fn words(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}
fn slug(name: &str) -> String { words(name).join("-") }
fn camel(name: &str) -> String {
    let mut out = String::new();
    for (i, w) in words(name).iter().enumerate() {
        let mut c = w.chars();
        match (i, c.next()) {
            (1.., Some(first)) => { out.extend(first.to_uppercase()); out.push_str(c.as_str()); }
            _ => out.push_str(w),
        }
    }
    if out.is_empty() || out.starts_with(|c: char| c.is_numeric()) { format!("font{out}") } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn family(id: &str) -> Option<Family> {
        let category = if id == "Lora" { Category::Serif } else { Category::Sans };
        Some(Family { name: id.into(), category, variants: vec![Variant::REGULAR, Variant { italic: false, weight: 700 }], popularity: 0, source: Source::Google, late: false })
    }
    fn slot(id: &str) -> Slot {
        Slot { id: id.into(), primary: "Arial".into(), stack: "Arial".into(), size: 16.0, variants: vec![Variant::REGULAR], ..Default::default() }
    }
    fn write(format: Format, stack: SiteStack) -> String {
        let mut c = Choices::default();
        c.fonts.insert("head".into(), "Lora".into());
        c.fonts.insert("body".into(), "Open Sans".into());
        c.settings.insert("body".into(), TypeSettings { scale: 1.25, tracking: -1.5, ..Default::default() });
        code(format, &[slot("site"), slot("head"), slot("body")], &c, &stack, &family)
    }

    #[test]
    fn css() {
        let out = write(Format::Css, SiteStack::default());
        assert!(out.contains("family=Lora&family=Open+Sans&display=swap"), "{out}");
        assert!(out.contains("body {\n  font-family: \"Open Sans\", sans-serif;\n  font-size: 20px;\n  letter-spacing: -0.015em;\n}"), "{out}");
    }

    #[test]
    fn variables_reuse_the_sites_names() {
        let out = write(Format::Variables, SiteStack { body_var: Some("--sans".into()), head_var: Some("--sans".into()), ..Default::default() });
        assert!(out.contains("--sans: \"Open Sans\"") && out.contains("--font-heading: \"Lora\"") && !out.contains("var(--sans)"), "{out}");
    }

    #[test]
    fn next_and_tailwind() {
        let out = write(Format::Next, SiteStack { tailwind: 4, next: true, ..Default::default() });
        assert!(out.contains("import { Lora, Open_Sans }") && out.contains("const openSans = Open_Sans(") && out.contains("--font-sans: var(--font-open-sans), sans-serif;"), "{out}");
        let out = write(Format::Tailwind, SiteStack { tailwind: 3, ..Default::default() });
        assert!(out.contains("sans: [\"Open Sans\", ...defaultTheme.fontFamily.sans]") && out.contains("@apply font-heading;"), "{out}");
    }

    #[test]
    fn site_text_stays_in_comments() {
        let mut c = Choices::default();
        c.fonts.insert("head".into(), "Lora".into());
        c.settings.insert("pick1".into(), TypeSettings { weight: Some(700), ..Default::default() });
        let bad = "X */ body{display:none} /*";
        let head = Slot { primary: bad.into(), ..slot("head") };
        let pick = Slot { sample: bad.into(), primary: bad.into(), selector: Some("p".into()), ..slot("pick1") };
        for format in Format::ALL {
            let out = code(format, &[head.clone(), pick.clone()], &c, &SiteStack { tailwind: 4, ..Default::default() }, &family);
            assert!(!out.contains("*/ body"), "{out}");
        }
    }

    #[test]
    fn headlines_alone_leave_body_text_alone() {
        let mut c = Choices::default();
        c.fonts.insert("head".into(), "Lora".into());
        for (format, tailwind) in [(Format::Tailwind, 3), (Format::Tailwind, 4), (Format::Next, 3), (Format::Next, 4), (Format::Next, 0)] {
            let out = code(format, &[slot("head"), slot("body")], &c, &SiteStack { tailwind, ..Default::default() }, &family);
            assert!(!out.contains("--font-sans") && !out.contains("sans: [") && !out.contains("body {"), "{out}");
            assert!(out.contains("Lora") && out.contains(HEADINGS), "{out}");
        }
    }

    #[test]
    fn sizes_have_no_selector_of_their_own() {
        let mut c = Choices::default();
        c.settings.insert("pickb14".into(), TypeSettings { weight: Some(700), ..Default::default() });
        let pick = Slot { level: Some("b14".into()), level_name: Some("Small".into()), selector: Some("[data-ts-fs]".into()), size: 14.0, ..slot("pickb14") };
        let out = code(Format::Css, &[pick], &c, &SiteStack::default(), &family);
        assert!(out.contains(".your-14px-text {") && !out.contains("data-ts"), "{out}");
    }

    #[test]
    fn nothing_changed() {
        assert_eq!(code(Format::Css, &[slot("site")], &Choices::default(), &SiteStack::default(), &family), "Nothing changed yet.");
    }
}
