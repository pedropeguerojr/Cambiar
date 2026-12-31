# Cambiar

A macOS app for trying Google Fonts, or the fonts installed on your Mac, on any live website. Open a site, pick **Headlines** or **Body**, and step through fonts with ↑/↓. The page updates as you go. Adjust size, line height and letter spacing, compare pairings side by side, check desktop, tablet and phone layouts, then copy the code.

Made with [Coffee](https://instant.coffee).

## Features

- Loads any URL, including `localhost` dev servers and local HTML files
- **Entire Site, Headlines and Body** each take their own font and weight; headlines and body also take size, line height and letter spacing
- **Heading levels and body sizes**: style H1, H2 or a single body size on its own, on top of the Headlines or Body settings
- Google Fonts and your installed fonts, each name shown in its own typeface, with search and categories
- **Pairings**: show the same page 2–4 times, each with its own fonts. Scrolling and following links keep them together
- **Select text**: click any text on the page to style, rewrite or delete it, for that one text or every element like it. Restore puts it back
- **Desktop / Tablet / Mobile** layouts
- **Code**: plain CSS, CSS variables, Tailwind or Next.js, ready to paste
- **AI agents**: Claude Code, Codex and Cursor can read the fonts you picked and apply them in your code
- **Screenshots** of the entire page, the visible area or an area you drag out, saved as PNG
- **Tabs**, each with its own page, pairings and choices
- Works on sites with strict Content Security Policy
- Light and dark mode

## Connect an AI agent

Choose **Type ▸ Connect an AI Agent…** and copy the setup for your agent. For Claude Code, it's one command:

```bash
claude mcp add --scope user cambiar -- '/path/to/Cambiar.app/Contents/MacOS/cambiar-mcp'
```

Then ask your agent to "apply the fonts I picked in Cambiar." It can read your choices (fonts, sizes, spacing, CSS selectors, and text you edited) but can't change Cambiar. The tools are `get_current_fonts`, `get_selections` and `get_export`. If you move the app, add it again.

## Requirements

- macOS 26 or later
- To build: [Rust](https://rustup.rs) and the `coffee` command (see [Coffee's guide](https://github.com/Cafekery/Coffee))

## Build

```bash
./build.sh
open build/Cambiar.app
```

To work on it, run `coffee dev`: saved changes appear in the open window.

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| ⌘T / ⌘W | New tab / close tab |
| ⌃Tab / ⌃⇧Tab | Next / previous tab |
| ⌘O / ⌘L | Open a local site / focus the address bar |
| ⌘1 / ⌘2 / ⌘3 | Entire site / headlines / body text |
| ↑ / ↓ | Previous / next font (font list open) |
| ⌥⌘↑ / ⌥⌘↓ | Previous / next font, without opening the list |
| ⌘+ / ⌘− | Bigger / smaller |
| ⌘E | Show the code |
| ⌘Z | Undo a restore or a removed pairing |
| ⌘R, ⌘[ / ⌘] | Reload, back / forward |
| ⌥⌘1 / ⌥⌘2 / ⌥⌘3 | Text / Pairings / Code panel |
| ⌃⌘S / ⌃⌘I | Show or hide the panel / type settings |
| ⌃⌘1 / ⌃⌘2 / ⌃⌘3 | Desktop / tablet / mobile layout |
| ⇧⌘P | Select text on the page (Esc to cancel) |
| ⇧⌘C / ⇧⌘N | Compare pairings on or off / add a pairing |
| ⌥⌘→ / ⌥⌘← | Next / previous pairing |
| ⇧⌘R | Rescan the page's text |

## How it works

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
| `src/welcome.rs` | The welcome shown on first launch |
| `src/agent.rs` | Shares the choices in `~/Library/Application Support/Cambiar/agent-state.json` |
| `src/bin/cambiar-mcp.rs` | The MCP server agents run, bundled in the app |
| `src/model.rs` | Shared types |

## History

Cambiar 2 is a rewrite in Rust. The last SwiftUI version is commit `81f02a4`.

## Known limitations

- Text inside iframes and closed shadow DOM isn't changed
- Pages render with WebKit (Safari's engine), which can differ slightly from Chrome
- Selections belong to the page and pairing they were made on
- Tablet and mobile modes set the layout width (and a phone user agent), but not touch input
