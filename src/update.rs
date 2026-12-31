//! Check for Updates: asks the public downloads page for its newest release and offers it. The
//! download opens in the browser and is installed by hand: updating in place needs an app signed
//! with a Developer ID.

use crate::shell::Shell;
use crate::mac::{save_text, saved_text};
use coffee::http::Request;
use coffee::json::Value;
use coffee::*;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The GitHub project whose releases hold the finished app. It has to be public to be seen.
const PROJECT: &str = "pedropeguerojr/cambiar-downloads";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const DAY: u64 = 24 * 60 * 60;

#[derive(Debug, PartialEq)]
struct Release { version: String, notes: String, download: String }

/// Looks once a day while the app is open, and says something only when there is a new version.
pub fn start(shell: Entity<Shell>, cx: &mut Cx) {
    // A build being worked on asks only when told to.
    if cfg!(debug_assertions) { return }
    cx.after(Duration::from_secs(5), &shell, |_: &mut Shell, cx| quietly(cx)).detach();
    cx.every(Duration::from_secs(60 * 60), &shell, |_: &mut Shell, cx| quietly(cx)).detach();
}

fn quietly(cx: &mut Cx) {
    let last: u64 = saved_text("updateChecked").parse().unwrap_or(0);
    // Not while the welcome is up, nor with no window to go with it.
    if cx.windows().len() != 1 || now().saturating_sub(last) < DAY { return }
    check(cx.entity::<Shell>(), false, cx);
}

/// `asked` is whether someone chose the menu item, and so is owed an answer whatever it is.
pub fn check(shell: Entity<Shell>, asked: bool, cx: &mut Cx) {
    let request = Request::get(&address()).header("Accept", "application/vnd.github+json").header("User-Agent", "Cambiar")
        .timeout(Duration::from_secs(15)).max_bytes(1 << 20);
    request.send(cx, move |answer, cx| {
        if !shell.is_alive(cx) { return }
        let found = match answer {
            Ok(r) if r.status == 200 => release(&String::from_utf8_lossy(&r.body)).ok_or("The downloads page sent something Cambiar couldn’t read. Try again later."),
            Ok(r) if r.status == 404 => Err("The downloads page isn’t available. Try again later."),
            Ok(_) => Err("The downloads page is busy. Try again later."),
            Err(_) => Err("Check your internet connection, then try again."),
        };
        if found.is_ok() { save_text("updateChecked", &now().to_string()); }
        match found {
            Ok(new) if newer(&new.version, VERSION) => if asked || saved_text("updateSkipped") != new.version { offer(shell, new, cx) },
            Ok(_) if asked => tell(shell, "You’re up to date", &format!("Cambiar {VERSION} is the newest version."), cx),
            Err(why) if asked => tell(shell, "Couldn’t check for updates", why, cx),
            _ => {}
        }
    }).detach();
}

fn tell(shell: Entity<Shell>, title: &str, message: &str, cx: &mut Cx) {
    cx.alert(Alert::new(title).message(message).button("OK").modal(), &shell, |_: &mut Shell, _, _| {});
}

fn offer(shell: Entity<Shell>, new: Release, cx: &mut Cx) {
    let mut message = format!("You have {VERSION}.");
    if !new.notes.is_empty() { message += &format!("\n\nWhat’s new:\n{}", new.notes); }
    message += "\n\nTo update, download it, quit Cambiar, then open the download and drag the new Cambiar into Applications.";
    let alert = Alert::new(&format!("Cambiar {} is available", new.version)).message(&message)
        .button("Download").button("Later").button("Skip This Version").modal();
    cx.alert(alert, &shell, move |_: &mut Shell, e, cx| match e.button {
        0 => cx.open_url(&new.download),
        2 => save_text("updateSkipped", &new.version),
        _ => {}
    });
}

/// GitHub's description of a release. Only a link on the downloads page itself is ever opened.
fn release(json: &str) -> Option<Release> {
    let json = Value::parse(json).ok()?;
    let version = json.get("tag_name")?.as_str()?.trim_start_matches('v').to_string();
    numbers(&version)?;
    let zip = json.get("assets").and_then(|a| a.as_array()).into_iter().flatten()
        .filter_map(|a| a.get("browser_download_url")?.as_str()).filter(|url| url.starts_with(&releases())).find(|url| url.ends_with(".zip"));
    let download = zip.map_or_else(|| format!("{}latest", releases()), String::from);
    Some(Release { version, notes: plain(json.get("body").and_then(|b| b.as_str()).unwrap_or("")), download })
}

/// Release notes without their Markdown, short enough for an alert.
fn plain(notes: &str) -> String {
    let lines: Vec<String> = notes.lines().map(|l| l.trim().replace("**", "").replace('`', "")).filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| match l.strip_prefix("- ").or(l.strip_prefix("* ")) { Some(rest) => format!("• {rest}"), None => l }).collect();
    let mut short: Vec<String> = lines.iter().take(6).map(|l| if l.chars().count() > 140 { l.chars().take(139).chain(['…']).collect() } else { l.clone() }).collect();
    if lines.len() > 6 { short.push("…and more".into()); }
    short.join("\n")
}

/// The start of every link this may open.
fn releases() -> String { format!("https://github.com/{PROJECT}/releases/") }

fn numbers(version: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = version.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    if parts.len() > 3 { return None }
    Some(std::array::from_fn(|i| parts.get(i).copied().unwrap_or(0)))
}

fn newer(a: &str, b: &str) -> bool { matches!((numbers(a), numbers(b)), (Some(a), Some(b)) if a > b) }

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// Where to ask. A build being worked on can be pointed at a test: `defaults write … updateFeed URL`.
fn address() -> String {
    let test = if cfg!(debug_assertions) { saved_text("updateFeed") } else { String::new() };
    if test.is_empty() { format!("https://api.github.com/repos/{PROJECT}/releases/latest") } else { test }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("1.10.0", "1.9.0") && newer("1.0.1", "1.0.0") && newer("2", "1.9.9"));
        assert!(!newer("1.0.0", "1.0.0") && !newer("1.0", "1.0.0") && !newer("0.9.9", "1.0.0"));
        assert!(!newer("1.1.0-beta", "1.0.0") && !newer("nonsense", "1.0.0"));
    }

    #[test]
    fn reads_a_release() {
        let zip = format!("{}download/v1.1.0/Cambiar-1.1.0.zip", releases());
        let r = release(&format!(r###"{{"tag_name":"v1.1.0","body":"## New\n- **Faster** fonts\n- `Tabs`","assets":[{{"browser_download_url":"{zip}"}}]}}"###)).unwrap();
        assert_eq!(r, Release { version: "1.1.0".into(), notes: "• Faster fonts\n• Tabs".into(), download: zip });
    }

    #[test]
    fn opens_only_its_own_page() {
        for url in ["https://example.com/Cambiar.zip", "https://github.com/pedropeguerojr/cambiar-downloads.evil/releases/x.zip", "file:///x.zip"] {
            let r = release(&format!(r#"{{"tag_name":"v9.0.0","assets":[{{"browser_download_url":"{url}"}}]}}"#)).unwrap();
            assert_eq!(r.download, format!("{}latest", releases()));
        }
        assert!(release("not json").is_none() && release("{}").is_none() && release(r#"{"tag_name":"latest"}"#).is_none());
    }
}
