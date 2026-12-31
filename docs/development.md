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
| `src/app.rs` | One tab's state and behavior: pages, pairings, fonts, selections, undo |
| `src/ui.rs` | The interface and the menu bar |
| `src/web.rs` | The web view, and the bridge to the injected script |
| `src/injected.js` | Runs in each page: sorts text into roles, reports the original fonts, applies overrides |
| `src/fonts.rs` | The Google Fonts catalog, downloads and cache, and installed fonts |
| `src/export.rs` | Code export |
| `src/shot.rs` | Screenshots |
| `src/widths.rs` | The list of page widths |
| `src/welcome.rs` | The welcome shown on first launch |
| `src/agent.rs` | Shares the choices in `~/Library/Application Support/Cambiar/agent-state.json` |
| `src/bin/cambiar-mcp.rs` | The MCP server agents run, bundled in the app |
| `src/model.rs` | Shared types |

`bundle/` holds the app's `Info.plist` and its icon, `AppIcon.icon`, which opens in Icon Composer. The icon's two letters are drawn from Playfair Display and Inter, both under the SIL Open Font License.

## Things that will bite you

- Anything drawn over the page needs `.above_native()`, and its frame passed to `WebView::set_covered`, or the page takes its clicks.
- `cambiar-mcp` is behind the `mcp` feature on purpose. `coffee build` bundles the first program that finishes compiling, and without the feature that can be the helper instead of the app. Its `[[bin]]` entry has no `path` for a similar reason: `coffee dev` would run that file.
- Coffee eases only from positions it saw while a transition was set. `App::motion` keeps an invisibly short one in place so the first move eases too.

## Release

1. Set the version in `Cargo.toml` and `bundle/Info.plist`, and add it to `CHANGELOG.md`.
2. Run the tests, then `./build.sh --zip`.
3. Open the built app and check it.
4. Commit, then tag it: `git tag -a v1.2.3 -m "Cambiar 1.2.3"` and `git push origin main v1.2.3`.
5. On GitHub, draft a release from the tag and attach the zip.

The app is signed for local use only. Before giving it to other people, sign it with a Developer ID certificate and have Apple notarize it; otherwise macOS blocks it the first time, and they have to allow it in **System Settings ▸ Privacy & Security**.

## History

Cambiar began as a SwiftUI prototype, rebuilt in Rust before 1.0. The prototype's last commit is `81f02a4`.
