# agy-ui

[繁體中文](README.md) · English · [MIT](LICENSE)

**agy-ui is a terminal interface for Antigravity CLI.** Open it in a project to discuss code, inspect a command’s output, and review edits in the same conversation. When you come back to the project, run `agy-ui --resume` to pick up where you left off.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/night.svg">
  <img alt="An offline agy-ui conversation with a git diff summary and instructions for resuming the session" src="docs/day.svg">
</picture>

*Offline demo with sample messages. [Light preview](docs/day.svg) · [Dark preview](docs/night.svg)*

## Working in a conversation

- **Read long threads.** Shaded prompts separate your questions from replies. Inline code uses text color. Scroll up while a reply streams in, then press **Ctrl G** to jump back to the latest message.
- **Inspect a tool call.** Press **Ctrl T** to expand command output and file changes, then press it again to collapse them.
- **Edit a draft.** The input area accounts for wide characters and emoji. Pasted text stays editable until you press Enter.
- **Resume a session.** Press **Ctrl R** to choose a conversation in the current project, or run `agy-ui --conversation=ID` if you know its ID.

Written in Rust, agy-ui connects to the local [`agy acp` process](https://antigravity.google/docs/ide/extensions/acp/) over the [Agent Client Protocol](https://agentclientprotocol.com/protocol/v1/initialization). The interface is in Traditional Chinese. You can continue using the original `agy` command independently.

## Try it offline

Build with Rust 1.85 or later and Make. Tested on Apple Silicon macOS.

```sh
git clone https://github.com/bear7066/agy-ui.git
cd agy-ui
make build
./agy-ui --demo
```

The demo runs locally without starting agy or transmitting prompts. Press **Ctrl T** to inspect the sample `git diff` or enter `/permission` to try the approval dialog. Press **Ctrl D** to exit.

## Connect a project

Sign in with Antigravity CLI by running `agy`. From the agy-ui checkout, verify the connection and point the client at a trusted project.

```sh
./agy-ui --check
./agy-ui /path/to/project
```

On macOS, run `./安裝.command` to install the client into `~/.local/bin/agy-ui`. With that directory on your `PATH`, use these commands in a project.

| Task | Command |
| --- | --- |
| Start a conversation | `agy-ui` |
| Choose a conversation | `agy-ui --resume` |
| Load a specific session | `agy-ui --conversation=ID` or `agy-ui -r ID` |
| Choose a palette | `agy-ui --theme auto`, `day`, or `night` |
| Enable terminal text selection | `agy-ui --no-mouse` |
| Test opening an empty session | `agy-ui --check-session` |

Replace `ID` with your conversation ID. The forms `--conversation ID`, `--resume ID`, and `--resume-id ID` also work. The default `auto` theme uses the terminal’s foreground and ANSI palette. Set `AGY_UI_BIN` to point to a trusted agy executable if needed.

## Controls

Type `/` in an empty prompt to see commands above the input. Keep typing to filter the list. For example, `/mo` matches `/model`, `/mode`, and `/mouse`. Use ↑ ↓ to select, Tab to complete, Enter to confirm, or Esc to dismiss.

| Shortcut | Action |
| --- | --- |
| Enter / Ctrl J | Send / insert a newline |
| ↑ / ↓ | Move within a draft or recall an earlier input |
| Mouse wheel, PgUp / PgDn | Scroll through messages |
| `/` or Tab in an empty prompt | Show commands |
| F1 | Show shortcuts |
| Ctrl N / Ctrl L | New session / reconnect and keep your draft |
| `/model`, `/effort`, `/mode` | Choose from the options the agent provides |
| `/theme`, `/mouse` | Switch text colors or mouse capture |
| Esc | Close a menu, cancel a permission request, or stop a turn |
| Ctrl D | Exit when idle, or cancel the current turn |

## Drag to copy in tmux on macOS

The optional [tmux helper](tmux-copy.command) keeps wheel scrolling in agy-ui and lets tmux handle left-button drags. Release the button to copy the selection to the Mac clipboard through `pbcopy`, then press **⌘V** to paste.

Use Python 3 and a running local tmux server with `set -g mouse on` enabled in `~/.tmux.conf`. From the project directory, preview the bindings, install them, and check their status.

```sh
./tmux-copy.command --preview
./tmux-copy.command
./tmux-copy.command --status
```

The helper backs up `~/.tmux.conf`, adds three drag bindings, and loads only those bindings into the current server. They persist across restarts. To verify, run `./agy-ui --demo` in tmux, select a line, and paste it into a text editor.

If you have custom drag bindings, use the preview to merge them manually. Run `./tmux-copy.command --undo` to remove the managed block and restore the three defaults. The regular agy-ui installer leaves tmux unchanged.

## Permissions and data

The client keeps its transcript in memory. Antigravity manages authentication, model requests, history, and logs. Permission requests open with cancellation selected. Actions already allowed by your Antigravity policy can still run automatically.

The client supports text conversations and basic Markdown. Tool detail previews are limited to 32,000 characters per update. Images, file attachments, and interactive forms are not yet supported.

## Development

Run `make test` with Clippy, rustfmt, and Python 3 for the unit tests, offline ACP integration tests, and terminal rendering checks. `make preview` regenerates the light and dark previews from the executable’s ANSI output.

Independent project distributed under the [MIT license](LICENSE).
