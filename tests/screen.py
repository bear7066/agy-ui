"""Check color and scroll behavior against complete ANSI frames from the executable."""

import fcntl
import os
from pathlib import Path
import re
import select
import struct
import subprocess
import tempfile
import termios
import time
import unicodedata

WIDTH = 94
END = b"\x1b[?2026l"
ROW = re.compile(rb"\x1b\[(\d+);1H(.*?)(?=\x1b\[\d+;\d+H|\x1b\[\?25h|$)", re.S)
ANSI = re.compile(rb"\x1b\[[0-9;]*[Km]")


def plain(row):
    return ANSI.sub(b"", row).decode()


def verify(rows, mode):
    for y in (0, 1, 2, 8, 9, 10, 14, 15, 16):
        bg = b"70;73;89" if y <= 10 else b"61;64;81"
        assert rows[y].startswith(b"\x1b[0m\x1b[48;2;" + bg + b"m")
        text = plain(rows[y])
        assert (
            sum(2 if unicodedata.east_asian_width(c) in "FW" else 1 for c in text)
            == WIDTH
        )
    assert plain(rows[1]).startswith("› ") and b"38;2;255;255;255m" in rows[1]
    assert plain(rows[15]).startswith("› ") and b"38;2;247;182;91m" in rows[15]
    assert not any("─" in plain(line) for line in rows.values())
    assert b"[48;" not in rows[6] and b"[48;" not in rows[12]
    fg = {"day": b"38;2;35;52;49", "night": b"38;2;202;211;245", "auto": b"39"}[mode]
    assert b"\x1b[" + fg + "m改了 ".encode() in rows[6]
    if mode == "auto":
        assert b"38;2;" not in rows[6] and b"\x1b[36m" in rows[6]


def test(mode, home):
    master, slave = os.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 18, WIDTH, 0, 0))
    exe = Path(__file__).resolve().parents[1] / "agy-ui"
    cmd = [str(exe), "--demo"]
    if mode != "auto":
        cmd += ["--theme", mode]
    proc = subprocess.Popen(
        cmd,
        stdin=slave,
        stdout=slave,
        stderr=slave,
        env=dict(os.environ, TERM="xterm-256color", HOME=home),
    )
    pending = bytearray()
    rows = {}

    def wait_for(marker, y=None):
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            # A PTY may split a frame at any byte, even inside a Unicode glyph.
            if END not in pending:
                if not select.select([master], [], [], 0.1)[0]:
                    continue
                pending.extend(os.read(master, 257))
                continue
            end = pending.index(END)
            frame = bytes(pending[:end])
            del pending[: end + len(END)]
            for index, content in ROW.findall(frame):
                rows[int(index) - 1] = content
            for line in rows.values() if y is None else [rows.get(y, b"")]:
                if marker in plain(line):
                    return
        raise AssertionError((mode, marker, y))

    try:
        wait_for("Gemini Neon", 17)
        verify(rows, mode)
        os.write(master, b"/")
        wait_for("› /help")
        assert plain(rows[15]).startswith("› /")
        assert any("/model" in plain(row) for row in rows.values())
        os.write(master, b"mo")
        wait_for("› /mo", 15)
        assert any("› /model" in plain(row) for row in rows.values())
        assert not any("/help" in plain(row) for row in rows.values())
        os.write(master, b"\x1b[B")
        wait_for("› /mode ")
        os.write(master, b"\r")
        wait_for("✓ Default")
        os.write(master, b"\x1b")
        wait_for("試著輸入訊息", 15)
        verify(rows, mode)
        os.write(master, "請保留提問框\r".encode())
        wait_for("可展開工具結果")
        os.write(master, b"\x1b[5~")
        wait_for("這次改了", 1)
        verify(rows, mode)
        os.write(master, b"\x07")
        wait_for("可展開工具結果")
        os.write(master, b"\x04")
        assert proc.wait(timeout=3) == 0
        print(
            "PASS", mode, "ANSI frames, slash menu, cards, reply, composer, PgUp, Ctrl G"
        )
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=3)
        os.close(slave)
        os.close(master)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as root:
        for palette in ("auto", "day", "night"):
            test(palette, root)
