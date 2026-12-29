# agy-ui

[繁體中文](README.md) · English · [MIT](LICENSE)

A small Rust terminal client for [Antigravity CLI](https://antigravity.google/docs/ide/extensions/acp/). It talks to your local `agy acp` process over stdio. It handles input, layout, and scrolling while Antigravity handles sessions, models, and tools.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/night.svg">
  <img alt="An offline example conversation in agy-ui showing inline code, two user prompts and tool activity" src="docs/day.svg">
</picture>

## Try it offline

Developed on Apple Silicon macOS with Kitty. Building requires Rust 1.85 or later and Make. The demo uses synthetic messages and works without a Google account.

```sh
git clone https://github.com/bear7066/agy-ui.git
cd agy-ui
make build
./agy-ui --demo
```

Press Ctrl D to exit. The interface is in Traditional Chinese. A draft can span multiple lines. User prompts keep their shading when you scroll through past messages. The client supports basic Markdown, highlighted inline code, and color themes.

## Connect to Antigravity

Sign in with `agy` first. Run `./agy-ui --check` to check the ACP handshake. To install the client into `~/.local/bin` on macOS, run `./安裝.command`. You can also run the binary directly. Set `AGY_UI_BIN` to the path of a trusted `agy` executable to override discovery.

Run the client from a trusted working directory.

```sh
agy-ui
agy-ui --resume
agy-ui --conversation=ID
```

Use your actual conversation ID in place of `ID`. The forms `--conversation ID`, `--resume ID`, `-r ID` and `--resume-id ID` also work. Bare `--resume` opens the conversation picker. To test opening a session without submitting a prompt, run `agy-ui --check-session` in your terminal.

| Shortcut | Action |
| --- | --- |
| Enter / Ctrl J | Send / insert a newline |
| Tab / F1 | Show commands / show help |
| Ctrl R / Ctrl N | Resume / start a conversation |
| Ctrl L | Reconnect and keep the draft |
| PgUp / PgDn / Ctrl G | Scroll through messages / return to the latest |
| Ctrl T | Expand or collapse tool output |
| Esc | Dismiss a menu, cancel a permission request, or stop a turn |
| Ctrl D | Exit when idle |

Use `/model`, `/effort` and `/mode` for choices offered by the server. `/theme` selects text colors, and `/mouse` switches between terminal selection and scroll capture. Launch with `--theme day` or `--theme night` to override automatic text colors.

## Scope and privacy

The client keeps its transcript in memory. Antigravity manages authentication, history, and its own logs. Permission requests default to cancellation. Actions already allowed by your Antigravity policy can still run automatically. This release supports text conversations. Attachments and interactive forms are not yet implemented. Tool detail previews are limited to 32,000 characters per update.

## Development

Run `make test` with Rust, Clippy, rustfmt, and Python 3 to run the unit tests and offline terminal tests. `make test-kitty` checks the rendered cells in Kitty. `make preview` regenerates the documentation images and a local day/night HTML preview using the demo's ANSI output.

Independent project distributed under the [MIT license](LICENSE).
