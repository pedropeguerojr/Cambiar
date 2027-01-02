# Development notes

Cambiar is written in Rust with [Coffee](https://github.com/Cafekery/Coffee). Pages are shown in WebKit.

## Work on it

```bash
coffee dev                  # opens Cambiar and updates it on every save
cargo test --features mcp   # runs the tests
./build.sh                  # builds build/Cambiar.app
./build.sh --zip            # also makes build/Cambiar-<version>.zip
```

`CAMBIAR_URL=https://example.com coffee dev` opens a page at launch.

## How it fits together

| File | Role |
|---|---|
| `src/main.rs` | Starts the app and opens the window |
| `src/shell.rs` | The window and its tabs |
| `src/app/mod.rs` | One tab: its state, pairings and panels |
| `src/app/pages.rs` | Opening pages, page widths, and what pages report back |
| `src/app/choices.rs` | Choosing text and fonts, settings, undo, and putting them on the page |
| `src/app/capture.rs` | Taking screenshots |
| `src/ui/mod.rs` | The window's layout, toolbar, colors and small shared pieces |
| `src/ui/panel.rs` | The left panel: Text, Pairings and Code |
| `src/ui/page.rs` | The page or pages, and what floats over them |
| `src/ui/inspector.rs` | Type settings and the font list |
| `src/ui/menus.rs` | The menu bar |
| `src/web.rs` | The web view, and the bridge to the injected script |
| `src/injected.js` | Runs in each page: sorts text into roles, reports the original fonts, applies overrides |
| `src/fonts.rs` | The Google Fonts catalog, downloads and cache, and installed fonts |
| `src/export.rs` | Code export |
| `src/shot.rs` | Snapshots from WebKit, joined and saved as PNG |
| `src/widths.rs` | The list of page widths |
| `src/welcome.rs` | The welcome shown on first launch |
| `src/news.rs` | What's New, shown once after an update |
| `src/update.rs` | Check for Updates |
| `src/agent.rs` | Shares the choices in `~/Library/Application Support/Cambiar/agent-state.json` |
| `src/bin/cambiar-mcp.rs` | The MCP server agents run, bundled in the app |
| `src/mac.rs` | Settings saved between launches, and Reduce Motion |
| `src/model.rs` | Shared types, and the checks on what a page sends |

`bundle/` holds the app's `Info.plist` and its icon, `AppIcon.icon`, which opens in Icon Composer. The icon's two letters are drawn from Playfair Display and Inter, both under the SIL Open Font License.

## Where to change things

- **A new export format:** add it to `Format` in `src/export.rs`. The menu picks it up; `FORMATS` and `TOOLS` in `src/bin/cambiar-mcp.rs` need it too.
- **A new message from the page:** send it from `src/injected.js` and handle it in `App::message` in `src/app/pages.rs`.
- **A new page width:** add it to `WIDTHS` in `src/model.rs`.
- **Where updates come from:** `SITE` in `src/update.rs`. Copies already out there keep asking the old address, so it has to stay up.

## Websites aren't trusted

The injected script shares the page's own world, so any site can send the app the same messages. Keep these true:

- Read messages through the helpers in `src/model.rs`. They cap lengths and refuse odd ids, selectors and variable names.
- Site text goes into exported code only through `comment()` in `src/export.rs`.
- Put values into scripts with `js()`.
- Only a page on this Mac may link to files on it (`may_open` in `src/web.rs`).
- Downloaded font files come only from Google's font server, with a size limit.
- Fonts from this Mac may be paid ones. Pages get their files only through `WebView::add_fonts`, which keeps them from the site's scripts.
- Agents get the page's address without anything after `?` or `#`.

## Things that will bite you

- Anything drawn over the page needs `.above_native()`, and its frame passed to `WebView::set_covered`, or the page takes its clicks.
- `cambiar-mcp` is behind the `mcp` feature on purpose. `coffee build` bundles the first program that finishes compiling, and without the feature that can be the helper instead of the app. Its `[[bin]]` entry has no `path` for a similar reason: `coffee dev` would run that file.
- Coffee eases only from positions it saw while a transition was set. `App::motion` keeps an invisibly short one in place so the first move eases too.
- A page that's already open can't find, by name, a font turned on since Cambiar opened, even after a reload. Those families are marked `late` and the page is given the font itself.

## Release

1. Set the version in `Cargo.toml` and `bundle/Info.plist`, and add it to `CHANGELOG.md`. A test checks that they agree. Raise `CFBundleVersion` by one too.
2. If there's something to show, redo the page in `src/news.rs` and set `NEWS` to the version. Otherwise leave both alone.
3. Run `./release.sh`. It runs the tests, builds and signs the app, and puts it in the website's folder, `../cambiar-site`, with its notes from `CHANGELOG.md`.
4. Open `build/Cambiar.app` and check it.
5. Commit, then tag it: `git tag -a v1.2.3 -m "Cambiar 1.2.3"` and `git push origin main v1.2.3`.
6. Commit and push `cambiar-site`. That's what releases it: Cambiar asks the website for the newest version once a day.

Updates are signed with the key in `../cambiar-release-key`. Keep a private backup. Without it, people who have Cambiar can't be updated, and anyone who gets it could sign an update of their own. Cambiar refuses anything signed with another key.

The app itself isn't signed with a Developer ID or notarized, so macOS blocks it the first time, and people have to allow it in **System Settings ▸ Privacy & Security**.

## History

Cambiar began as a SwiftUI prototype, rebuilt in Rust before 1.0. The prototype's last commit is `81f02a4`.
