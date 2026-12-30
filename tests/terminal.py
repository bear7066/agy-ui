#!/usr/bin/env python3
"""Offline end-to-end test. One executable plays the role of both PTY driver and fake agent."""

import json
import base64
import tempfile
import os
import pty
import select
import struct
import subprocess
import sys
import termios
import time
import signal
import fcntl
from pathlib import Path


PNG = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="


def server():
    def emit(**obj):
        print(json.dumps(dict(jsonrpc="2.0", **obj), ensure_ascii=False), flush=True)

    def update(kind, **args):
        emit(
            method="session/update",
            params=dict(sessionId=session, update=dict(sessionUpdate=kind, **args)),
        )

    session = "fixture"
    opts = [
        dict(
            id="model",
            type="select",
            currentValue="a",
            options=[dict(value="a", name="Alpha"), dict(value="b", name="Beta")],
        )
    ]
    pending = None
    expected = os.environ.get("TEST_LOAD_ID")
    for line in sys.stdin:
        m = json.loads(line)
        method = m.get("method")
        p = m.get("params", {})
        n = m.get("id")
        if expected and method not in ("initialize", "session/load", "session/close"):
            raise AssertionError(f"Unexpected request {method} when resuming by ID")

        def done(**data):
            emit(id=n, result=data)

        if method == "initialize":
            assert p["protocolVersion"] == 1 and not p["clientCapabilities"]
            done(
                protocolVersion=1,
                agentCapabilities={
                    "loadSession": True,
                    "promptCapabilities": {"image": True},
                    "sessionCapabilities": {"close": {}, "list": {}},
                },
            )
        elif method == "session/new":
            assert os.path.isabs(p["cwd"]) and p["mcpServers"] == []
            done(sessionId=session, configOptions=opts)
        elif method == "session/prompt":
            assert session == p["sessionId"]
            value = p["prompt"][0]["text"]
            pending = n
            if value == "test-image":
                assert p["prompt"] == [
                    dict(type="text", text=value),
                    dict(type="image", mimeType="image/png", data=PNG),
                ]
                update(
                    "agent_message_chunk", content=dict(type="text", text="image-ok")
                )
                done(stopReason="end_turn")
            elif value in ("first-turn", "queued-turn"):
                if value == "first-turn":
                    time.sleep(0.35)
                update(
                    "agent_message_chunk",
                    content=dict(type="text", text=value + "-done"),
                )
                done(stopReason="end_turn")
            elif value == "permission":
                emit(
                    id="perm",
                    method="session/request_permission",
                    params=dict(
                        sessionId=session,
                        toolCall={
                            "title": "Check repository",
                            "rawInput": {"command": "git status"},
                        },
                        options=[
                            {"kind": "allow_once", "optionId": "Y", "name": "Once"}
                        ],
                    ),
                )
            elif value == "stop":
                update("tool_call", title="waiting-tool", toolCallId="tool")
            else:
                assert value == "輸入🙂\n第二行"
                for text in ["收到", "兩行"]:
                    update("agent_message_chunk", content=dict(type="text", text=text))
                update(
                    "tool_call", title="lookup", toolCallId="one", status="in_progress"
                )
                update(
                    "tool_call_update",
                    toolCallId="one",
                    status="completed",
                    content=[
                        dict(
                            type="content",
                            content=dict(type="text", text="result-test"),
                        )
                    ],
                )
                update(
                    "agent_message_chunk", content=dict(type="text", text="完成回覆")
                )
                done(stopReason="end_turn")
        elif method is None:
            assert n == "perm" and m["result"]["outcome"] == {
                "outcome": "selected",
                "optionId": "Y",
            }
            update(
                "agent_message_chunk", content=dict(type="text", text="approved-once")
            )
            emit(id=pending, result={"stopReason": "end_turn"})
        elif method == "session/cancel":
            assert "id" not in m and pending and p["sessionId"] == session
            emit(id=pending, result={"stopReason": "cancelled"})
        elif method == "session/set_config_option":
            assert p["value"] == "b" and p["configId"] == "model"
            opts[0]["currentValue"] = "b"
            done(configOptions=opts)
        elif method == "session/list":
            done(sessions=[dict(sessionId="old", title="Load previous", cwd=p["cwd"])])
        elif method == "session/load":
            session = p["sessionId"]
            assert session == (expected or "old")
            for typ, item in [("user", "歷史問題"), ("agent", "歷史答覆")]:
                update(typ + "_message_chunk", content=dict(type="text", text=item))
            done(configOptions=opts)
        elif method == "session/close":
            done()
        else:
            raise AssertionError(method)


def test(args=(), replay=None):
    fd, slave = pty.openpty()

    def size(h, w):
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", h, w, 0, 0))

    size(26, 100)
    binary = Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/agy-ui").resolve()
    proc = subprocess.Popen(
        [binary, "--theme", "day", *args],
        stdout=slave,
        stdin=slave,
        stderr=slave,
        env=dict(
            os.environ,
            AGY_UI_BIN=str(Path(__file__).resolve()),
            TERM="xterm-256color",
            TEST_LOAD_ID=replay or "",
        ),
    )
    data = bytearray()

    def send(msg):
        os.write(fd, msg.encode())

    def expect(message):
        needle = message.encode()
        start = time.monotonic()
        while needle not in data:
            if time.monotonic() - start > 5 or proc.poll() is not None:
                raise AssertionError((message, bytes(data[-1150:])))
            if select.select([fd], [], [], 0.2)[0]:
                data.extend(os.read(fd, 65536))
        del data[: data.index(needle) + len(needle)]

    try:
        if replay:
            expect("歷史問題")
            expect("歷史答覆")
            send("\x04")
            assert proc.wait(timeout=4) == 0
            return
        expect("Alpha")
        send("\x1b[200~輸入🙂\n第二行\x1b[201~")
        expect("第二行")
        send("\r")
        expect("收到兩行")
        expect("完成回覆")
        send("\x14")
        expect("result-test")
        send("/model\r")
        expect("選擇")
        send("\x1b[B\r")
        expect("設定已更新")
        expect("Beta")
        send("first-turn\rqueued-turn\r")
        expect("排隊")
        expect("first-turn-done")
        expect("queued-turn-done")
        img = Path(os.environ["XDG_CONFIG_HOME"]) / "test photo.png"
        img.write_bytes(base64.b64decode(PNG))
        send(f"/image {img}\r")
        expect("已附加圖片")
        send("test-image\r")
        expect("image-ok")
        send("permission\r")
        expect("Check repository")
        expect("git status")
        send("\x1b[B\r")
        expect("approved-once")
        send("stop\r")
        expect("waiting-tool")
        send("\x1b")
        expect("已停止回覆")
        send("\x12")
        expect("Load previous")
        send("prev")
        expect("prev▏")
        send("\x10")
        expect("★ Load previous")
        send("\x05")
        expect("重新命名對話")
        send("本機名稱\r")
        expect("★ 本機名稱")
        send("\r")
        expect("歷史問題")
        expect("歷史答覆")
        size(15, 42)
        proc.send_signal(signal.SIGWINCH)
        expect("歷史答覆")
        send("\x04")
        assert proc.wait(timeout=4) == 0
        assert termios.tcgetattr(slave)[3] & termios.ICANON
        print(
            "PASS PTY, mixed paste, stream, tool, model, permission, cancellation, replay, resize, clean exit"
        )
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        os.close(fd)
        os.close(slave)


def test_conversation():
    ident = "00000000-0000-4000-8000-000000000001"
    for opt in ("--conversation", "--resume-id", "--resume", "-r"):
        test([opt + "=" + ident], ident)
        test([opt, ident], ident)
    print("PASS all eight conversation flag forms load only the requested session")


if __name__ == "__main__":
    if sys.argv[1:] == ["acp"]:
        server()
    else:
        with tempfile.TemporaryDirectory() as temp:
            os.environ["XDG_CONFIG_HOME"] = temp
            test()
            prefs = json.loads((Path(temp) / "agy-ui/config.json").read_text())
            state = prefs["projects"][str(Path.cwd().resolve())]
            assert state["last"] == "old" and state["sessions"]["old"] == {
                "name": "本機名稱",
                "star": True,
            }
            assert "first-turn" not in str(prefs) and PNG not in str(prefs)
            test(["--last"], "old")
            print("PASS image, queue, search, pin, rename, private preferences, --last")
            test_conversation()
