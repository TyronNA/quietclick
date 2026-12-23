# quietclick

An MCP server (stdio, Rust) that lets AI agents drive macOS apps through the Accessibility tree. The agent finds
buttons by name, presses and types **in the background**, and runs several steps per call, without taking the mouse or
keyboard away from the person using the Mac.

macOS only. Developed and tested on macOS 27, Apple silicon; other versions are untested.

## Install

Needs Rust and the Xcode command line tools.

```bash
git clone https://github.com/TyronNA/quietclick && cd quietclick
cargo install --path . --force   # ~/.cargo/bin/quietclick
notifier/build.sh                # optional: ~/Applications/quietclick-notify.app, clickable "needs you" notifications
```

Add it to your MCP client. Claude Code:

```bash
claude mcp add --scope user quietclick -- ~/.cargo/bin/quietclick
```

Any other client: a stdio server whose command is the full path to `quietclick`, with no arguments.

**Permissions** (System Settings › Privacy & Security) go to the app that *starts* quietclick, such as your terminal or
MCP client:

- **Accessibility**: required.
- **Screen Recording**: only for `frame` and `shot`.

Try it by hand: `quietclick observe Finder [filter]` · `quietclick act <app> '<steps json>'`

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
tests/         bg.py: background actions on its own sample app
               bench.py, resources.py, frame_memory.*: speed and memory
               live.py: real apps; it closes TextEdit WITHOUT saving and quits Safari and System Settings
```

`cargo test` runs the unit tests. The Python tests need an unlocked screen and the Accessibility permission. Code
comments are in Vietnamese.

## License

[MIT](LICENSE). The SkyLight technique follows [trycua/cua](https://github.com/trycua/cua) and
[OpenSkydive](https://github.com/Mars-CRM-Agent/OpenSkydive), both MIT: see [THIRD_PARTY.md](THIRD_PARTY.md).
