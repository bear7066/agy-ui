# agy-ui

[繁體中文](README.md) · English · [MIT](LICENSE)

**agy-ui is a terminal interface for Antigravity CLI.** Open it in a project to discuss code, inspect a command’s output, and review edits in the same conversation. When you come back to the project, run `agy-ui --last` to pick up where you left off.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/night.svg">
  <img alt="An offline agy-ui conversation with a git diff summary and instructions for resuming the session" src="docs/day.svg">
</picture>

*Offline demo with sample messages. [Light preview](docs/day.svg) · [Dark preview](docs/night.svg) · [Sessions](docs/sessions.svg) · [Code highlighting](docs/code.svg) · [Git diff](docs/diff.svg)*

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

The demo runs locally without starting agy or transmitting prompts. Press **Ctrl R** and select the second sample conversation to try `/copy` and `/diff`. Press **Ctrl T** to inspect the sample `git diff` or enter `/permission` to try the approval dialog. Press **Ctrl D** to exit.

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
| Resume the last session in this directory | `agy-ui --last` |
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

## Find, resume and copy

Press **Ctrl R** to list sessions for the current directory. Type to filter loaded titles, local aliases and IDs. **Ctrl P** pins or unpins the selection. **Ctrl E** edits its local name. Clear the name and press Enter to restore the original. Load more pages for older conversations. `--last` remembers the last session loaded or used to send a message in each directory.

| Task | Controls |
| --- | --- |
| Search the current conversation | `/find` or F2 opens the search box. Type a query and press Enter to jump. `/find test` goes straight to the latest matching message, including tool output. |
| Navigate results | F3 goes forward, Shift F3 goes back, Esc clears highlighting and Ctrl G returns to the bottom. |
| Copy | Ctrl Y copies the latest reply. Use `/copy` or F4 to choose a complete reply, a fenced code block, or tool output. |
| Review Git changes | `/diff` or F5 shows stats and a colored patch for tracked changes. Tab switches between working tree and index. Scroll with ↑ ↓ or PgUp / PgDn. Previews are limited to 512 KiB. |
| Export Markdown | `/export` writes a timestamped file in the working directory. `/export notes.md` chooses a new filename. Existing files are preserved. |

## Images and queued messages

Copy a screenshot, then press **Ctrl V** or enter `/paste` in agy-ui. Use `/image path to file` for a PNG, JPEG, GIF or WebP file. Attach up to four images of 8 MiB each. **Ctrl X** or `/detach` removes the last one. **Enter** sends the draft and attachments. The agent must advertise image support. Use your terminal’s regular paste command for text.

Press Enter during a reply to queue the next message in that conversation. The queue advances after a successful turn. Use `/queue` or F6 to inspect or remove pending messages. Cancellation, errors and disconnection pause the queue. Resume explicitly in the original session. Up to 12 messages and 32 MiB of pending images are held in memory and discarded on exit.

## Preferences and status

Open `/settings` to set the theme, mouse capture, tool expansion, syntax coloring, rounded input frame, notifications, and shortcuts F2, F4, F5 and F6. Fenced code with a language tag such as Python, Rust, Shell or JavaScript gets basic syntax coloring. The footer shows the model, Git branch and activity, with context usage when the agent supplies it. Narrow panes show fewer details.

Toggle background tmux notifications with `/notify`. They start disabled. While another window or pane in the same session is active, notifications show the originating window and pane number along with completion, failure or approval status. Chat text stays out of notifications.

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

Antigravity manages authentication, model requests, history and logs. Permission requests open with cancellation selected. Actions allowed by your existing policy can still run automatically.

Preferences, directory paths, session IDs, pins and user-defined aliases are kept in `~/.config/agy-ui/config.json`, respecting `XDG_CONFIG_HOME`. Chat text and image data stay out of this file. The demo keeps preferences in memory. Copy and export still use the local clipboard and filesystem.

Markdown exports contain the loaded transcript and tool details. Review them for sensitive material before sharing. Images appear as text labels. Each tool update retains up to 32,000 characters of detail. General file attachments and interactive forms are not supported yet.

## Development

Run `make test` with Clippy, rustfmt, Git and Python 3 for the unit tests, offline ACP integration tests, and terminal rendering checks. `make preview` regenerates the light and dark previews from the executable’s ANSI output.

Independent project distributed under the [MIT license](LICENSE).
