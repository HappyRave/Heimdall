import asyncio
from types import SimpleNamespace

import pytest
from polestar_api.exceptions import AuthError, NetworkError
from polestar_api.models.climatization import HeatingIntensity
from polestar_api.models.charging import AmpLimitResponse, ChargeTargetLevelSettingType, TargetSocResponse
from polestar_api.models.honkflash import HonkFlashAction
from polestar_api.models.common import Weekday
from polestar_api.models.invocation import InvocationStatus
from polestar_api.models.parking_climate_timer import ParkingClimateTimer

from polestar_sidecar import car_service
from polestar_sidecar.car_service import CarService
from polestar_sidecar.command_error import CommandError
from polestar_sidecar.server import COMMANDS

from . import fakes


class Harness:
    def __init__(self, saved=None, cars=None):
        self.events = []
        self.apis = []
        self.credentials = fakes.FakeCredentials(saved)
        self.tokens = fakes.FakeTokens()
        self.gate: asyncio.Event | None = None

        def factory(email, password, token_store):
            api = fakes.FakeApi(email, password, cars, token_store)
            api.gate = self.gate
            self.apis.append(api)
            return api

        self.service = CarService(self.credentials, self.tokens, lambda e, d: self.events.append((e, d)), factory)

    @property
    def car(self):
        return self.apis[-1].cars[0]


async def signed_in() -> Harness:
    h = Harness(saved=("me@example.com", "pw"))
    await h.service.start()
    return h


async def test_start_without_saved_login():
    h = Harness()
    assert await h.service.start() == {"signed_in": False, "email": None}
    assert h.apis == []


async def test_start_with_saved_login_connects():
    h = Harness(saved=("me@example.com", "pw"))
    assert await h.service.start() == {"signed_in": True, "email": "me@example.com"}
    assert h.apis[0].email == "me@example.com"


async def test_sign_in_saves_only_after_a_good_login():
    h = Harness()
    with pytest.raises(AuthError):
        await h.service.sign_in("me@example.com", "wrong")
    assert h.credentials.saved is None
    await h.service.sign_in("me@example.com", "pw")
    assert h.credentials.saved == ("me@example.com", "pw")
    assert h.apis[-1].token_store is h.tokens


async def test_sign_in_forgets_an_earlier_accounts_token():
    h = Harness()
    await h.service.sign_in("me@example.com", "pw")
    assert h.tokens.cleared == 1


async def test_sign_out_closes_and_forgets():
    h = await signed_in()
    await h.service.sign_out()
    assert h.apis[0].closed and h.credentials.saved is None and h.tokens.cleared == 1
    with pytest.raises(CommandError, match="Not signed in"):
        await h.service.status()


@pytest.mark.parametrize("password", ["wrong", "mfa"])
async def test_start_with_a_rejected_login_is_signed_out_and_forgets_it(password):
    h = Harness(saved=("me@example.com", password))
    assert await h.service.start() == {"signed_in": False, "email": "me@example.com"}
    assert h.apis[0].closed
    assert h.credentials.saved is None and h.tokens.cleared == 1


async def test_start_keeps_the_login_when_the_login_page_fails():
    h = Harness(saved=("me@example.com", "login page down"))
    with pytest.raises(AuthError, match="status 503"):
        await h.service.start()
    assert h.apis[0].closed
    assert h.credentials.saved == ("me@example.com", "login page down") and h.tokens.cleared == 0


async def test_a_failed_sign_in_keeps_the_working_session():
    h = await signed_in()
    with pytest.raises(AuthError):
        await h.service.sign_in("other@example.com", "wrong")
    assert not h.apis[0].closed and h.apis[1].closed
    assert h.credentials.saved == ("me@example.com", "pw")
    assert (await h.service.status())["battery"]["soc"] == 90


async def test_a_good_sign_in_replaces_the_session():
    h = await signed_in()
    await h.service.sign_in("other@example.com", "pw")
    assert h.apis[0].closed and not h.apis[1].closed


def refuse_logins(h: Harness, message: str = "Invalid username or password") -> None:
    """The car's reads fail as when the library's fallback login meets a changed password."""

    async def refused():
        # Yields first, so reads sent together are all in flight when they fail.
        await asyncio.sleep(0)
        raise AuthError(message)

    h.car.get_availability = refused
    h.car.get_parked_location = refused


async def test_a_password_rejected_mid_session_is_forgotten_once_and_reported():
    h = await signed_in()
    refuse_logins(h)
    results = await asyncio.gather(h.service.status(), h.service.location(), return_exceptions=True)
    assert all(isinstance(r, CommandError) and "sign in again" in str(r) for r in results)
    assert h.credentials.saved is None and h.tokens.cleared == 1 and h.apis[0].closed
    assert h.events == [("signed_out", {"email": "me@example.com"})]
    with pytest.raises(CommandError, match="Not signed in"):
        await h.service.status()


def test_every_read_and_command_forgets_a_rejected_login():
    session = {"start", "sign_in", "sign_out", "live"}
    unguarded = [c for c in COMMANDS - session if not hasattr(getattr(CarService, c), "__wrapped__")]
    assert unguarded == []


async def test_a_failing_login_page_mid_session_keeps_the_login():
    h = await signed_in()
    refuse_logins(h, "Keycloak login failed (status 503, page unknown)")
    with pytest.raises(AuthError, match="status 503"):
        await h.service.status()
    assert h.credentials.saved == ("me@example.com", "pw") and not h.apis[0].closed
    assert h.events == []


async def test_start_without_network_raises_so_the_app_retries():
    h = Harness(saved=("me@example.com", "offline"))
    with pytest.raises(NetworkError):
        await h.service.start()
    assert h.apis[0].closed


async def test_failed_vehicle_list_closes_the_connection():
    h = Harness()
    with pytest.raises(RuntimeError):
        await h.service.sign_in("me@example.com", "broken")
    assert h.apis[0].closed


async def test_sign_out_waits_for_a_sign_in_in_progress():
    h = Harness()
    h.gate = asyncio.Event()
    signing_in = asyncio.create_task(h.service.sign_in("me@example.com", "pw"))
    await asyncio.sleep(0)
    signing_out = asyncio.create_task(h.service.sign_out())
    await asyncio.sleep(0)
    h.gate.set()
    await asyncio.gather(signing_in, signing_out)
    assert h.credentials.saved is None and h.apis[0].closed
    with pytest.raises(CommandError, match="Not signed in"):
        await h.service.status()


async def test_close_disconnects():
    h = await signed_in()
    await h.service.close()
    assert h.apis[0].closed


async def test_account_without_car():
    h = Harness(cars=[])
    with pytest.raises(CommandError, match="No car"):
        await h.service.sign_in("me@example.com", "pw")
    assert h.apis[0].closed


async def test_status_and_sensors():
    h = await signed_in()
    assert (await h.service.status())["battery"]["soc"] == 90
    s = await h.service.sensors()
    assert s["charging"]["amp_range"] == [6, 32]
    assert s["charging"]["amp_limit"] == 16


async def test_car_details_are_read_once_per_session():
    h = await signed_in()
    await h.service.sensors()
    await h.service.sensors()
    assert h.apis[0].limit_reads == 1


async def test_unanswered_reads_are_missing_not_zero():
    h = await signed_in()

    async def timed_out_target():
        return TargetSocResponse()

    async def timed_out_amps():
        return AmpLimitResponse()

    h.car.get_target_soc = timed_out_target
    h.car.get_amp_limit = timed_out_amps
    s = await h.service.sensors()
    assert s["status"]["battery"]["target"] is None
    assert s["charging"]["amp_limit"] is None
    await h.service.set_target_soc(80)
    assert h.car.calls[-1][1] == (80, ChargeTargetLevelSettingType.CUSTOM)


STATUS_READS = {
    "get_availability": "online status", "get_battery": "battery", "get_exterior": "lock, doors and windows",
    "get_climate": "climate", "get_health": "car health", "get_weather": "outside temperature",
    "get_target_soc": "charge limit", "get_odometer": "odometer", "get_parked_location": "parked position",
}


def break_reads(h: Harness, *names: str, error: Exception | None = None) -> None:
    async def broken():
        raise error or NetworkError("Connection lost")

    for name in names:
        setattr(h.car, name, broken)


@pytest.mark.parametrize("read", STATUS_READS)
async def test_one_failed_reading_leaves_the_others(read):
    h = await signed_in()
    assert (await h.service.status())["unread"] == []
    break_reads(h, read)
    s = await h.service.status()
    assert s["unread"] == [STATUS_READS[read]]
    assert (s["battery"] is None) == (read == "get_battery")
    assert (s["locked"] is None) == (read == "get_exterior")
    assert (s["climate"] is None) == (read == "get_climate")
    if s["battery"]:
        assert s["battery"]["target"] == 90, "the last known limit stays"


async def test_a_refresh_where_nothing_arrives_fails():
    h = await signed_in()
    break_reads(h, *STATUS_READS)
    with pytest.raises(NetworkError, match="Connection lost"):
        await h.service.status()


async def test_a_reading_that_never_answers_is_given_up(monkeypatch):
    monkeypatch.setattr(car_service, "READ_TIMEOUT", 0.01)
    h = await signed_in()

    async def silent():
        await asyncio.Event().wait()

    h.car.get_climate = silent
    s = await h.service.status()
    assert s["unread"] == ["climate"] and s["locked"] is True


async def test_sensors_show_what_arrived():
    h = await signed_in()
    break_reads(h, "get_amp_limit", "get_charge_timer", "get_mycars", "get_odometer")
    s = await h.service.sensors()
    assert s["unread"] == ["odometer", "amp limit", "charge timer", "car details"]
    assert s["charging"] == {"amp_limit": None, "timer": None, "amp_range": None}
    assert s["car"] is None and s["distance"] is None
    assert s["status"]["battery"]["soc"] == 90


async def test_new_target_shows_in_live_updates():
    h = await signed_in()
    await h.service.status()
    await h.service.set_target_soc(70)
    h.car.stream = [fakes.battery()]
    await h.service.live(True)
    await asyncio.sleep(0.01)
    assert [d["target"] for e, d in h.events if e == "battery"] == [70]


async def test_climate_start_maps_heat_levels():
    h = await signed_in()
    assert await h.service.climate_start({"fl": 3, "rl": 1}, 2) == {"sent": "sent"}
    name, _, kw = h.car.calls[0]
    assert name == "start_climate"
    assert kw["front_left_seat"] == HeatingIntensity.LEVEL3 and kw["rear_left_seat"] == HeatingIntensity.LEVEL1
    assert kw["front_right_seat"] == HeatingIntensity.OFF and kw["steering_wheel"] == HeatingIntensity.LEVEL2
    await h.service.climate_start({}, 0)
    assert h.car.calls[1][2]["steering_wheel"] == HeatingIntensity.OFF


async def test_climate_start_rejects_bad_heat():
    h = await signed_in()
    for seats, wheel in (({"fl": -1}, 0), ({"fl": 4}, 0), ({}, 5), ({"boot": 1}, 0)):
        with pytest.raises(CommandError):
            await h.service.climate_start(seats, wheel)
    assert h.car.calls == []


async def test_simple_commands_reach_the_car():
    h = await signed_in()
    for cmd in ("climate_stop", "lock", "unlock", "flash", "close_windows"):
        await getattr(h.service, cmd)()
    assert [c[0] for c in h.car.calls] == ["stop_climate", "lock", "unlock", "honk_flash", "close_windows"]
    assert h.car.calls[3][1] == (HonkFlashAction.FLASH,)


async def test_refused_command_explains_why():
    h = await signed_in()
    h.car.answer = fakes.invocation(InvocationStatus.CAR_OFFLINE)
    with pytest.raises(CommandError, match="The car is offline"):
        await h.service.unlock()


async def test_commands_polestar_did_not_answer_are_refused():
    h = await signed_in()
    h.car.answer = SimpleNamespace(response=None)
    with pytest.raises(CommandError, match="No answer from Polestar"):
        await h.service.lock()

    async def no_status(amps):
        return AmpLimitResponse()

    h.car.set_amp_limit = no_status
    with pytest.raises(CommandError, match=r"Refused by the car \(code 0\)"):
        await h.service.set_amp_limit(10)
    h.car.chronos_code = 9999
    with pytest.raises(CommandError, match=r"Refused by the car \(unknown code 9999\)"):
        await h.service.delete_climate_timer("a")


async def test_amp_limit_needs_the_range_the_car_accepts(monkeypatch):
    monkeypatch.setattr(fakes.FakeLimits, "supported", False)
    h = await signed_in()
    with pytest.raises(CommandError, match="doesn't report the amp limits"):
        await h.service.set_amp_limit(10)
    assert h.car.calls == []


async def test_target_soc_keeps_the_cars_setting_type():
    h = await signed_in()
    await h.service.status()
    await h.service.set_target_soc(80)
    assert h.car.calls[-1][1] == (80, ChargeTargetLevelSettingType.CUSTOM)
    await h.service.set_target_soc(40)
    assert h.car.calls[-1][1][0] == 40
    for bad in (30, 75, 110, 80.0, True, "80"):
        with pytest.raises(CommandError, match="40–100"):
            await h.service.set_target_soc(bad)


async def test_amp_limit():
    h = await signed_in()
    assert await h.service.set_amp_limit(10) == {"sent": "ok"}
    assert h.car.calls[-1][1] == (10,)
    for bad in (5, 33):
        with pytest.raises(CommandError, match="6–32 A"):
            await h.service.set_amp_limit(bad)
    assert len(h.car.calls) == 1


async def test_charge_timer_parses_times():
    h = await signed_in()
    await h.service.set_charge_timer("01:30", "06:45", True)
    timer = h.car.calls[-1][1][0]
    assert (timer.start.hour, timer.start.minute, timer.stop.hour, timer.stop.minute) == (1, 30, 6, 45)
    assert timer.activated is True and timer.start.time_zone is not None
    with pytest.raises(CommandError, match="Invalid time"):
        await h.service.set_charge_timer("25:00", "06:00", True)


async def test_parked_location():
    h = await signed_in()
    assert await h.service.location() == {"lat": 50.85, "lon": 4.35, "heading": 35, "altitude": 52, "speed": 3, "updated": 1795780000}


async def test_new_climate_timer_takes_the_first_free_index():
    h = await signed_in()
    h.car.timers = [ParkingClimateTimer(timer_id="a", index=0)]
    assert await h.service.set_climate_timer(7, 40, True, [5, 1, 2, 3, 4]) == {"sent": "sent"}
    t = h.car.calls[-1][1][0]
    assert (t.timer_id, t.index, t.ready_at_hour, t.ready_at_minute, t.activated, t.repeat) == ("", 1, 7, 40, True, True)
    assert [int(d) for d in t.weekdays] == [1, 2, 3, 4, 5]


async def test_editing_a_timer_keeps_its_index():
    h = await signed_in()
    h.car.timers = [ParkingClimateTimer(timer_id="a", index=0), ParkingClimateTimer(timer_id="b", index=3)]
    await h.service.set_climate_timer(6, 5, False, [], id="b")
    t = h.car.calls[-1][1][0]
    assert (t.timer_id, t.index, t.repeat, t.weekdays) == ("b", 3, False, ())


async def test_timer_validation_and_refusal():
    h = await signed_in()
    with pytest.raises(CommandError, match="Invalid time"):
        await h.service.set_climate_timer(24, 0, True, [])
    with pytest.raises(CommandError, match="Invalid time"):
        await h.service.set_climate_timer("7", 0.5, True, [])
    for bad in ([0], [8], ["1"], [True], 1):
        with pytest.raises(CommandError, match="Weekdays"):
            await h.service.set_climate_timer(7, 0, True, bad)
    with pytest.raises(CommandError, match="no longer exists"):
        await h.service.set_climate_timer(7, 0, True, [], id="gone")
    h.car.chronos_code = 0
    with pytest.raises(CommandError, match="Refused"):
        await h.service.delete_climate_timer("a")


async def test_climate_timers_list():
    h = await signed_in()
    h.car.timers = [ParkingClimateTimer(timer_id="a", index=0, ready_at_hour=7, ready_at_minute=40, activated=True,
                                        repeat=True, weekdays=(Weekday.MONDAY, Weekday.FRIDAY))]
    assert await h.service.climate_timers() == [
        {"id": "a", "index": 0, "hour": 7, "minute": 40, "active": True, "weekdays": [1, 5]},
    ]


async def test_status_reports_usage():
    h = await signed_in()
    assert (await h.service.status())["usage"] == "abandoned"


async def test_status_reports_odometer_and_parked_spot():
    h = await signed_in()
    s = await h.service.status()
    assert s["odometer_km"] == 48213.0
    assert (s["parked"]["lat"], s["parked"]["lon"]) == (50.85, 4.35)


def stream_log(caplog) -> list[str]:
    return [r.getMessage() for r in caplog.records if r.getMessage().startswith("Live battery stream")]


async def test_live_stream_emits_battery_then_ends(caplog):
    caplog.set_level("INFO")
    h = await signed_in()
    h.car.stream = [fakes.battery(charge_level=40.0), fakes.battery(charge_level=41.0)]
    assert await h.service.live(True) == {"live": True}
    await asyncio.sleep(0.01)
    assert [d["soc"] for e, d in h.events if e == "battery"] == [40, 41]
    assert h.events[-1] == ("live_ended", {"error": None})
    assert await h.service.live(False) == {"live": False}
    assert stream_log(caplog) == [
        "Live battery stream started",
        "Live battery stream ended on its own after 2 updates, quiet for the last 0 s",
    ]


async def test_live_stream_error_is_reported(caplog):
    caplog.set_level("INFO")
    h = await signed_in()
    h.car.stream_error = RuntimeError("stream broke")
    await h.service.live(True)
    await asyncio.sleep(0.01)
    assert h.events[-1] == ("live_ended", {"error": "stream broke"})
    assert stream_log(caplog)[-1].startswith("Live battery stream failed after 0 updates")


async def test_live_off_cancels_a_running_stream(caplog):
    caplog.set_level("INFO")
    h = await signed_in()

    async def endless():
        while True:
            await asyncio.sleep(1)
            yield fakes.battery()

    h.car.stream_battery = endless
    await h.service.live(True)
    # Let the stream start, so it is cancelled mid-read.
    await asyncio.sleep(0.01)
    assert await h.service.live(False) == {"live": False}
    assert h.events == [("live_ended", {"error": None})]
    assert stream_log(caplog)[-1].startswith("Live battery stream stopped by the app after 0 updates")


async def test_a_new_sign_in_ends_the_live_stream_and_says_so():
    h = await signed_in()

    async def endless():
        while True:
            await asyncio.sleep(1)
            yield fakes.battery()

    h.car.stream_battery = endless
    await h.service.live(True)
    await asyncio.sleep(0.01)
    await h.service.sign_in("other@example.com", "pw")
    assert h.events == [("live_ended", {"error": None})]
