"""Stands in front of the ljos MCP server while it is built (mise-tasks/mcp).

    mcp_front.py --kept <file> -- <command that builds ljos and becomes the server>

An MCP client gives a server some 30 s to answer `initialize`, and building
ljos takes longer than that, more so behind other builds. So this answers the
handshake itself, and the command is started by the first request that needs
the server: a session that never uses ljos builds nothing.

Until the server answers, what it can do is listed as it was the last time one
ran for this checkout (kept in <file>), with one tool more, `ljos_build`, which
waits for the build and says how it goes: a compiler's error is read there, not
guessed from a closed connection. Then the client is told that the lists
changed, and every message goes through as it is.

DECISION: no older program answers in the meantime. It would speak of another
tree's types with nothing in its answers to say so.
"""

import argparse
import collections
import json
import os
import re
import signal
import subprocess
import sys
import threading
import time

BUILD_TOOL = {
    "name": "ljos_build",
    "description": "Builds the ljos server from this checkout, which the other tools need, and says how "
    "the build goes: ready, still building, or failed with the compiler's error. Waits up to "
    "`wait_seconds`. Called again after a failed build, it builds again. The other tools start "
    "the build too, when they are the first to be called.",
    "inputSchema": {
        "type": "object",
        "additionalProperties": False,
        "properties": {
            "wait_seconds": {
                "type": "number",
                "minimum": 0,
                "maximum": 600,
                "description": "How long to wait for the build before answering (default 25).",
            }
        },
    },
}
# What is listed before a server has run here: nothing.
EMPTY = {
    "tools/list": {"tools": []},
    "prompts/list": {"prompts": []},
    "resources/list": {"resources": []},
    "resources/templates/list": {"resourceTemplates": []},
}
# mise.toml has cargo colour what it says, wherever that goes.
COLOUR = re.compile(r"\x1b\[[0-9;]*m")
CHANGED = ("tools", "prompts", "resources")
# The version said to a client that names none.
PROTOCOL = "2025-06-18"
# Below the minute some clients give a call.
WAIT = 25.0
# The end of the build's output, where the error is.
TAIL = 60
OWN = "ljos-front:"


def members(message, name):
    """The object `name` of `message`: an empty one where it is left out or no object."""
    found = message.get(name)
    return found if isinstance(found, dict) else {}


class Front:
    def __init__(self, command, kept, wait=WAIT):
        self.command = command
        self.kept_file = kept
        self.wait = wait
        self.kept = self.read_kept()
        self.changed = threading.Condition()
        self.out = threading.Lock()
        # idle, building, ready, failed, closed
        self.state = "idle"
        self.server = None
        self.started = 0.0
        self.said = collections.deque(maxlen=TAIL)
        self.hello = {}
        # The lists asked of the server to keep them, by the id each has.
        self.asked = {}

    def read_kept(self):
        try:
            with open(self.kept_file, encoding="utf-8") as file:
                kept = json.load(file)
            return kept if isinstance(kept, dict) else {}
        except (OSError, ValueError):
            return {}

    def keep(self, method, result):
        self.kept[method] = result
        beside = f"{self.kept_file}.{os.getpid()}"
        try:
            os.makedirs(os.path.dirname(self.kept_file) or ".", exist_ok=True)
            with open(beside, "w", encoding="utf-8") as file:
                json.dump(self.kept, file)
            os.replace(beside, self.kept_file)
        except OSError as error:
            print(f"mcp: what the server lists is not kept: {error}", file=sys.stderr)

    # --- To the client -----------------------------------------------------------

    def send(self, message):
        self.write(json.dumps({"jsonrpc": "2.0", **message}).encode() + b"\n")

    def write(self, line):
        with self.out:
            sys.stdout.buffer.write(line)
            sys.stdout.buffer.flush()

    def answer(self, id, result):
        self.send({"id": id, "result": result})

    def tell(self, id, text, error):
        self.answer(id, {"content": [{"type": "text", "text": text}], "isError": error})

    # --- The server --------------------------------------------------------------

    def start(self):
        """Starts the build unless one runs or has ended well."""
        with self.changed:
            if self.state in ("building", "ready", "closed"):
                return
            self.state = "building"
            self.started = time.monotonic()
            self.said.clear()
            self.asked.clear()
            # A session of its own: the build is a shell, cargo and compilers,
            # which are stopped together.
            self.server = subprocess.Popen(
                self.command,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                start_new_session=True,
            )
            server = self.server
        threading.Thread(target=self.listen, args=(server,), daemon=True).start()
        # It is read once the build is over: the server is what reads it.
        self.pass_on({"id": f"{OWN}initialize", "method": "initialize", "params": self.hello})

    def pass_on(self, message):
        self.to_server(json.dumps({"jsonrpc": "2.0", **message}).encode() + b"\n")

    def to_server(self, line):
        try:
            self.server.stdin.write(line)
            self.server.stdin.flush()
        except (BrokenPipeError, ValueError):
            pass  # `listen` says that it ended.

    def listen(self, server):
        errors = threading.Thread(target=self.overhear, args=(server,), daemon=True)
        errors.start()
        for line in server.stdout:
            if not self.is_ours(line):
                self.write(line)
        code = server.wait()
        errors.join(5)
        with self.changed:
            was = self.state
            if was != "closed":
                self.state = "failed"
            self.changed.notify_all()
        if was == "ready":
            # The client sees a server that ended, as it would without this.
            print(f"mcp: the ljos server ended with status {code}", file=sys.stderr, flush=True)
            os._exit(code if code > 0 else 1)

    def overhear(self, server):
        for line in server.stderr:
            sys.stderr.buffer.write(line)
            sys.stderr.buffer.flush()
            self.said.append(COLOUR.sub("", line.decode("utf-8", "replace").rstrip("\n")))

    def is_ours(self, line):
        """Whether the server's `line` answers what this asked, and so is not the client's."""
        if OWN.encode() not in line:
            return False
        try:
            message = json.loads(line)
        except ValueError:
            return False
        id = message.get("id") if isinstance(message, dict) else None
        if not isinstance(id, str) or not id.startswith(OWN):
            return False
        method = id[len(OWN) :]
        result = message.get("result")
        if method != "initialize":
            if result is not None:
                self.keep(method, result)
            return True
        self.pass_on({"method": "notifications/initialized"})
        if result is not None:
            self.keep("initialize", result)
        with self.changed:
            if self.state == "building":
                self.state = "ready"
            self.changed.notify_all()
        for method in EMPTY:
            self.pass_on({"id": OWN + method, "method": method})
        for what in CHANGED:
            self.send({"method": f"notifications/{what}/list_changed"})
        return True

    def settled(self, seconds):
        """The state once the build is over, or as it is after `seconds`."""
        with self.changed:
            self.changed.wait_for(lambda: self.state != "building", seconds)
            return self.state

    def status(self, state):
        if state == "ready":
            return "ljos is built, and its tools are ready."
        if state == "failed":
            said = "\n".join(self.said)
            return f"ljos did not build. Call ljos_build to build again.\n\n{said}"
        took = int(time.monotonic() - self.started)
        last = f" It last said: {self.said[-1]}" if self.said else ""
        return f"ljos is still being built, for {took} s so far. Call ljos_build to wait for it.{last}"

    # --- From the client -----------------------------------------------------------

    def run(self, lines):
        for line in lines:
            if not line.strip():
                continue
            if self.state == "ready":
                if not self.is_build_call(line):
                    self.to_server(line)
                continue
            try:
                message = json.loads(line)
            except ValueError:
                self.send({"id": None, "error": {"code": -32700, "message": "not JSON"}})
                continue
            if isinstance(message, dict) and "id" in message and "method" in message:
                self.request(message, line)

    def is_build_call(self, line):
        """Answers a call of `ljos_build`, which the server knows nothing of."""
        if BUILD_TOOL["name"].encode() not in line:
            return False
        try:
            message = json.loads(line)
        except ValueError:
            return False  # The server says what is wrong with it.
        if not isinstance(message, dict) or "id" not in message or message.get("method") != "tools/call":
            return False
        if members(message, "params").get("name") != BUILD_TOOL["name"]:
            return False
        self.tell(message["id"], self.status("ready"), False)
        return True

    def request(self, message, line):
        id, method = message["id"], message["method"]
        params = members(message, "params")
        if method == "initialize":
            self.hello = params
            self.answer(id, self.handshake(params))
        elif method == "ping":
            self.answer(id, {})
        elif method in EMPTY:
            result = dict(self.kept.get(method, EMPTY[method]))
            if method == "tools/list":
                result["tools"] = [BUILD_TOOL, *result["tools"]]
            self.answer(id, result)
        else:
            # Not on this thread, which has to go on reading: a ping, or
            # another call, comes while this one waits.
            threading.Thread(target=self.needs_server, args=(id, method, params, line), daemon=True).start()

    def handshake(self, params):
        kept = self.kept.get("initialize", {})
        note = (
            "The ljos server is built from this checkout when a tool is first called; until then "
            "`ljos_build` says how the build goes, and the lists are those of the last server built here."
        )
        return {
            "protocolVersion": params.get("protocolVersion", PROTOCOL),
            "capabilities": {what: {"listChanged": True} for what in CHANGED},
            "serverInfo": kept.get("serverInfo", {"name": "ljos", "version": "not built yet"}),
            "instructions": "\n\n".join(filter(None, [note, kept.get("instructions")])),
        }

    def needs_server(self, id, method, params, line):
        building = method == "tools/call" and params.get("name") == BUILD_TOOL["name"]
        seconds = self.wait
        if building:
            asked = members(params, "arguments").get("wait_seconds", seconds)
            if isinstance(asked, (int, float)):
                seconds = min(max(asked, 0), 600)
        # A failed build is told of once by whoever waited; only asking for
        # it builds again.
        if building or self.state == "idle":
            self.start()
        state = self.settled(seconds)
        if building:
            self.tell(id, self.status(state), state == "failed")
        elif state == "ready":
            self.to_server(line)
        elif method == "tools/call":
            self.tell(id, self.status(state), True)
        else:
            self.send({"id": id, "error": {"code": -32000, "message": self.status(state)}})

    def close(self):
        """The client is gone: the server ends with its input, and a build is stopped."""
        with self.changed:
            was = self.state
            # The server's end is then no news to `listen`.
            self.state = "closed"
        server = self.server
        if server is None:
            return
        try:
            server.stdin.close()
        except BrokenPipeError:
            pass
        if was == "building":
            try:
                os.killpg(server.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass  # It has just ended.
        else:
            server.wait()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--kept", required=True)
    parser.add_argument("--wait", type=float, default=WAIT)
    parser.add_argument("command", nargs="+")
    asked = parser.parse_args()
    front = Front(asked.command, asked.kept, asked.wait)
    # A client may stop its server by a signal, without closing its input.
    for sent in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        signal.signal(sent, lambda number, _: sys.exit(128 + number))
    try:
        front.run(sys.stdin.buffer)
    finally:
        front.close()


if __name__ == "__main__":
    main()
