"""Tests for mcp_front.py with stand-ins for the build and the server (mise run ci:test)."""

import json
import os
import select
import signal
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path

FRONT = Path(__file__).resolve().parent / "mcp_front.py"

# Builds for as long as the file `slow` is there (`beats` grows), fails where `broken` is, and
# then is a server that says which build it is of and echoes a call. All its processes hold the
# pipe `alive` open, from before the first one writes anything.
BACKEND = r"""
import json, os, subprocess, sys, time
here = sys.argv[1]
at = lambda name: os.path.join(here, name)
alive = os.open(at("alive"), os.O_WRONLY)
with open(at("builds"), "a") as file: file.write("x")
print("Compiling ljos", file=sys.stderr, flush=True)
if os.path.exists(at("slow")):
    # A program of its own, as cargo is.
    subprocess.run([sys.executable, "-c", '''if True:
        import os, sys, time
        while os.path.exists(sys.argv[1]):
            with open(sys.argv[2], "a") as file: file.write("x")
            time.sleep(0.02)
    ''', at("slow"), at("beats")], pass_fds=[alive])
if os.path.exists(at("broken")):
    print("\033[1m\033[91merror[E0433]\033[0m: cannot find `Scripts`", file=sys.stderr)
    sys.exit(101)
for line in sys.stdin:
    try: asked = json.loads(line)
    except ValueError: asked = None
    if not isinstance(asked, dict):
        print(json.dumps({"jsonrpc": "2.0", "id": None, "error": {"code": -32700, "message": "server"}}), flush=True)
        continue
    if "id" not in asked: continue
    method, result = asked["method"], {}
    if method == "initialize":
        result = {"protocolVersion": asked["params"]["protocolVersion"], "capabilities": {"tools": {}},
                  "serverInfo": {"name": "ljos", "version": "1"}, "instructions": "Real."}
    elif method == "tools/list": result = {"tools": [{"name": "qml_check"}]}
    elif method == "tools/call":
        params = asked.get("params")
        name = params["name"] if isinstance(params, dict) else "nothing"
        if name == "die": sys.exit(3)
        result = {"content": [{"type": "text", "text": "called " + name}]}
    print(json.dumps({"jsonrpc": "2.0", "id": asked["id"], "result": result}), flush=True)
"""


# Runs the front. What it starts holds `alive` from its first moment, before it is the stand-in
# and opens that itself, and so does the guard beside it.
RUN = r"""
import os, signal, subprocess, sys, threading, time
sys.path.insert(0, sys.argv.pop(1))
alive = sys.argv.pop(1)
import mcp_front
class Held(subprocess.Popen):
    def __init__(self, *args, pass_fds=(), **named):
        held = os.open(alive, os.O_WRONLY)
        try: super().__init__(*args, pass_fds=[*pass_fds, held], **named)
        finally: os.close(held)
subprocess.Popen = Held
"""

# Its own wait for the server returns late: what else hears that the server ended comes first.
LATE = r"""
wait = Held.wait
def late(*args, **named):
    code = wait(*args, **named)
    if threading.current_thread() is threading.main_thread(): time.sleep(0.5)
    return code
Held.wait = late
"""

# Its builds have lost their guard.
UNGUARDED = r"""
mcp_front.GUARDED = 'eval "exec $1<&-"; shift; exec "$@"'
"""

# It is killed as soon as it has started a build.
KILLED = r"""
start = Held.__init__
def killed(self, command, **named):
    start(self, command, **named)
    os.kill(os.getpid(), signal.SIGKILL)
Held.__init__ = killed
"""


class Client:
    def __init__(self, here, alive, wait="20", changed="", command=None):
        self.alive = alive
        command = command or [sys.executable, here / "backend.py", here]
        self.process = subprocess.Popen(
            [sys.executable, "-c", RUN + changed + "mcp_front.main()", FRONT.parent, here / "alive",
             "--kept", here / "kept" / "a.json", "--wait", wait, "--", *command],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
        )
        self.errors = []
        self.overhearing = threading.Thread(target=lambda: self.errors.extend(self.process.stderr), daemon=True)
        self.overhearing.start()
        # An answer that never comes fails its test, by the end of what it is read from.
        self.limit = threading.Timer(30, self.process.kill)
        self.limit.daemon = True
        self.limit.start()
        self.last = 0
        self.told = []

    def ask(self, method, **params):
        self.last += 1
        self.say({"id": self.last, "method": method, "params": params})
        return self.last

    def say(self, message):
        self.write(json.dumps({"jsonrpc": "2.0", **message}))

    def write(self, line):
        self.process.stdin.write(line + "\n")
        self.process.stdin.flush()

    def answer(self, id):
        while True:
            line = self.process.stdout.readline()
            if not line:
                raise EOFError
            message = json.loads(line)
            if message.get("id") == id:
                return message.get("result", message.get("error"))
            self.told.append(message.get("method"))

    def get(self, method, **params):
        return self.answer(self.ask(method, **params))

    def call(self, name, **arguments):
        result = self.get("tools/call", name=name, arguments=arguments)
        return result["content"][0]["text"], result.get("isError", False)

    def said(self):
        """All it said on its errors, once it has ended."""
        self.overhearing.join(10)
        return "".join(self.errors)

    def tools(self):
        return [tool["name"] for tool in self.get("tools/list")["tools"]]

    def hello(self):
        result = self.get("initialize", protocolVersion="2025-06-18", capabilities={})
        self.say({"method": "notifications/initialized"})
        return result

    def end(self):
        self.process.stdin.close()
        code = self.process.wait(10)
        self.process.stdout.close()
        return code

    def left(self):
        """Waits, once the front has ended, until all it started has too, and says whether something
        is still there after 10 s."""
        self.process.wait(10)
        try:
            os.read(self.alive, 1)
        except BlockingIOError:
            return not select.select([self.alive], [], [], 10)[0]
        return False

    def stop(self):
        self.limit.cancel()
        with self.process as process:
            process.kill()
            # What it started writes into the directory that is removed next.
            if self.left():
                raise AssertionError("the front was killed, and what it started goes on")


class McpFront(unittest.TestCase):
    def setUp(self):
        place = tempfile.TemporaryDirectory()
        self.addCleanup(place.cleanup)
        self.here = Path(place.name)
        (self.here / "backend.py").write_text(BACKEND)
        os.mkfifo(self.here / "alive")
        self.alive = os.open(self.here / "alive", os.O_RDONLY | os.O_NONBLOCK)
        self.addCleanup(os.close, self.alive)

    def client(self, **settings):
        client = Client(self.here, self.alive, **settings)
        self.addCleanup(client.stop)
        return client

    def builds(self):
        file = self.here / "builds"
        return len(file.read_text()) if file.exists() else 0

    def test_a_session_that_uses_no_tool_builds_nothing(self):
        client = self.client()
        self.assertEqual(client.hello()["protocolVersion"], "2025-06-18")
        self.assertEqual(client.tools(), ["ljos_build"])
        self.assertEqual(client.get("prompts/list"), {"prompts": []})
        self.assertEqual(client.get("ping"), {})
        self.assertEqual(client.end(), 0)
        self.assertEqual(self.builds(), 0)

    def test_the_handshake_and_a_ping_are_answered_while_it_builds(self):
        (self.here / "slow").touch()
        client = self.client()
        client.hello()
        waiting = client.ask("tools/call", name="qml_check", arguments={})
        self.assertEqual(client.get("ping"), {})
        text, error = client.call("ljos_build", wait_seconds=0)
        self.assertIn("still being built", text)
        self.assertFalse(error)
        (self.here / "slow").unlink()
        # The call that started the build is the server's once it is there.
        self.assertEqual(client.answer(waiting)["content"][0]["text"], "called qml_check")
        self.assertIn("notifications/tools/list_changed", client.told)
        self.assertEqual(client.tools(), ["qml_check"])
        self.assertEqual(client.call("ljos_build"), ("ljos is built, and its tools are ready.", False))
        self.assertEqual(client.end(), 0)
        self.assertEqual(self.builds(), 1)

    def test_a_call_that_outwaits_the_build_is_told_so(self):
        (self.here / "slow").touch()
        client = self.client(wait="0.1")
        client.hello()
        text, error = client.call("qml_check")
        self.assertIn("still being built", text)
        self.assertTrue(error)
        # The build may need longer than the first call waits to say anything.
        while "It last said" not in text:
            text, _ = client.call("qml_check")
        self.assertIn("Compiling ljos", text)

    def test_a_failed_build_is_read_through_the_server_and_built_again(self):
        (self.here / "broken").touch()
        client = self.client()
        client.hello()
        for _ in range(2):
            text, error = client.call("qml_check")
            self.assertIn("error[E0433]: cannot find `Scripts`", text)
            self.assertTrue(error)
        self.assertEqual(self.builds(), 1)
        self.assertIn("did not build", client.get("resources/read", uri="ljos://lints")["message"])
        (self.here / "broken").unlink()
        self.assertFalse(client.call("ljos_build")[1])
        self.assertEqual(client.call("qml_check")[0], "called qml_check")
        self.assertEqual(self.builds(), 2)
        self.assertEqual(client.end(), 0)

    def test_the_next_session_lists_what_the_last_server_had(self):
        client = self.client()
        client.hello()
        client.call("ljos_build")
        client.tools()
        client.end()
        client = self.client()
        self.assertIn("Real.", client.hello()["instructions"])
        self.assertEqual(client.tools(), ["ljos_build", "qml_check"])
        client.end()
        self.assertEqual(self.builds(), 1)

    def test_a_kept_file_that_is_no_json_is_as_none(self):
        (self.here / "kept").mkdir()
        (self.here / "kept" / "a.json").write_text("{")
        client = self.client()
        client.hello()
        self.assertEqual(client.tools(), ["ljos_build"])

    def test_a_server_that_ends_ends_this(self):
        client = self.client()
        client.hello()
        client.call("ljos_build")
        client.ask("tools/call", name="die", arguments={})
        self.assertEqual(client.process.wait(10), 3)

    def test_a_line_that_is_no_call_ends_nothing(self):
        lines = [
            '{"ljos_build',
            '["ljos_build"]',
            '{"method": "tools/call", "params": {"name": "ljos_build"}}',
        ]
        calls = [{}, {"params": None}, {"params": ["ljos_build"]}]
        client = self.client()
        client.hello()
        for ready in (False, True):
            with self.subTest(ready=ready):
                if ready:
                    client.call("ljos_build")
                for line in lines:
                    client.write(line)
                self.assertEqual(client.get("ping"), {})
        for number, call in enumerate(calls):
            with self.subTest(call=call):
                id = f"ljos_build {number}"
                client.say({"id": id, "method": "tools/call", **call})
                self.assertIsNotNone(client.answer(id))
        self.assertEqual(client.end(), 0)

    def test_arguments_that_are_no_object_are_as_none(self):
        client = self.client()
        client.hello()
        client.say({"id": "x", "method": "tools/call", "params": {"name": "ljos_build", "arguments": [1]}})
        self.assertFalse(client.answer("x")["isError"])

    def test_a_client_that_goes_is_no_server_that_ended(self):
        client = self.client(changed=LATE)
        client.hello()
        client.call("ljos_build")
        self.assertEqual(client.end(), 0)

    def test_what_was_asked_before_the_input_ended_is_answered(self):
        slow = self.here / "slow"
        asked = {
            "tools/call": {"name": "qml_check", "arguments": {}},
            "resources/read": {"uri": "ljos://lints"},
        }
        # The build goes on for longer than a call waits while the client can ask again.
        for how in ("before it builds", "while it builds", "once it is ready"):
            for method, params in asked.items():
                with self.subTest(how, method=method):
                    (self.here / "builds").unlink(missing_ok=True)
                    client = self.client(wait="0.1")
                    client.hello()
                    if how == "once it is ready":
                        client.call("ljos_build", wait_seconds=20)
                    else:
                        slow.touch()
                    if how == "while it builds":
                        client.call("ljos_build", wait_seconds=0)
                    ids = [client.ask(method, **params) for _ in range(3)]
                    client.process.stdin.close()
                    if slow.exists():
                        time.sleep(0.4)
                        slow.unlink()
                    # Calls that waited together are answered in any order.
                    answers = [json.loads(line) for line in client.process.stdout]
                    answers = {answer["id"]: answer for answer in answers if "id" in answer}
                    for id in ids:
                        self.assertIn("result", answers[id])
                        self.assertFalse(answers[id]["result"].get("isError"))
                    self.assertEqual(client.process.wait(10), 0)
                    self.assertEqual(self.builds(), 1)

    def test_a_build_that_fails_after_the_input_ended_gives_its_status(self):
        (self.here / "broken").touch()
        client = self.client()
        client.hello()
        call = client.ask("tools/call", name="qml_check", arguments={})
        client.process.stdin.close()
        self.assertIn("cannot find `Scripts`", client.answer(call)["content"][0]["text"])
        self.assertEqual(client.process.wait(10), 101)
        self.assertIn("cannot find `Scripts`", client.said())

    def test_a_command_that_is_not_there_is_a_build_that_failed(self):
        client = self.client(command=[self.here / "nothing"])
        client.hello()
        self.assertIn("nothing", client.call("qml_check")[0])
        self.assertEqual(client.end(), 127)

    def test_a_server_that_fails_after_the_input_ended_gives_its_status(self):
        client = self.client()
        client.hello()
        client.call("ljos_build")
        client.ask("tools/call", name="die", arguments={})
        self.assertEqual(client.end(), 3)

    def test_with_no_client_the_command_runs_as_it_would_alone(self):
        for broken, status in ((False, 0), (True, 101)):
            for nothing in ("", "\n"):
                with self.subTest(broken=broken, nothing=nothing):
                    (self.here / "builds").unlink(missing_ok=True)
                    if broken:
                        (self.here / "broken").touch()
                    client = self.client()
                    client.process.stdin.write(nothing)
                    self.assertEqual(client.end(), status)
                    self.assertEqual(self.builds(), 1)
                    self.assertEqual("cannot find `Scripts`" in client.said(), broken)

    def test_a_client_that_goes_stops_the_build(self):
        beats = self.here / "beats"
        goings = {
            "closes its end": lambda client: client.end(),
            "sends SIGTERM": lambda client: client.process.terminate(),
            "sends SIGINT": lambda client: client.process.send_signal(signal.SIGINT),
            "sends SIGKILL": lambda client: client.process.kill(),
            "waits, and closes both ends": lambda client: (wait(client), client.process.stdout.close()),
            "waits, and sends SIGTERM": lambda client: (wait(client), client.process.terminate()),
        }

        def wait(client):
            client.ask("tools/call", name="ljos_build", arguments={"wait_seconds": 600})
            client.process.stdin.close()

        for how, go in goings.items():
            with self.subTest(how):
                (self.here / "slow").touch()
                client = self.client(wait="0.1")
                client.hello()
                while not beats.exists():
                    client.call("qml_check")
                go(client)
                client.process.wait(5)
                self.assertFalse(client.left(), "it builds on")
                beats.unlink()

    def test_a_front_killed_as_it_starts_the_build_stops_it(self):
        # One that says nothing: what it says would end it, with nobody there to read that.
        client = self.client(changed=KILLED, command=["sleep", "60"])
        client.hello()
        client.ask("tools/call", name="ljos_build", arguments={})
        self.assertEqual(client.process.wait(10), -signal.SIGKILL)
        self.assertFalse(client.left(), "it builds on")

    def test_a_guard_that_has_gone_is_not_missed(self):
        slow = self.here / "slow"
        with self.subTest("the build is over"):
            client = self.client(changed=UNGUARDED)
            client.hello()
            self.assertEqual(client.call("qml_check"), ("called qml_check", False))
            self.assertEqual(client.end(), 0)
        with self.subTest("the client goes while it builds"):
            slow.touch()
            client = self.client(changed=UNGUARDED)
            client.hello()
            while not (self.here / "beats").exists():
                client.call("ljos_build", wait_seconds=0.1)
            self.assertEqual(client.end(), 0)
            self.assertFalse(client.left(), "it builds on")


if __name__ == "__main__":
    unittest.main()
