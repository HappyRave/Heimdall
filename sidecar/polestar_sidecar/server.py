from __future__ import annotations

import asyncio
import json
import logging
import sys
from typing import TextIO

from grpclib.const import Status
from grpclib.exceptions import GRPCError

from .command_error import CommandError

log = logging.getLogger(__name__)


def _server_failure(status: Status) -> str:
    if status is Status.DEADLINE_EXCEEDED:
        return "Polestar's servers didn't answer in time; try again"
    if status is Status.UNAVAILABLE:
        return "Polestar's servers are unavailable; try again later"
    return f"Polestar's servers failed ({status.name.lower().replace('_', ' ')})"

COMMANDS = {
    "start", "sign_in", "sign_out", "status", "sensors",
    "climate_start", "climate_stop", "lock", "unlock", "flash", "close_windows",
    "set_target_soc", "set_amp_limit", "set_charge_timer", "live",
    "location", "climate_timers", "set_climate_timer", "delete_climate_timer",
}


class Server:
    def __init__(self, out: TextIO = sys.stdout) -> None:
        self._out = out
        self.service = None
        self._tasks: set[asyncio.Task] = set()

    def emit(self, event: str, data: dict) -> None:
        self._write({"event": event, "data": data})

    def _write(self, message: dict) -> None:
        # Strict JSON: the app can't read NaN or Infinity.
        self._out.write(json.dumps(message, allow_nan=False) + "\n")
        self._out.flush()

    async def handle(self, line: str) -> dict:
        try:
            request = json.loads(line)
        except json.JSONDecodeError as e:
            # Not the line itself: a sign-in request carries the password.
            log.error("Unreadable request: %s", e)
            return {"id": None, "ok": False, "error": f"Unreadable request: {e}"}
        if not isinstance(request, dict):
            return {"id": None, "ok": False, "error": "A request must be a JSON object"}
        rid, cmd, args = request.get("id"), request.get("cmd"), request.get("args") or {}
        if cmd not in COMMANDS:
            return {"id": rid, "ok": False, "error": f"Unknown command {cmd!r}"}
        try:
            return {"id": rid, "ok": True, "data": await getattr(self.service, cmd)(**args)}
        except CommandError as e:
            return {"id": rid, "ok": False, "error": str(e)}
        except GRPCError as e:
            log.warning("Command %s failed on Polestar's servers: %s", cmd, e)
            return {"id": rid, "ok": False, "error": _server_failure(e.status)}
        except Exception as e:
            log.exception("Command %s failed", cmd)
            return {"id": rid, "ok": False, "error": f"{type(e).__name__}: {e}"}

    async def _serve(self, line: str) -> None:
        reply = await self.handle(line)
        try:
            self._write(reply)
        except (TypeError, ValueError) as e:
            # The answer can't be sent as JSON; still answer, or the app would wait for nothing.
            log.exception("Can't send the answer to request %s", reply.get("id"))
            self._write({"id": reply.get("id"), "ok": False, "error": f"Unsendable answer: {e}"})

    async def run(self, stdin: TextIO = sys.stdin) -> None:
        while line := await asyncio.to_thread(stdin.readline):
            if not line.strip():
                continue
            task = asyncio.create_task(self._serve(line))
            self._tasks.add(task)
            task.add_done_callback(self._tasks.discard)
        # The app closed the pipe: it is quitting.
        for failed in await asyncio.gather(*self._tasks, return_exceptions=True):
            if isinstance(failed, BaseException):
                log.error("A request failed while quitting: %r", failed)
        await self.service.close()
