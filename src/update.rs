//! Updates: asks Cambiar's website for the newest version, and offers it. Updating downloads the new
//! app, checks it, puts it where this one is and opens it. When that can't be done, such as in a
//! folder only an administrator may change, the browser downloads it to install by hand.
//!
//! Every version is signed with a key kept off the website (`release.sh`), so changing what the
//! website serves isn't enough to get anything installed.

use crate::app::Notice;
use crate::mac::{save_text, saved_text};
use crate::shell::Shell;
use coffee::crypto::{sha256_file, verify_ed25519};
use coffee::http::Request;
use coffee::json::Value;
use coffee::*;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Cambiar's website. Copies of Cambiar already out there keep asking here, so it has to stay up.
const SITE: &str = "https://cambiar.pedropeguerojr.com/";
/// The public half of the key that signs updates.
const KEY: &str = "776cb6b708373290cd7aa922b9758e2f6fcd61acbe3df19b7493895222d6a91a";
const BUNDLE: &str = "app.cambiar.Cambiar";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Said to people who opened Cambiar without moving it out of Downloads, where it can't be replaced.
const MOVE: &str = "To update, first move Cambiar to your Applications folder: quit Cambiar, drag it there in Finder, and open it again. After that it can update itself.";
const DAY: u64 = 24 * 60 * 60;
/// Cambiar is under 4 MB to download.
const LARGEST: u64 = 64 << 20;

thread_local! {
    /// Whether an update is being downloaded or installed.
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

#[derive(Clone, Debug, PartialEq)]
struct Release { version: String, notes: String, download: String, sha256: String }

/// Looks once a day while the app is open, and says something only when there is a new version.
pub fn start(shell: Entity<Shell>, cx: &mut Cx) {
    // What the last update left: the version before this one.
    cx.spawn_app(|| { let _ = std::fs::remove_dir_all(workshop()); }, |_, _| {});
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
    if BUSY.get() { return }
    let site = site();
    let request = Request::get(&format!("{site}latest.json")).header("User-Agent", "Cambiar").same_origin()
        .timeout(Duration::from_secs(15)).max_bytes(1 << 20);
    request.send(cx, move |answer, cx| {
        if !shell.is_alive(cx) || BUSY.get() { return }
        let found = match answer {
            Ok(r) if r.status == 200 => release(&String::from_utf8_lossy(&r.body), &site, KEY).ok_or("Cambiar’s website sent something that couldn’t be checked. Try again later."),
            Ok(_) => Err("Cambiar’s website isn’t available. Try again later."),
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
    if !new.notes.is_empty() { message += &format!("\n\nWhat’s new:\n{}", plain(&new.notes)); }
    if !std::env::current_exe().is_ok_and(|p| home(&p).is_some()) {
        message += &format!("\n\n{MOVE}");
        let alert = Alert::new(&format!("Cambiar {} is available", new.version)).message(&message).button("OK").button("Skip This Version").modal();
        return cx.alert(alert, &shell, move |_: &mut Shell, e, _| if e.button == 1 { save_text("updateSkipped", &new.version) });
    }
    message += "\n\nCambiar will close and open again.";
    // Choices live only as long as the window does.
    let tabs = shell.read(cx).tabs.clone();
    if tabs.iter().any(|tab| tab.read(cx).changed()) { message += " Your open pages and font choices won’t come back, so copy any code you want to keep first."; }
    let alert = Alert::new(&format!("Cambiar {} is available", new.version)).message(&message)
        .button("Update").button("Later").button("Skip This Version").modal();
    cx.alert(alert, &shell, move |_: &mut Shell, e, cx| match e.button {
        0 => update(shell, new, cx),
        2 => save_text("updateSkipped", &new.version),
        _ => {}
    });
}

fn update(shell: Entity<Shell>, new: Release, cx: &mut Cx) {
    if BUSY.replace(true) { return }
    let zip = workshop().join("Cambiar.zip");
    let _ = std::fs::remove_dir_all(workshop());
    if std::fs::create_dir_all(workshop()).is_err() { return by_hand(shell, new, cx) }
    let version = new.version.clone();
    on_main(move |cx| say(shell, Some(format!("Downloading Cambiar {version}…")), cx));
    let request = Request::get(&new.download).header("User-Agent", "Cambiar").same_origin().timeout(Duration::from_secs(300)).max_bytes(LARGEST);
    request.download(&zip.clone(), cx, |_, _| {}, move |answer, cx| {
        if !matches!(&answer, Ok(r) if r.status == 200) { return by_hand(shell, new, cx) }
        let wanted = new.clone();
        let work = move || {
            let app = std::env::current_exe().ok().and_then(|p| home(&p)).ok_or("not in a folder it can be replaced in")?;
            install(&zip, &wanted, &app, &workshop()).map(|()| app)
        };
        cx.spawn_app(work, move |installed: Result<PathBuf, String>, cx| match installed {
            Ok(app) => { reopen(&app); cx.quit() }
            Err(why) => { eprintln!("Couldn’t update: {why}"); by_hand(shell, new, cx) }
        });
    }).detach();
}

/// A line over the page while it works; `None` takes it away.
fn say(shell: Entity<Shell>, message: Option<String>, cx: &mut Cx) {
    if !shell.is_alive(cx) { return }
    let app = shell.read(cx).app();
    app.update(cx, |app, _| app.notice = message.map(|message| Notice { problem: false, message, action: None }));
}

/// This copy is untouched: offers the download instead.
fn by_hand(shell: Entity<Shell>, new: Release, cx: &mut Cx) {
    BUSY.set(false);
    if !shell.is_alive(cx) { return }
    on_main(move |cx| {
        say(shell, None, cx);
        let alert = Alert::new("Cambiar couldn’t update itself")
            .message("You can do it by hand: download the new version, quit Cambiar, then open the download and drag the new Cambiar into Applications.")
            .button("Download").button("Not Now").modal();
        cx.alert(alert, &shell, move |_: &mut Shell, e, cx| if e.button == 0 { cx.open_url(&new.download) });
    });
}

/// Where a new version is unpacked.
fn workshop() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Caches/Cambiar/update") }

/// The app this is running from, when it's somewhere it can be replaced.
fn home(program: &Path) -> Option<PathBuf> {
    let app = program.ancestors().nth(3)?;
    // Opened straight from a download, macOS runs a hidden read-only copy.
    let moved = app.components().any(|c| c.as_os_str() == "AppTranslocation");
    (app.extension()? == "app" && !moved).then(|| app.to_path_buf())
}

/// Checks the download and puts it in `app`'s place. Nothing changes unless every check passes.
fn install(zip: &Path, new: &Release, app: &Path, workshop: &Path) -> Result<(), String> {
    let digest = sha256_file(zip).map_err(|e| e.to_string())?;
    if hex(&digest) != new.sha256 { return Err("the download isn’t what was signed".into()) }
    let unpacked = workshop.join("new");
    run("/usr/bin/ditto", &["-x".as_ref(), "-k".as_ref(), zip, &unpacked])?;
    let fresh = unpacked.join("Cambiar.app");
    if !std::fs::symlink_metadata(&fresh).is_ok_and(|m| m.is_dir()) { return Err("no app in the download".into()) }
    run("/usr/bin/codesign", &["--verify".as_ref(), "--deep".as_ref(), "--strict".as_ref(), &fresh])?;
    let info = fresh.join("Contents/Info.plist");
    for (key, value) in [("CFBundleIdentifier", BUNDLE), ("CFBundleShortVersionString", new.version.as_str())] {
        if run("/usr/bin/plutil", &["-extract".as_ref(), key.as_ref(), "raw".as_ref(), &info])?.trim() != value { return Err(format!("unexpected {key}")) }
    }
    swap(&fresh, app, &workshop.join("old.app"))
}

/// Puts `fresh` where `app` is, keeping the old one at `old`, or leaves everything as it was.
fn swap(fresh: &Path, app: &Path, old: &Path) -> Result<(), String> {
    std::fs::rename(app, old).map_err(|e| format!("moving the old one: {e}"))?;
    std::fs::rename(fresh, app).map_err(|e| {
        let _ = std::fs::rename(old, app);
        format!("moving the new one: {e}")
    })
}

fn run(program: &str, arguments: &[&Path]) -> Result<String, String> {
    let out = Command::new(program).args(arguments).output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).into()) } else { Err(format!("{program}: {}", String::from_utf8_lossy(&out.stderr).trim())) }
}

/// Opens the app once this one has quit.
fn reopen(app: &Path) {
    let wait = r#"while /bin/kill -0 "$0" 2>/dev/null; do /bin/sleep 0.2; done; exec /usr/bin/open "$1""#;
    let _ = Command::new("/bin/sh").arg("-c").arg(wait).arg(std::process::id().to_string()).arg(app).spawn();
}

/// What the website says is newest, if it was signed with the key. The download is always a file on
/// the website itself.
fn release(json: &str, site: &str, key: &str) -> Option<Release> {
    let json = Value::parse(json).ok()?;
    let text = |name: &str| json.get(name).and_then(|v| v.as_str());
    let (version, sha256, notes) = (text("version")?, text("sha256")?, text("notes").unwrap_or(""));
    let signature: [u8; 64] = bytes(text("signature")?)?;
    // release.sh signs exactly these lines.
    if !verify_ed25519(&bytes(key)?, format!("cambiar-update 1\n{version}\n{sha256}\n{notes}").as_bytes(), &signature) { return None }
    numbers(version)?;
    Some(Release { version: version.into(), notes: notes.into(), download: format!("{site}downloads/Cambiar-{version}.zip"), sha256: sha256.into() })
}

fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }

fn bytes<const N: usize>(hex: &str) -> Option<[u8; N]> {
    if hex.len() != N * 2 || !hex.is_ascii() { return None }
    let mut out = [0; N];
    for (i, b) in out.iter_mut().enumerate() { *b = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?; }
    Some(out)
}

/// Release notes without their Markdown, short enough for an alert.
fn plain(notes: &str) -> String {
    let lines: Vec<String> = notes.lines().map(|l| l.trim().replace("**", "").replace('`', "")).filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| match l.strip_prefix("- ").or(l.strip_prefix("* ")) { Some(rest) => format!("• {rest}"), None => l }).collect();
    let mut short: Vec<String> = lines.iter().take(6).map(|l| if l.chars().count() > 140 { l.chars().take(139).chain(['…']).collect() } else { l.clone() }).collect();
    if lines.len() > 6 { short.push("…and more".into()); }
    short.join("\n")
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = version.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    if parts.len() > 3 { return None }
    Some(std::array::from_fn(|i| parts.get(i).copied().unwrap_or(0)))
}

fn newer(a: &str, b: &str) -> bool { matches!((numbers(a), numbers(b)), (Some(a), Some(b)) if a > b) }

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// The website. A build being worked on can be pointed at a test: `defaults write … updateSite URL`.
fn site() -> String {
    let test = if cfg!(debug_assertions) { saved_text("updateSite") } else { String::new() };
    if test.is_empty() { SITE.into() } else { test }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Signed with a key made for this test and thrown away.
    const TEST_KEY: &str = "82ba93417aa6972f067697f2bcb44a6aa069024ebe1511d47361be7b74d903bd";
    const SIGNED: &str = r#"{"version":"1.1.0","sha256":"2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881","notes":"- **Faster** fonts\n- `Tabs`","signature":"43ab6d01e8074dda8f4e3307def0da969b8c6643b98d0a4d7106d40335e56624cefa7c51fbab711f45299225c1faa1e4d90210271dc5064b84638dba8a9abc02"}"#;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("1.10.0", "1.9.0") && newer("1.0.1", "1.0.0") && newer("2", "1.9.9"));
        assert!(!newer("1.0.0", "1.0.0") && !newer("1.0", "1.0.0") && !newer("0.9.9", "1.0.0"));
        assert!(!newer("1.1.0-beta", "1.0.0") && !newer("nonsense", "1.0.0"));
    }

    #[test]
    fn reads_a_signed_release() {
        let r = release(SIGNED, SITE, TEST_KEY).unwrap();
        assert_eq!((r.version.as_str(), plain(&r.notes).as_str()), ("1.1.0", "• Faster fonts\n• Tabs"));
        assert_eq!(r.download, format!("{SITE}downloads/Cambiar-1.1.0.zip"));
    }

    #[test]
    fn refuses_anything_changed_or_signed_by_someone_else() {
        for (from, to) in [("1.1.0", "1.2.0"), ("2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881", &"0".repeat(64)), ("Faster", "Slower")] {
            assert!(release(&SIGNED.replace(from, to), SITE, TEST_KEY).is_none(), "{from}");
        }
        assert!(release(SIGNED, SITE, KEY).is_none());
        assert!(release("not json", SITE, KEY).is_none() && release("{}", SITE, KEY).is_none());
        assert!(release(r#"{"version":"9.0.0","sha256":"","signature":""}"#, SITE, KEY).is_none());
        assert!(bytes::<32>(KEY).is_some());
    }

    #[test]
    fn finds_its_own_app() {
        assert_eq!(home(Path::new("/Applications/Cambiar.app/Contents/MacOS/Cambiar")), Some("/Applications/Cambiar.app".into()));
        assert_eq!(home(Path::new("/private/var/folders/x/AppTranslocation/1/d/Cambiar.app/Contents/MacOS/Cambiar")), None);
        assert_eq!(home(Path::new("/Projects/cambiar/target/debug/cambiar")), None);
    }

    /// A small signed app, as the website would serve it, and the release that describes it.
    fn packed(dir: &Path, bundle: &str, version: &str) -> (PathBuf, Release) {
        let app = dir.join("made/Cambiar.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(app.join("Contents/Info.plist"), format!(r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleExecutable</key><string>Cambiar</string><key>CFBundleIdentifier</key><string>{bundle}</string><key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>"#)).unwrap();
        std::fs::copy("/usr/bin/true", app.join("Contents/MacOS/Cambiar")).unwrap();
        run("/usr/bin/codesign", &["--force".as_ref(), "--sign".as_ref(), "-".as_ref(), &app]).unwrap();
        let zip = dir.join("Cambiar.zip");
        run("/usr/bin/ditto", &["-c".as_ref(), "-k".as_ref(), "--keepParent".as_ref(), &app, &zip]).unwrap();
        let sha256 = hex(&sha256_file(&zip).unwrap());
        (zip, Release { version: "1.1.0".into(), notes: String::new(), download: String::new(), sha256 })
    }

    /// A folder with an app in it to be updated. `try_it` gets that folder, and the app's path.
    fn with_app(name: &str, try_it: impl FnOnce(&Path, &Path)) {
        let dir = std::env::temp_dir().join(format!("cambiar-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = dir.join("Applications/Cambiar.app");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(app.join("old"), "").unwrap();
        try_it(&dir, &app);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn installs_a_good_update() {
        with_app("good", |dir, app| {
            let (zip, new) = packed(dir, BUNDLE, "1.1.0");
            assert_eq!(install(&zip, &new, app, dir), Ok(()));
            assert!(app.join("Contents/Info.plist").exists() && !app.join("old").exists());
        });
    }

    #[test]
    fn a_bad_update_leaves_the_old_app() {
        with_app("tampered", |dir, app| {
            let (zip, new) = packed(dir, BUNDLE, "1.1.0");
            let mut changed = std::fs::read(&zip).unwrap();
            changed.push(0);
            std::fs::write(&zip, changed).unwrap();
            assert!(install(&zip, &new, app, dir).unwrap_err().contains("signed"));
            assert!(app.join("old").exists());
        });
        for (name, bundle, version) in [("other-app", "com.example.Other", "1.1.0"), ("other-version", BUNDLE, "1.0.9")] {
            with_app(name, |dir, app| {
                let (zip, new) = packed(dir, bundle, version);
                assert!(install(&zip, &new, app, dir).unwrap_err().contains("unexpected"));
                assert!(app.join("old").exists());
            });
        }
    }

    #[test]
    fn a_locked_folder_leaves_the_old_app() {
        use std::os::unix::fs::PermissionsExt;
        with_app("locked", |dir, app| {
            let (zip, new) = packed(dir, BUNDLE, "1.1.0");
            let folder = app.parent().unwrap();
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o555)).unwrap();
            let result = install(&zip, &new, app, dir);
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o755)).unwrap();
            assert!(result.unwrap_err().contains("moving the old one"));
            assert!(app.join("old").exists());
        });
    }

    #[test]
    fn a_failed_swap_leaves_the_old_app() {
        let dir = std::env::temp_dir().join(format!("cambiar-swap-{}", std::process::id()));
        let (app, old) = (dir.join("Cambiar.app"), dir.join("old.app"));
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(app.join("here"), "1").unwrap();
        assert!(swap(&dir.join("missing.app"), &app, &old).is_err());
        assert!(app.join("here").exists() && !old.exists());
        std::fs::create_dir_all(dir.join("new.app")).unwrap();
        assert!(swap(&dir.join("new.app"), &app, &old).is_ok());
        assert!(!app.join("here").exists() && old.join("here").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
