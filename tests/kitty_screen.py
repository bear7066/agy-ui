"""Optional macOS check. Launch an actual preview with a PTY; inspect Kitty's cell buffer."""

import fcntl
import os
import select
import struct
import subprocess
import termios
import time
from pathlib import Path
import kitty.fast_data_types as f
from kitty.config import load_config


class Callbacks:
    def __getattr__(self, name):
        return lambda *args: None


def check(condition, *msg):
    if not condition:
        raise AssertionError(msg)


def rgb(hex_value):
    return (hex_value << 8) | 2


def test(mode):
    cb = Callbacks()
    s = f.Screen(cb, 18, 94, 50, 10, 20, 0, cb)
    master, slave = os.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 18, 94, 0, 0))
    exe = Path(__file__).resolve().parents[1] / "agy-ui"
    proc = subprocess.Popen(
        [str(exe), "--demo", "--theme", mode],
        stdin=slave,
        stdout=slave,
        stderr=slave,
        env=dict(os.environ, TERM="xterm-kitty"),
    )

    def pump(until):
        start = time.monotonic()
        while time.monotonic() - start < 3:
            if select.select([master], [], [], 0.04)[0]:
                data = os.read(master, 65536)
                while data:
                    buf = s.test_create_write_buffer()
                    n = s.test_commit_write_buffer(memoryview(data), buf)
                    data = data[n:]
                    s.test_parse_written_data(None)
                    del buf
            if until():
                return
        raise AssertionError([str(s.line(i)) for i in range(18)])

    def cell(row, col=50):
        return s.line(row).cursor_from(col)

    def verify():
        for y in (0, 1, 2, 8, 9, 10):
            check(
                all(cell(y, x).bg == rgb(0x464959) for x in range(94)),
                "question",
                mode,
                y,
            )
        check(s.line(1)[0] == "›" and cell(1, 3).fg == rgb(0xFFFFFF), "user glyph")
        check(all(cell(6, x).bg == 0 for x in range(94)), "reply")
        check(
            cell(6, 2).fg == rgb(0xCAD3F5 if mode == "night" else 0x233431),
            "body color",
        )
        for y in (14, 15, 16):
            check(
                all(cell(y, x).bg == rgb(0x3D4051) for x in range(94)),
                "editor",
                mode,
                y,
            )
        check(cell(15, 0).fg == rgb(0xF7B65B), "orange chevron")
        check(not any("─" in str(s.line(i)) for i in range(18)), "horizontal rule")

    try:
        pump(lambda: "Gemini Neon" in str(s.line(17)))
        verify()
        os.write(master, "請保留提問框\r".encode())
        pump(lambda: any("可展開工具結果" in str(s.line(i)) for i in range(14)))
        os.write(master, b"\033[5~")
        pump(lambda: "這次的修改" in str(s.line(1)))
        verify()
        os.write(master, b"\x07")
        pump(lambda: any("可展開工具結果" in str(s.line(i)) for i in range(14)))
        os.write(master, b"\004")
        check(proc.wait(timeout=3) == 0, "exit")
        print(
            "PASS", mode, "94 columns · both cards · reply · composer · PgUp · Ctrl G"
        )
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait(timeout=3)
        os.close(slave)
        os.close(master)


f.set_options(load_config())
for mode in ("day", "night"):
    test(mode)
