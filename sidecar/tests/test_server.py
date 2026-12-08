import asyncio
import io
import json

import pytest
from grpclib.const import Status
from grpclib.exceptions import GRPCError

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

    async def climate_timers(self):
        return {"when": object()}

    async def sensors(self):
        return {"power_kw": float("nan")}

    async def flash(self):
        raise GRPCError(Status.DEADLINE_EXCEEDED, "CallOptions deadline exceeded after 4.99s. [remote_addr=dtl-database-api]")

    async def close_windows(self):
        raise GRPCError(Status.PERMISSION_DENIED, "no")

    async def close(self):
        self.closed = True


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


async def test_a_polestar_server_failure_reads_as_one_and_logs_the_details(caplog):
    s, _ = server()
    assert await s.handle('{"id": 5, "cmd": "flash"}') == {
        "id": 5, "ok": False, "error": "Polestar's servers didn't answer in time; try again",
    }
    assert await s.handle('{"id": 6, "cmd": "close_windows"}') == {
        "id": 6, "ok": False, "error": "Polestar's servers failed (permission denied)",
    }
    assert "dtl-database-api" in caplog.text


async def test_unknown_command():
    s, _ = server()
    assert (await s.handle('{"id": 4, "cmd": "format_disk"}'))["error"] == "Unknown command 'format_disk'"


async def test_emit_writes_one_json_line():
    s, out = server()
    s.emit("battery", {"soc": 41})
    assert json.loads(out.getvalue()) == {"event": "battery", "data": {"soc": 41}}


async def test_malformed_requests_still_get_an_answer():
    s, _ = server()
    assert (await s.handle("{not json"))["error"].startswith("Unreadable request")
    assert await s.handle("[1, 2]") == {"id": None, "ok": False, "error": "A request must be a JSON object"}


async def test_an_unreadable_request_is_not_logged(caplog):
    s, _ = server()
    await s.handle('{"cmd": "sign_in", "args": {"password": "hunter2"')
    assert "Unreadable request" in caplog.text and "hunter2" not in caplog.text


async def test_an_answer_that_cant_be_sent_becomes_an_error():
    s, out = server()
    await s._serve('{"id": 5, "cmd": "climate_timers"}')
    reply = json.loads(out.getvalue())
    assert reply["id"] == 5 and reply["ok"] is False and "Unsendable" in reply["error"]


async def test_a_number_json_cannot_carry_becomes_an_error():
    s, out = server()
    await s._serve('{"id": 6, "cmd": "sensors"}')
    # Strict JSON, as the app's reader expects: no NaN.
    reply = json.loads(out.getvalue(), parse_constant=lambda c: pytest.fail(f"sent {c}"))
    assert reply["id"] == 6 and reply["ok"] is False and "Unsendable" in reply["error"]


async def test_a_task_that_fails_still_lets_the_service_close():
    s, out = server()

    def broken(_):
        raise BrokenPipeError("the app is gone")

    async def slow():
        # Still running when the input ends.
        await asyncio.sleep(0.05)
        return {}

    s._write = broken
    s.service.status = slow
    await s.run(io.StringIO('{"id": 1, "cmd": "status"}\n'))
    assert s.service.closed is True


async def test_run_answers_each_line_and_closes_at_eof():
    s, out = server()
    await s.run(io.StringIO('{"id": 1, "cmd": "status"}\n\n{"id": 2, "cmd": "unlock"}\n'))
    lines = [json.loads(line) for line in out.getvalue().splitlines()]
    assert sorted(m["id"] for m in lines) == [1, 2]
    assert s.service.closed is True
