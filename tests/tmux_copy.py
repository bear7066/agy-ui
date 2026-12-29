"""Exercise the optional installer without using a personal tmux server or clipboard."""

import io
import os
import runpy
import shutil
import stat
import subprocess
import tempfile
import unittest
from contextlib import ExitStack, redirect_stdout
from pathlib import Path
from unittest.mock import patch


HELPER = Path(__file__).resolve().parents[1] / "tmux-copy.command"
module = runpy.run_path(str(HELPER))
install = module["install"]
DEFAULT = module["DEFAULT"]
RULES = module["RULES"]
BLOCK = module["BLOCK"]
ORIGINAL = b"set -g mouse on\n# keep my other settings\n"


class InstallerTests(unittest.TestCase):
    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)
        self.config = (
            Path(stack.enter_context(tempfile.TemporaryDirectory())) / ".tmux.conf"
        )
        self.config.write_bytes(ORIGINAL)
        self.config.chmod(0o640)
        self.keys = DEFAULT.copy()
        self.fail_apply = False
        stack.enter_context(patch.dict(install.__globals__, tmux=self.tmux))
        stack.enter_context(redirect_stdout(io.StringIO()))

    def tmux(self, *args):
        if args[:2] == ("list-keys", "-T"):
            return self.keys[module["KEYS"].index(args[2:])]
        if args == ("show-options", "-gv", "mouse"):
            return "on"
        self.assertEqual(args[0], "source-file")
        lines = Path(args[-1]).read_text().splitlines()
        self.assertIn(lines, (DEFAULT, RULES))
        if "-n" not in args:
            self.keys = lines
            if self.fail_apply:
                self.fail_apply = False
                raise RuntimeError("interrupted apply")

    def test_install_repeat_and_undo(self):
        install(self.config, False)
        install(self.config, False)
        self.assertEqual(self.keys, RULES)
        self.assertEqual(self.config.read_bytes(), ORIGINAL + BLOCK)
        self.assertEqual(stat.S_IMODE(self.config.stat().st_mode), 0o640)
        backups = list(self.config.parent.glob(".tmux.conf.before-mouse-*"))
        self.assertEqual([p.read_bytes() for p in backups], [ORIGINAL])
        self.config.write_bytes(ORIGINAL + BLOCK + b"# later edit\n")
        install(self.config, True)
        self.assertEqual(self.keys, DEFAULT)
        self.assertEqual(self.config.read_bytes(), ORIGINAL + b"# later edit\n")

    def test_failure_restores_file_and_keys(self):
        self.fail_apply = True
        with self.assertRaisesRegex(RuntimeError, "interrupted apply"):
            install(self.config, False)
        self.assertEqual(self.config.read_bytes(), ORIGINAL)
        self.assertEqual(self.keys, DEFAULT)

    def test_expanded_tmux_key_names(self):
        self.keys = [
            'bind-key -T root MouseDrag1Pane if-shell -F "#{||:#{pane_in_mode},#{mouse_any_flag}}" { send-keys -M } { copy-mode -M }',
            "bind-key -T copy-mode MouseDragEnd1Pane send-keys -X copy-pipe-and-cancel",
            "bind-key -T copy-mode-vi MouseDragEnd1Pane send-keys -X copy-pipe-and-cancel",
        ]
        install(self.config, False)
        self.assertEqual(self.keys, RULES)

    def test_custom_bindings_preserved(self):
        with self.assertRaises(ValueError):
            module["edited"](ORIGINAL + b"bind -n MouseDrag1Pane send -M\n", False)
        self.keys = RULES.copy()
        self.keys[1] = self.keys[1].replace("/usr/bin/pbcopy", "custom-command")
        with self.assertRaises(RuntimeError):
            install(self.config, False)
        self.assertEqual(self.config.read_bytes(), ORIGINAL)
        self.assertIn("custom-command", self.keys[1])

    def test_preview_only_targets_drag_bindings(self):
        text = subprocess.check_output(
            [str(HELPER), "--preview"],
            text=True,
            env={"PATH": os.environ["PATH"], "HOME": str(self.config.parent)},
        )
        self.assertEqual(text.strip(), BLOCK.decode().strip())
        self.assertIn("#{!=:#{pane_current_command},agy-ui}", text)
        self.assertEqual(text.count("#{==:#{pane_current_command},agy-ui}"), 2)
        self.assertEqual(text.count("copy-pipe-and-cancel /usr/bin/pbcopy"), 2)
        self.assertNotIn("Wheel", text)
        self.assertEqual(self.config.read_bytes(), ORIGINAL)


@unittest.skipUnless(shutil.which("tmux"), "tmux is not installed")
class ServerTests(unittest.TestCase):
    def test_round_trip_on_private_server(self):
        # An explicit socket and empty config keep this isolated from existing sessions.
        with tempfile.TemporaryDirectory(dir="/tmp") as folder:
            path = Path(folder) / "tmux.sock"
            config = Path(folder) / ".tmux.conf"
            config.write_bytes(ORIGINAL)
            cmd = ["tmux", "-S", str(path), "-f", "/dev/null"]
            server = subprocess.run(
                [*cmd, "new-session", "-d", "/bin/sleep", "30"],
                capture_output=True,
                text=True,
                timeout=5,
            )
            if (
                "Operation not permitted" in server.stderr
                or "Permission denied" in server.stderr
            ):
                self.skipTest("private tmux socket unavailable")
            self.assertEqual(server.returncode, 0, server.stderr)
            self.assertTrue(path.is_socket(), server.stderr)

            def private_tmux(*args):
                return subprocess.check_output(
                    [*cmd, "-N", *args], text=True, timeout=5
                ).strip()

            try:
                private_tmux("set-option", "-g", "mouse", "on")
                with patch.dict(
                    install.__globals__, tmux=private_tmux
                ), redirect_stdout(io.StringIO()):
                    install(config, False)
                    self.assertEqual(config.read_bytes(), ORIGINAL + BLOCK)
                    install(config, True)
                    self.assertEqual(config.read_bytes(), ORIGINAL)
            finally:
                subprocess.run([*cmd, "kill-server"], check=False, timeout=5)


if __name__ == "__main__":
    unittest.main()
