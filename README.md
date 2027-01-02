<p align="center"><img src="docs/images/icon.png" width="128" alt="Cambiar icon: two overlapping tiles, each with the letter a in a different font"></p>

# Cambiar

Try any font on any website, live, and see how it feels before you change a line of code.

Cambiar is a Mac app for designers. Open a site, choose its headlines or body text, and run through Google Fonts or the fonts on your Mac with the arrow keys. The page changes as you go. When something feels right, copy the code or hand it to your coding agent.

![Cambiar with the sample site Half Moon Citrus open, its headline set in Playfair Display, beside the list of fonts](docs/images/fonts.jpg)

## What it does

- **Swap fonts live** on any site, including `localhost` and HTML files on your Mac
- **Go as broad or as fine as you like**: the entire site, headlines, body text, one heading level, or any text you click
- **Adjust** size, weight, line height and letter spacing
- **Compare** up to four pairings side by side, scrolling together
- **Check any screen size**: desktop, tablet, phone, common devices, or a width you type
- **Clear the view** with ⌘\ to see only the page
- **Take screenshots** of the whole page, the visible part, or an area you drag out
- **Export** CSS, CSS variables, Tailwind or Next.js code, matched to how the site loads its fonts
- **Hand off** to Claude Code, Codex or Cursor, which can read your choices and apply them

One headline, four fonts:

![The same headline set in Playfair Display, Sedgwick Ave Display, Major Mono Display and Unbounded](docs/images/headline.jpg)

Two pairings of the same page, side by side:

![The sample site in two pairings, one with headlines in Playfair Display and one in Sedgwick Ave Display](docs/images/pairings.jpg)

<sub>The pictures show Half Moon Citrus, a made-up site in [`docs/half-moon-citrus`](docs/half-moon-citrus/index.html).</sub>

## Install

You need a Mac with Apple silicon and macOS 26 or later. Cambiar is built from source:

1. Install [Rust](https://rustup.rs), Xcode, and the `coffee` command ([how to](https://github.com/Cafekery/Coffee)).
2. In the project's folder, run:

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

## Made with Coffee

Cambiar is made with [Coffee](https://instant.coffee), a Rust framework for native apps.

## License

Cambiar is source available under the [PolyForm Perimeter License](LICENSE), with two short additions. You can use it for anything, including paid client work, and read or change the code. You can't use it to make a product that competes with Cambiar, even a free one. The Cambiar name and icon aren't included, and Coffee has its own license.
