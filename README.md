# quietclick

**An MCP server that lets AI agents use your Mac apps in the background, while you keep the mouse and keyboard.**

[![CI](https://github.com/TyronNA/quietclick/actions/workflows/ci.yml/badge.svg)](https://github.com/TyronNA/quietclick/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/TyronNA/quietclick?include_prereleases)](https://github.com/TyronNA/quietclick/releases)
![macOS](https://img.shields.io/badge/macOS-Apple%20silicon-111111?logo=apple)
![Rust](https://img.shields.io/badge/Rust-2021-dea584?logo=rust)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/card-hero-dark.png">
  <img src="docs/images/card-hero-light.png" alt="The agent reads a window as text with an id per element, sends several steps in one call (focus e3, type Hello, press e4), and the app changes in the background while your own window keeps the keyboard focus and the mouse does not move. 72 ms to fill a field and read the window back on an M1 Pro, a 0.6 MB Rust binary, no network requests, any stdio MCP client.">
</picture>

> Unofficial and community-built. Not affiliated with or endorsed by Apple or Anthropic.

## Install

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/card-install-dark.png">
  <img src="docs/images/card-install-light.png" alt="Three steps: download the zip from Releases or build with cargo install --path .; add it to your MCP client, for Claude Code with claude mcp add; allow Accessibility for the app that starts quietclick.">
</picture>

**Prebuilt** (Apple silicon, [Releases](https://github.com/TyronNA/quietclick/releases)):

```bash
unzip quietclick-*-macos-arm64.zip && cd quietclick-*-macos-arm64
xattr -dr com.apple.quarantine .                  # the build is not notarized
mkdir -p ~/.local/bin ~/Applications
mv quietclick ~/.local/bin/
mv quietclick-notify.app ~/Applications/          # optional: clickable "needs you" notifications
claude mcp add --scope user quietclick -- ~/.local/bin/quietclick
```

**From source** (needs Rust and the Xcode command line tools):

```bash
git clone https://github.com/TyronNA/quietclick && cd quietclick
cargo install --path . --force   # ~/.cargo/bin/quietclick
notifier/build.sh                # optional: the notification app, in ~/Applications
claude mcp add --scope user quietclick -- ~/.cargo/bin/quietclick
```

Any other client: a stdio server whose command is the full path to `quietclick`, with no arguments.

**Permissions** (System Settings › Privacy & Security) go to the app that *starts* quietclick, such as your terminal or
MCP client:

- **Accessibility**: required.
- **Screen Recording**: only for `frame` and `shot`.

Developed and tested on macOS 27. The prebuilt binary targets macOS 13 or later, but older versions are untested.

Try it by hand: `quietclick observe Finder [filter]` · `quietclick act <app> '<steps json>'`

## What you get

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/card-features-dark.png">
  <img src="docs/images/card-features-light.png" alt="Works in the background; many steps in one call; checks what it typed; stops for a human on captcha and verification screens; goes slowly on sites that lock accounts; pictures of a window when text is not enough.">
</picture>

## Tools

| Tool | What it does |
|---|---|
| `apps` | List running GUI apps |
| `open` | Open an app in the background (`front:true` raises it) |
| `observe` | Read an app's windows as text, one element per line, each with an id |
| `act` | Run a list of steps, then return the new tree |
| `frame` / `stop_frame` | Latest JPEG of one window (ScreenCaptureKit) / stop capturing |
| `shot` | PNG of one window, for apps with no usable tree |

Steps of `act`: `press` `select` `set` `focus` `action` `key` `type` `paste` `click` `scroll` `wait_for` `sleep`, plus
`hover` and `drag`, which move the real mouse and need `global:true`. The full reference is the tool description in
`tools()`, `src/main.rs`.

```json
{"app": "TextEdit", "steps": [
  {"do": "focus", "id": "e4"},
  {"do": "type", "text": "Hello"},
  {"do": "wait_for", "text": "hello", "ms": 2000}
]}
```

## Safety

An agent with this tool can press anything you can. Review what it is allowed to do in your MCP client.

- **Captcha, verification and sign-in-again screens stop the run.** quietclick notifies you and tells the agent to wait. It
  does not try to get past them. This is on by default in browsers and matches known English and Vietnamese phrases, so
  it can miss a screen worded differently.
- **Slow on sites that lock accounts.** On the sites in `RISKY` (`src/guard.rs`), or when the page URL cannot be read, it
  waits at least 0.4 s between steps and does at most 40 steps per minute. Automating a site can still break its terms.
- **Yields to you.** If you are using the target app, it waits up to 5 s for you to pause.
- **No guessing where text goes.** If no field has focus and the window has two or more, `type` and `paste` are refused
  (`force:true` overrides).
- **Rows that moved are refused.** If a list was reordered after `observe`, the old id returns an error instead of acting
  on a different file or person.

quietclick itself makes no network requests. What it reads from the screen goes to your MCP client, and from there to
whatever model that client uses.

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/card-how-dark.png">
  <img src="docs/images/card-how-light.png" alt="quietclick checks that the element is still the same and that no captcha is on screen, then uses an Accessibility action, or events sent to the window, both in the background. The real mouse and keyboard are used only with global:true and only if the app is in front.">
</picture>

## Good to know

- **Private API.** Background typing and clicking in Chromium/Electron apps uses Apple's private SkyLight framework. If a
  macOS update removes a symbol, quietclick falls back to `CGEventPostToPid`, which web pages in the background ignore.
  Tested with Chrome; not yet with a real Electron app.
- **Read-back.** `type` and `paste` compare the field before and after. A ⚠️ result means the text may already be there:
  observe before typing again.
- **Newlines** in web pages are typed as Shift+Return, so a chat message is not sent by accident.
- **Locked screen.** macOS hides every window from Accessibility, so nothing can be read.
- **Clipboard.** `paste` inserts through Accessibility when the app allows it. Otherwise it uses the clipboard and
  restores the old content.

## Code

```
src/main.rs    MCP, the steps of act, read-back after typing
src/ax.rs      reading the AX tree, acting on elements, URLs of the pages on screen
src/sky.*      background input for Chromium/Electron apps (SkyLight)
src/input.rs   keys and scrolling, per process or system-wide
src/motion.rs  mouse: click, hover, drag
src/clip.rs    clipboard paste and restore
src/guard.rs   pacing, captcha/verification detection, notification
src/native.*   ScreenCaptureKit frames, waiting for UI changes (AXObserver)
src/win.rs     finding window ids
notifier/      the notification app
scripts/       release.sh: the zip on the Releases page
docs/cards/    build.js: source of the images in this README
tests/         bg.py: background actions on its own sample app
               bench.py, resources.py, frame_memory.*: speed and memory
               live.py: real apps; it closes TextEdit WITHOUT saving and quits Safari and System Settings
```

`cargo test` runs the unit tests. The Python tests need an unlocked screen and the Accessibility permission. Code
comments are in Vietnamese. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Support

quietclick is free and MIT. If it saves you time, a tip keeps it going:

**USDT on TRON (TRC20):** `TPUmiba6BHzfLQ8HNnyS8H4jjNksmDNg6J`

> Send only USDT, and only on the TRON (TRC20) network. Anything else sent to this address is lost.

A ⭐ on GitHub helps just as much.

## License

[MIT](LICENSE). The SkyLight technique follows [trycua/cua](https://github.com/trycua/cua) and
[OpenSkydive](https://github.com/Mars-CRM-Agent/OpenSkydive), both MIT: see [THIRD_PARTY.md](THIRD_PARTY.md).
