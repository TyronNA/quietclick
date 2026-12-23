# Contributing to quietclick

Thanks for taking a look. Bug reports, small fixes and well-scoped features are all welcome.

## Before you start

| You want to… | Do this |
|---|---|
| 🐞 Report a bug | Open a [bug report](https://github.com/TyronNA/quietclick/issues/new?template=bug_report.md) with the call and what came back |
| 💡 Suggest a feature | Open a [feature request](https://github.com/TyronNA/quietclick/issues/new?template=feature_request.md) first, so we can agree on the shape before you write code |
| 🔒 Report a vulnerability | **Not** an issue: see [SECURITY.md](SECURITY.md) |
| 🛠️ Send a fix | Fork → branch → PR. Small and focused beats big and sweeping |

## Set up

You need macOS, a recent stable Rust and the Xcode command line tools.

```bash
git clone https://github.com/TyronNA/quietclick && cd quietclick
cargo build --release
./target/release/quietclick observe Finder     # the parent terminal needs the Accessibility permission
```

[README → Code](README.md#code) maps every file.

## Checks before a PR

```bash
cargo test               # unit tests, also run by CI
python3 tests/bg.py      # presses, types and scrolls in its own sample app, in the background
```

CI has no Accessibility permission, so `bg.py` only runs on a real, unlocked Mac. `tests/live.py` drives real apps: it
closes TextEdit **without saving** and quits Safari and System Settings.

## Things that bite

- **An Accessibility timeout is not a failure.** A button that opens a dialog often answers late, after it was pressed.
  Never retry it as a click.
- **Ids belong to one `observe`.** Nothing except `observe` and the tree at the end of `act` may replace them.
- **SkyLight is private API.** Look symbols up with `dlsym` and keep the public fallback working.
- **The phrases in `src/guard.rs` are detection data**, in several languages on purpose. Add yours; don't translate them.
- PRs that get around captchas or other anti-bot checks will be declined.

## Style

- Match the surrounding code: dense, few blank lines, no reformatting of lines you didn't change.
- Comments explain the non-obvious *why*. Existing comments are in Vietnamese; English is fine in new code. Everything the
  agent or the user reads is in English.
- Commit subjects: a capitalised English sentence, no prefix.

## License

Contributions are licensed under [MIT](LICENSE), like the rest of the project. No CLA.
