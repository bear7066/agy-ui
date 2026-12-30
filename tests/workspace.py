"""Local Git, background notifications and Markdown integration with a fake ACP peer."""

import fcntl
import os
from pathlib import Path
import pty
import select
import struct
import subprocess
import tempfile
import termios
import time


BASE = Path(__file__).resolve().parents[1]
FAKE_TMUX = """#!/bin/sh
case "$2 $3" in
    "display-message -p")
        if [ -e focused ]; then echo '$1 2.1 1 1'; else echo '$1 2.1 0 1'; fi ;;
    "list-clients -t") echo '/dev/test' ;;
    "display-message -c") printf '%s\\n' "$*" >> alerts ;;
    *) exit 4 ;;
esac
"""


def verify(root):
    def git(*args):
        subprocess.run(["git", *args], cwd=root, check=True, env=env)

    env = {key: val for key, val in os.environ.items() if not key.startswith("GIT_")}
    env.update(
        HOME=str(root),
        XDG_CONFIG_HOME=str(root / "cfg"),
        TERM="xterm-256color",
        AGY_UI_BIN=str(BASE / "tests/terminal.py"),
        TMUX="fixture",
        TMUX_PANE="%7",
        PATH=str(root) + os.pathsep + env["PATH"],
    )
    git("init", "-q", "-b", "feature/test")
    document = root / "document.txt"
    document.write_text("stage-abc\n")
    git("add", "document.txt")
    document.write_text("working-xyz\n")
    (root / "tmux").write_text(FAKE_TMUX)
    (root / "tmux").chmod(0o700)
    fd, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 26, 110, 0, 0))
    proc = subprocess.Popen(
        [BASE / "agy-ui"], cwd=root, stdin=slave, stdout=slave, stderr=slave, env=env
    )
    data = bytearray()

    def expect(needle):
        marker = needle.encode()
        end = time.monotonic() + 6
        while marker not in data:
            if time.monotonic() > end or proc.poll() is not None:
                raise AssertionError((needle, bytes(data[-450:])))
            if select.select([fd], [], [], 0.25)[0]:
                data.extend(os.read(fd, 65536))
        del data[: data.index(marker) + len(marker)]

    def send(s):
        os.write(fd, s.encode())

    def notice(token):
        deadline = time.monotonic() + 3
        while time.monotonic() < deadline:
            if alerts.exists() and token in alerts.read_text():
                return
            time.sleep(0.025)
        raise AssertionError(token)

    alerts = root / "alerts"
    try:
        expect("Alpha")
        send("/diff\r")
        expect("+working-xyz")
        send("\t")
        expect("+stage-abc")
        send("\x1b")
        expect("輸入訊息")
        send("/notify\r")
        expect("已開啟 tmux")
        send("permission\r")
        expect("Check repository")
        notice("需要確認")
        send("\x1b[B\r")
        expect("approved-once")
        notice("回覆完成")
        assert "approved-once" not in alerts.read_text()
        assert "2.1" in alerts.read_text() and "permission" not in alerts.read_text()
        before = alerts.read_bytes()
        (root / "focused").touch()
        send("first-turn\r")
        expect("first-turn-done")
        send("/export chat.md\r")
        expect("已匯出")
        assert "first-turn-done" in (root / "chat.md").read_text()
        send("/export chat.md\r")
        expect("未匯出")
        send("/find approved\r")
        expect("F3 下一則")
        send("\x07")
        time.sleep(0.15)
        assert alerts.read_bytes() == before
        send("\x04")
        assert proc.wait(timeout=4) == 0
        print(
            "PASS Git worktree/index, tmux stub (inactive and focused), export, search"
        )
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        os.close(fd)
        os.close(slave)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        verify(Path(tmp))
