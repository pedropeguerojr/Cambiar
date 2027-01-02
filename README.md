<p align="center"><img src="docs/images/icon.png" width="112" alt="Cambiar icon: two overlapping tiles, each with the letter a in a different font"></p>

<h1 align="center">Cambiar</h1>

<p align="center"><b>Try any font on any website, live.</b><br>
Open a site, pick its headlines or body text, and run through fonts with the arrow keys. The page changes as you go.</p>

<p align="center"><a href="https://cambiar.pedropeguerojr.com"><b>Download for Mac</b></a> · Free</p>

![Cambiar with the sample site Half Moon Citrus open, its headline set in Playfair Display, beside the list of fonts](docs/images/fonts.png)

- **Headlines:** change every headline at once, and run through fonts with the arrow keys.
- **Body text:** find a font that reads well, then set its size and line height.
- **Any text:** click one piece of text and style it on its own.
- **Screens:** see the same page on desktop, tablet and phone.

## See a typeface on the real site before you commit to it

No browser extension, and no code to change.

**For designers:** try a font on the live page, with its real words and layout, instead of rebuilding it in a mockup.

**For developers:** settle on the font first, even on `localhost`. Then copy the code once, when you know it’s right.

## Find the one, then use it

| Compare | Copy the code |
|---|---|
| ![The same page twice, side by side, with two different headline fonts](docs/images/pairings.png) | ![The Code panel, with CSS for the chosen font and a Copy button](docs/images/code.png) |
| Up to four pairings, scrolling together. | CSS, variables, Tailwind or Next.js. |

## More to play with

- **Fonts:** all of Google Fonts, and the ones on your Mac
- **Fine-tuning:** size, weight, line height and letter spacing
- **Tabs:** each one keeps its own page and fonts
- **Unfinished sites:** works with `localhost` and files on your Mac
- **Screenshots:** the whole page, the visible part, or an area you drag out
- **AI agents:** Claude Code, Codex and Cursor can read your choices and apply them

No account, no tracking. The real website is never touched.

## Install

You need a Mac with Apple silicon and macOS 26 or later.

1. [Download Cambiar](https://cambiar.pedropeguerojr.com), open the download and drag Cambiar to Applications.
2. Open Cambiar. Your Mac will say it can’t check the app, because Cambiar isn’t registered with Apple yet. Click **Done**.
3. Go to **System Settings ▸ Privacy & Security**, scroll down and click **Open Anyway**.

Cambiar looks for a new version once a day and can update itself.

### Build it from source

1. Install [Rust](https://rustup.rs), Xcode, and the `coffee` command ([how to](https://github.com/Cafekery/Coffee)).
2. In the project’s folder, run:

   ```bash
   ./build.sh
   ```

3. Drag `build/Cambiar.app` to your Applications folder.

## Start here

1. Type a web address at the top and press Return.
2. Choose **All Headlines** on the left.
3. Click the font on the right, then press ↑ and ↓.
4. Press ⌘E for the code.

The [guide](docs/guide.md) covers everything else, including [keyboard shortcuts](docs/guide.md#keyboard-shortcuts) and [connecting an AI agent](docs/guide.md#connect-an-ai-agent). What changed in each version is in the [changelog](CHANGELOG.md), and [development notes](docs/development.md) explain how the code fits together.

## Problems and ideas

Found something wrong, or missing? [Open an issue](https://github.com/pedropeguerojr/cambiar/issues). If a website doesn't work well in Cambiar, include its address.

## Support Cambiar

Cambiar is free, but every coffee covers about an hour of my New York rent.

<a href="https://ko-fi.com/dro"><img src="docs/images/kofi.png" height="42" alt="Support me on Ko-fi"></a>

## How it was built

<a href="https://cambiar.pedropeguerojr.com/how"><img src="docs/images/experiment.png" width="720" alt="An experimental project, built entirely by Claude. I made Cambiar to learn more about working with AI. I showed up with an idea and a lot of opinions, and Claude made the app, the design, the icon, this page and the GitHub repo. It even wrote this note. To be clear, this isn’t how I normally work. I value human input and craft in everything I do, and this was simply a learning exercise."></a>

[How I built this, by Claude](https://cambiar.pedropeguerojr.com/how)

## Made with Coffee

Cambiar is made with [Coffee](https://instant.coffee), a Rust framework for native apps.

## License

Cambiar is source available under the [PolyForm Perimeter License](LICENSE), with two short additions. You can use it for anything, including paid client work, and read or change the code. You can't use it to make a product that competes with Cambiar, even a free one. The Cambiar name and icon aren't included, and Coffee has its own license.
