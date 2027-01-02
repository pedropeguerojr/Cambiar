# Cambiar guide

- [Open a site](#open-a-site)
- [Change fonts](#change-fonts)
- [Style or edit one piece of text](#style-or-edit-one-piece-of-text)
- [Compare pairings](#compare-pairings)
- [Check screen sizes](#check-screen-sizes)
- [Take screenshots](#take-screenshots)
- [Get the code](#get-the-code)
- [Connect an AI agent](#connect-an-ai-agent)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Updates](#updates)
- [Privacy](#privacy)
- [Good to know](#good-to-know)

## Open a site

Type an address at the top and press Return. A local dev server such as `localhost:3000` works too. For a page saved on your Mac, choose **File ▸ Open Your Site…** (⌘O).

Press ⌘T for another tab. Each tab keeps its own page, fonts and pairings.

## Change fonts

1. Choose what to change in the **Text** panel on the left:
   - **Entire Site** changes every word.
   - **All Headlines** and **All Body Text** change one group, on top of the Entire Site font.
   - **Heading 1**, **Small** and the rest change one size, on top of its group.
2. Click the font on the right. Search, or switch between **Google** and **Installed** fonts.
3. Press ↑ and ↓ to try one font after another on the page.

Below the font are weight, size, line height and letter spacing. **Restore Original** undoes the changes to what you have selected, and ⌘Z undoes the restore.

## Style or edit one piece of text

Press ⇧⌘P, or click the pointer icon in the left strip, then click any text on the page. You can:

- give it its own font and settings, for **This Text** or for all the text like it
- type new words in its place
- **Delete** it, and **Put Back** what you deleted

This only changes what you see in Cambiar. The real website is never touched.

## Compare pairings

Press ⇧⌘C to show the same page twice, each with its own fonts, and add up to four with the + button. Click a pairing to edit it. They scroll and follow links together. ⌘Z brings back a pairing you removed.

## Check screen sizes

Use the desktop, tablet and phone icons, or click the arrow beside them for more:

- common device widths
- **Custom…**, to type a width from 240 to 3840 and nudge it with ↑ and ↓
- **Save**, to keep a custom width in the list

A page too wide for the window is scaled down to fit, so you still see its real layout. Press ⌘\ to hide everything around the page, and again to bring it back.

## Take screenshots

Click the camera and choose **Entire Page**, **Visible Area** or **Select an Area…**. Pictures are saved as PNG with the fonts you chose. With several pairings open, the selected one is captured.

## Get the code

Press ⌘E. Cambiar looks at how the site loads its fonts and suggests a format: plain CSS, CSS variables, Tailwind or Next.js. Choose another from the menu, then click **Copy**.

## Connect an AI agent

Claude Code, Codex and Cursor can read the fonts you picked and apply them to your site's code.

1. Choose **Type ▸ Connect an AI Agent…** and pick your agent.
2. Copy the setup and follow the line above it. For Claude Code, it's one command:

   ```bash
   claude mcp add --scope user cambiar -- '/Applications/Cambiar.app/Contents/MacOS/cambiar-mcp'
   ```

3. In your project, ask your agent to "apply the fonts I picked in Cambiar."

Agents can read your choices but can't change anything in Cambiar. If you move the app, set it up again, because the command includes where the app is.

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
| ⌘\ | Show only the page, or bring the panels back |
| ⌃⌘S / ⌃⌘I | Show or hide the panel / type settings |
| ⌃⌘1 / ⌃⌘2 / ⌃⌘3 | Desktop / tablet / mobile layout |
| ⌃⌘4 | Type a page width |
| ⇧⌘P | Select text on the page (Esc to cancel) |
| ⇧⌘C / ⇧⌘N | Compare pairings on or off / add a pairing |
| ⌥⌘→ / ⌥⌘← | Next / previous pairing |
| ⇧⌘R | Rescan the page's text |

## Updates

Cambiar checks for a new version once a day. Click **Update**, and it downloads, installs and opens again. To check yourself, choose **Cambiar ▸ Check for Updates…**

Cambiar has to be in your Applications folder to update itself. Your open pages and font choices don't come back after an update, so copy any code you want to keep first.

## Privacy

Cambiar has no account and collects nothing. It connects to:

- the sites you open
- Google Fonts, for the font list and the fonts you try
- Google's icon service, for the icons of the three suggested sites
- Cambiar’s own website, once a day, to see whether there is a new version

Downloaded fonts are kept in `~/Library/Caches/Cambiar`. Your current choices, including the page's address (without anything after `?`) and any text you edited, are saved in `~/Library/Application Support/Cambiar/agent-state.json`, where a connected agent can read them.

## Good to know

- Text inside iframes and closed shadow DOM doesn't change.
- Pages are drawn by WebKit, Safari's engine, and can look slightly different in Chrome.
- Tablet and phone sizes change the layout width, not touch. At phone widths, sites are also told they're on a phone; reload the page if a site doesn't respond.
- Text you clicked to style belongs to that page and that pairing.
- A heavy page can take a second or two to redraw after a big change in size.
- Fonts have their own licenses. Before using an installed font on a live site, check that yours covers the web.
