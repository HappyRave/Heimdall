import io
import json

from polestar_sidecar.command_error import CommandError
from polestar_sidecar.server import Server


class Service:
    async def status(self):
        return {"soc": 90}

    async def unlock(self):
        raise CommandError("The car is offline")

    async def lock(self):
        raise ValueError("boom")

    async def set_amp_limit(self, amps):
        return {"amps": amps}

    async def live(self, on):
        self.live_off = not on
        return {"live": on}


def server() -> tuple[Server, io.StringIO]:
    out = io.StringIO()
    s = Server(out)
    s.service = Service()
    return s, out


async def test_success_with_args():
    s, _ = server()
    assert await s.handle('{"id": 1, "cmd": "set_amp_limit", "args": {"amps": 10}}') == {"id": 1, "ok": True, "data": {"amps": 10}}


async def test_refusal_message_passes_through():
    s, _ = server()
    assert await s.handle('{"id": 2, "cmd": "unlock"}') == {"id": 2, "ok": False, "error": "The car is offline"}


async def test_unexpected_error_names_its_type():
    s, _ = server()
    assert await s.handle('{"id": 3, "cmd": "lock"}') == {"id": 3, "ok": False, "error": "ValueError: boom"}


async def test_unknown_command():
    s, _ = server()
    assert (await s.handle('{"id": 4, "cmd": "format_disk"}'))["error"] == "Unknown command 'format_disk'"


async def test_emit_writes_one_json_line():
    s, out = server()
    s.emit("battery", {"soc": 41})
    assert json.loads(out.getvalue()) == {"event": "battery", "data": {"soc": 41}}


async def test_run_answers_each_line_and_stops_live_at_eof():
    s, out = server()
    await s.run(io.StringIO('{"id": 1, "cmd": "status"}\n\n{"id": 2, "cmd": "unlock"}\n'))
    lines = [json.loads(line) for line in out.getvalue().splitlines()]
    assert sorted(m["id"] for m in lines) == [1, 2]
    assert s.service.live_off is True
