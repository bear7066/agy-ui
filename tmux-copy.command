#!/usr/bin/env -S python3 -I
"""Enable native tmux drag selection in agy-ui panes on macOS."""

import argparse
import os
from pathlib import Path
import re
import shlex
import stat
import subprocess
import sys
import tempfile

MARK = "# >>> agy-ui mouse copy >>>"
KEYS = [
    ("root", "MouseDrag1Pane"),
    ("copy-mode", "MouseDragEnd1Pane"),
    ("copy-mode-vi", "MouseDragEnd1Pane"),
]
DEFAULT = [
    "bind -n MouseDrag1Pane { if -F '#{||:#{pane_in_mode},#{mouse_any_flag}}' { send -M } { copy-mode -M } }",
    "bind -Tcopy-mode MouseDragEnd1Pane { send -X copy-pipe-and-cancel }",
    "bind -Tcopy-mode-vi MouseDragEnd1Pane { send -X copy-pipe-and-cancel }",
]
# Route only left drags in agy-ui to tmux. Preserve normal mouse handling in
# other programs and leave the wheel, pane resize and keyboard bindings alone.
RULES = [
    "bind -n MouseDrag1Pane { if -F '#{||:#{pane_in_mode},#{&&:#{mouse_any_flag},#{!=:#{pane_current_command},agy-ui}}}' { send -M } { copy-mode -M } }",
    *[
        "bind -T"
        + table
        + " MouseDragEnd1Pane { if -F '#{==:#{pane_current_command},agy-ui}' { send -X copy-pipe-and-cancel /usr/bin/pbcopy } { send -X copy-pipe-and-cancel } }"
        for table, _ in KEYS[1:]
    ],
]
BLOCK = (
    "\n" + MARK + "\n" + "\n".join(RULES) + "\n# <<< agy-ui mouse copy <<<\n"
).encode()


def tmux(*args):
    p = subprocess.run(
        ["tmux", "-N", *args], capture_output=True, text=True, timeout=6, check=False
    )
    if p.returncode:
        raise RuntimeError(p.stderr.strip() or p.stdout.strip() or "無法連接 tmux。")
    return p.stdout.strip()


def bindings():
    return [tmux("list-keys", "-T", table, key) for table, key in KEYS]


def actions(lines):
    # list-keys prints long command names and omits the outer binding braces.
    aliases = {"if-shell": "if", "send-keys": "send"}
    result = []
    for (_, key), line in zip(KEYS, lines):
        tokens = shlex.split(line)
        body = tokens[tokens.index(key) + 1 :]
        if body[:1] == ["{"] and body[-1:] == ["}"]:
            body = body[1:-1]
        result.append([aliases.get(word, word) for word in body])
    return result


def edited(original, undo):
    plain = original.replace(BLOCK, b"")
    if MARK.encode() in plain or original.count(BLOCK) > 1:
        raise ValueError("偵測到另一版滑鼠設定，已保留原檔。")
    if undo:
        return plain
    if re.search(rb"(?im)^\s*[^#\s][^\n]*\bMouseDrag(?:End)?1Pane\b", plain):
        raise ValueError("已有自訂拖曳按鍵，已保留原檔。")
    return original if BLOCK in original else original + BLOCK


def replace(config, before, after):
    if config.is_symlink() or config.read_bytes() != before:
        raise RuntimeError("設定檔剛被修改，已保留你的變更。")
    with tempfile.NamedTemporaryFile(dir=config.parent, delete=False) as f:
        tmp = Path(f.name)
        try:
            os.fchmod(f.fileno(), stat.S_IMODE(config.stat().st_mode))
            f.write(after)
            f.flush()
            os.fsync(f.fileno())
            os.replace(tmp, config)
        finally:
            tmp.unlink(missing_ok=True)


def source(folder, name, rules, dry=False):
    path = folder / name
    path.write_text("\n".join(rules) + "\n")
    tmux("source-file", *(["-n"] if dry else []), str(path))


def install(config, undo):
    if config.is_symlink() or not config.is_file():
        raise ValueError("需要一般檔案 ~/.tmux.conf，請用 --preview 檢視設定。")
    raw = config.read_bytes()
    new = edited(raw, undo)
    if undo and new == raw:
        print("沒有需要移除的 agy-ui 滑鼠設定。")
        return
    old_keys = bindings()
    if actions(old_keys) not in (actions(DEFAULT), actions(RULES)):
        raise RuntimeError("偵測到 tmux 正在使用其他自訂拖曳設定，已保留。")
    if not undo and tmux("show-options", "-gv", "mouse") != "on":
        raise RuntimeError("這個 tmux 伺服器未開啟滑鼠功能，已保留設定。")
    rules = DEFAULT if undo else RULES
    with tempfile.TemporaryDirectory(prefix="tmux-copy-") as temp:
        folder = Path(temp)
        # Parse just these bindings. Never source the full config or restart plugins.
        source(folder, "check.conf", rules, dry=True)
        if new != raw:
            with tempfile.NamedTemporaryFile(
                dir=config.parent, prefix=".tmux.conf.before-mouse-", delete=False
            ) as backup:
                backup.write(raw)
            print("原檔備份", backup.name)
            replace(config, raw, new)
        try:
            source(folder, "apply.conf", rules)
            if actions(bindings()) != actions(rules):
                raise RuntimeError("部分滑鼠按鍵沒有套用。")
        except BaseException:
            try:
                source(folder, "rollback.conf", old_keys)
            finally:
                if new != raw:
                    replace(config, new, raw)
            raise
    print(
        "已還原預設拖曳行為。"
        if undo
        else "已套用。在 tmux 的 agy-ui 拖選文字，放開左鍵即可按 ⌘V 貼上。"
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument(
        "--preview",
        action="store_true",
        help="print the bindings without accessing tmux or your config",
    )
    modes.add_argument(
        "--status", action="store_true", help="show saved and active bindings"
    )
    modes.add_argument(
        "--undo",
        action="store_true",
        help="remove the block and restore default bindings",
    )
    args = parser.parse_args()
    config = Path.home() / ".tmux.conf"
    if args.preview:
        print(BLOCK.decode().strip())
    elif args.status:
        saved = config.is_file() and BLOCK in config.read_bytes()
        print("已寫入設定檔" if saved else "尚未寫入設定檔")
        print(*bindings(), sep="\n")
    elif sys.platform != "darwin" or not os.access("/usr/bin/pbcopy", os.X_OK):
        raise RuntimeError("請在裝有 pbcopy 的 Mac 執行。")
    else:
        install(config, args.undo)


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        raise SystemExit(str(error))
