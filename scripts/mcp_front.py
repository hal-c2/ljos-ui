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

DECISION: an input that ends takes back nothing that came before it.
- Ended before a word was said (`</dev/null`), it is no client's: the command
  runs in place of this, and its output and status are the build's and then the
  server's.
- What was asked before the end is answered, however long the build takes, as no
  later call can ask how it went. Then the server is given the end too.
- A build nobody waits for is stopped, and so is any build once the client reads
  no answer either, or stops this by a signal, SIGKILL too (GUARDED).
- The status is the server's, or that of a build that failed; a session that
  needed no server ends with 0.

DECISION: no older program answers in the meantime. It would speak of another
tree's types with nothing in its answers to say so.
"""

import argparse
import collections
import json
import os
import re
import select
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
# Becomes the build, with a guard beside it that stops it when this is killed: nothing here runs
# after a SIGKILL, and cargo would build on for nobody, with the target directory locked. The guard
# reads a pipe (its descriptor is the first argument) which says when the build is over; one that
# ends before that is this having ended. The build's own process starts it, so no build is without
# one, and a shell between them, so it is no child the build knows nothing of. It lets go of the
# build's output, whose end is the build's.
GUARDED = """
pipe=$1
shift
( (
  exec <&"$pipe" >/dev/null 2>&1
  read -r over || kill -s TERM -- "-$$"
) & )
eval "exec $pipe<&-"
exec "$@"
"""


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
        # What the guard of a build that is not over reads.
        self.guarding = None
        self.started = 0.0
        self.said = collections.deque(maxlen=TAIL)
        self.hello = {}
        # The lists asked of the server to keep them, by the id each has.
        self.asked = {}
        # The requests that wait for the server, each on a thread of its own.
        self.waiting = 0
        # The client's input is at its end; it reads no answers either.
        self.ended = False
        self.gone = False
        self.listening = None
        self.status_code = 0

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
            try:
                sys.stdout.buffer.write(line)
                sys.stdout.buffer.flush()
            except BrokenPipeError:
                # Nobody reads it. The server is still read, or it would wait for that, and what
                # is left in the buffer goes nowhere, or Python fails on it as it ends.
                os.dup2(os.open(os.devnull, os.O_WRONLY), sys.stdout.fileno())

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
            try:
                guard, self.guarding = os.pipe()
                try:
                    self.server = subprocess.Popen(
                        ["bash", "-c", GUARDED, "mcp", str(guard), *self.command],
                        stdin=subprocess.PIPE,
                        stdout=subprocess.PIPE,
                        stderr=subprocess.PIPE,
                        pass_fds=[guard],
                        start_new_session=True,
                    )
                finally:
                    os.close(guard)
            except OSError as error:
                print(f"mcp: the build did not start: {error}", file=sys.stderr, flush=True)
                self.said.append(str(error))
                self.server = None
                self.dismiss_guard()
                self.state = "failed"
                self.status_code = 127
                self.changed.notify_all()
                return
            self.listening = threading.Thread(target=self.listen, args=(self.server,), daemon=True)
            self.listening.start()
        # It is read once the build is over: the server is what reads it.
        self.pass_on({"id": f"{OWN}initialize", "method": "initialize", "params": self.hello})

    def dismiss_guard(self):
        """Tells the guard that the build is over."""
        guarding, self.guarding = self.guarding, None
        if guarding is None:
            return
        try:
            os.write(guarding, b"over\n")
        except BrokenPipeError:
            pass  # It has gone already.
        os.close(guarding)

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
                self.dismiss_guard()
            self.changed.notify_all()
        if was == "ready":
            # The client sees a server that ended, as it would without this.
            print(f"mcp: the ljos server ended with status {code}", file=sys.stderr, flush=True)
            os._exit(self.exit_status(code) or 1)

    @staticmethod
    def exit_status(code):
        """What a shell says of a program that ended with `code`."""
        return code if code >= 0 else 128 - code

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
                self.dismiss_guard()
            self.changed.notify_all()
        for method in EMPTY:
            self.pass_on({"id": OWN + method, "method": method})
        for what in CHANGED:
            self.send({"method": f"notifications/{what}/list_changed"})
        return True

    def settled(self, seconds):
        """The state once the build is over, or as it is after `seconds` if the client can ask again."""
        by = time.monotonic() + seconds
        with self.changed:
            while self.state == "building":
                left = None if self.ended else by - time.monotonic()
                if left is not None and left <= 0:
                    break
                self.changed.wait(left)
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
        """Answers `lines` until they end, and says whether there were any."""
        spoken = False
        for line in lines:
            if not line.strip():
                continue
            spoken = True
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
        return spoken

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
            with self.changed:
                self.waiting += 1
            threading.Thread(target=self.wait_for_server, args=(id, method, params, line), daemon=True).start()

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

    def wait_for_server(self, *request):
        try:
            self.needs_server(*request)
        finally:
            with self.changed:
                self.waiting -= 1
                self.changed.notify_all()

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

    def finish(self):
        """The input has ended: what was asked before that is answered, if anybody reads it."""
        threading.Thread(target=self.watch_client, daemon=True).start()
        with self.changed:
            self.ended = True
            self.changed.notify_all()
            self.changed.wait_for(lambda: self.gone or not self.waiting)

    def watch_client(self):
        """Waits until nobody reads the output. A file always takes it."""
        poll = select.poll()
        poll.register(sys.stdout.fileno(), 0)
        # A device that cannot be polled (macOS) says POLLNVAL.
        if any(event & (select.POLLERR | select.POLLHUP) for _, event in poll.poll()):
            with self.changed:
                self.gone = True
                self.changed.notify_all()

    def close(self):
        """Ends the server with its input, or stops a build, which nobody waits for by now."""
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
            # Not left to the guard, which may have been killed. It is in this group too.
            try:
                os.killpg(server.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass  # It has just ended.
            return
        self.status_code = self.exit_status(server.wait())
        if was == "failed":
            self.status_code = self.status_code or 1
        # Its last answers may still be on their way through.
        self.listening.join(5)


def become(command):
    """Runs `command` in place of this."""
    # Python ignores these, and what it runs so would too.
    for ignored in (signal.SIGPIPE, signal.SIGXFSZ):
        signal.signal(ignored, signal.SIG_DFL)
    os.execvp(command[0], command)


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
        if not front.run(sys.stdin.buffer):
            become(asked.command)
        front.finish()
    finally:
        front.close()
    sys.exit(front.status_code)


if __name__ == "__main__":
    main()
