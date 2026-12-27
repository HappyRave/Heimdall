from __future__ import annotations

import asyncio
import dataclasses
import functools
import logging
import re
import time
from collections.abc import Awaitable, Callable
from datetime import datetime

from polestar_api import PolestarApi
from polestar_api.exceptions import AuthError, MfaRequiredError
from polestar_api.models.charging import (
    BatteryChargeTimer,
    ChargeTargetLevelSettingType,
    DailyTime,
    TargetSocResponse,
    TimeZoneOffset,
)
from polestar_api.models.climatization import HeatingIntensity
from polestar_api.models.common import CHRONOS_SUCCESS_STATES, ChronosStatus, ResponseStatusCode, Weekday
from polestar_api.models.honkflash import HonkFlashAction
from polestar_api.models.invocation import InvocationStatus
from polestar_api.models.parking_climate_timer import ParkingClimateTimer

from . import snapshot
from .command_error import CommandError
from .readings import Readings

log = logging.getLogger(__name__)

# Seconds one reading may take. A refresh takes two rounds, within the 90 s the app waits.
READ_TIMEOUT = 40

ACCEPTED = {InvocationStatus.SENT, InvocationStatus.DELIVERED, InvocationStatus.SUCCESS}
REFUSALS = {
    InvocationStatus.CAR_OFFLINE: "The car is offline",
    InvocationStatus.DELIVERY_TIMEOUT: "The car didn't answer in time",
    InvocationStatus.RESPONSE_TIMEOUT: "The car didn't answer in time",
    InvocationStatus.NOT_ALLOWED_PRIVACY_ENABLED: "Not allowed: privacy mode is on in the car",
    InvocationStatus.NOT_ALLOWED_WRONG_USAGE_MODE: "Not allowed while the car is in use",
    InvocationStatus.NOT_ALLOWED_CONFLICTING_INVOCATION: "Another command is still running",
}
LEVELS = [HeatingIntensity.OFF, HeatingIntensity.LEVEL1, HeatingIntensity.LEVEL2, HeatingIntensity.LEVEL3]
SEATS = {"fl", "fr", "rl", "rr"}
TIME = re.compile(r"^([01]\d|2[0-3]):([0-5]\d)$")


def _login_rejected(e: AuthError) -> bool:
    """Whether Polestar turned the email and password down, rather than its login failing.
    The library tells the two apart only by message."""
    return isinstance(e, MfaRequiredError) or str(e) == "Invalid username or password"


def _forgets_a_rejected_login(read_or_command):
    """For a read or command on the car. When the library's fallback login finds the password
    no longer works (changed elsewhere), the login is forgotten at once: every later poll would
    send it again and could lock the Polestar ID."""

    @functools.wraps(read_or_command)
    async def run(self: CarService, *args, **kwargs):
        api = self._api
        try:
            return await read_or_command(self, *args, **kwargs)
        except AuthError as e:
            if not _login_rejected(e):
                raise
            await self._forget_rejected_login(api, e)
            raise CommandError("Polestar no longer accepts the saved password; sign in again") from e

    return run


def _invocation(response) -> dict:
    r = response.response
    if r is None:
        raise CommandError("No answer from Polestar")
    if r.status not in ACCEPTED:
        raise CommandError(REFUSALS.get(r.status, f"Refused by the car ({r.status.name.lower()})"))
    return {"sent": r.status.name.lower()}


def _chronos(response) -> dict:
    s = response.response_status
    if s is None or s.status != ResponseStatusCode.SUCCESS:
        raise CommandError(f"Refused by the car (code {0 if s is None else s.status_code})")
    return {"sent": "ok"}


def _chronos_code(code: int) -> dict:
    try:
        status = ChronosStatus(code)
    except ValueError:
        raise CommandError(f"Refused by the car (unknown code {code})") from None
    if status not in CHRONOS_SUCCESS_STATES:
        raise CommandError(f"Refused by the car ({status.name.lower()})")
    return {"sent": status.name.lower()}


def _daily_time(text: str, zone: TimeZoneOffset) -> DailyTime:
    m = TIME.match(text)
    if m is None:
        raise CommandError(f"Invalid time {text!r}, expected HH:MM")
    return DailyTime(hour=int(m[1]), minute=int(m[2]), time_zone=zone)


def _is_int(v) -> bool:
    # JSON true/false arrive as bools, which Python also counts as ints.
    return isinstance(v, int) and not isinstance(v, bool)


def _heat(level: int) -> HeatingIntensity:
    if not _is_int(level) or not 0 <= level <= 3:
        raise CommandError(f"Heat level must be 0–3, got {level!r}")
    return LEVELS[level]


class CarService:
    def __init__(self, credentials, tokens, emit: Callable[[str, dict], None], api_factory=PolestarApi) -> None:
        self._credentials = credentials
        self._tokens = tokens
        self._emit = emit
        self._api_factory = api_factory
        # Start, sign-in and sign-out each replace the session; they must not interleave.
        self._session = asyncio.Lock()
        # Two timer writes at once would pick the same free slot on the car.
        self._timer_writes = asyncio.Lock()
        self._api = None
        self._car = None
        self._target: TargetSocResponse | None = None
        self._details = None
        self._live_task: asyncio.Task | None = None

    # -- Session

    async def start(self) -> dict:
        """Signs in with the saved login. A rejected login means signed out; any other failure
        (no network yet, Polestar or its login page down) is raised so the app can try again
        later."""
        async with self._session:
            saved = self._credentials.load()
            if saved is None:
                return {"signed_in": False, "email": None}
            try:
                await self._connect(*saved)
            except AuthError as e:
                if not _login_rejected(e):
                    raise
                # Forgotten, so retries can't lock the Polestar ID with a stale password.
                log.warning("Saved login rejected, forgetting it: %s", e)
                self._credentials.clear()
                self._tokens.clear()
                return {"signed_in": False, "email": saved[0]}
            return {"signed_in": True, "email": saved[0]}

    async def sign_in(self, email: str, password: str) -> dict:
        async with self._session:
            # A token kept from an earlier login may belong to another account. The running
            # session keeps its own copy, so it carries on if this login fails.
            self._tokens.clear()
            await self._connect(email, password)
            self._credentials.save(email, password)
            return {"signed_in": True, "email": email}

    async def sign_out(self) -> dict:
        async with self._session:
            await self._disconnect()
            self._credentials.clear()
            self._tokens.clear()
            return {"signed_in": False, "email": None}

    async def close(self) -> None:
        async with self._session:
            await self._disconnect()

    async def _forget_rejected_login(self, api, e: AuthError) -> None:
        """Signs out of the session `api` belongs to and tells the app. Reads that fail together
        all land here; only the first finds `api` still current."""
        async with self._session:
            if api is None or self._api is not api:
                return
            saved = self._credentials.load()
            log.warning("Polestar rejected the saved login mid-session, forgetting it: %s", e)
            await self._disconnect()
            self._credentials.clear()
            self._tokens.clear()
        self._emit("signed_out", {"email": saved[0] if saved else None})

    async def _connect(self, email: str, password: str) -> None:
        """Signs in, and only once that worked replaces the current session."""
        api = self._api_factory(email=email, password=password, token_store=self._tokens)
        try:
            await api.async_init()
            cars = await api.get_vehicles()
            if not cars:
                raise CommandError("No car on this Polestar ID")
        except BaseException:
            await api.close()
            raise
        await self._disconnect()
        self._api, self._car = api, cars[0]

    async def _disconnect(self) -> None:
        await self.live(False)
        if self._api is not None:
            await self._api.close()
        self._api = self._car = self._target = self._details = None

    def _vehicle(self):
        if self._car is None:
            raise CommandError("Not signed in")
        return self._car

    # -- Reads

    async def _read(self, extra: dict[str, Callable[[], Awaitable]]) -> tuple[Readings, list, list[str]]:
        """The status readings plus the `extra` reads, all in one parallel round. A read that
        fails gives None, and its name in the last list; it raises only when they all fail."""
        car = self._vehicle()
        failed: dict[str, Exception] = {}

        async def attempt(name: str, read: Callable[[], Awaitable]):
            try:
                async with asyncio.timeout(READ_TIMEOUT):
                    return await read()
            except (AuthError, CommandError):
                # The login or the session is gone, which no other read survives.
                raise
            except TimeoutError:
                failed[name] = CommandError("Polestar didn't answer in time")
            except Exception as e:
                failed[name] = e
            log.warning("Can't read the %s: %r", name, failed[name])
            return None

        # One call first, so an expired login is renewed once rather than by every parallel read.
        availability = await attempt("online status", car.get_availability)
        reads = {
            "battery": car.get_battery, "lock, doors and windows": car.get_exterior, "climate": car.get_climate,
            "car health": car.get_health, "outside temperature": car.get_weather, "charge limit": car.get_target_soc,
        } | extra
        battery, exterior, climate, health, weather, target, *more = await asyncio.gather(
            *(attempt(name, read) for name, read in reads.items()),
        )
        names = ["online status", *reads]
        if len(failed) == len(names):
            raise failed[names[0]]
        if "charge limit" not in failed:
            self._target = target
        unread = [name for name in names if name in failed]
        return Readings(battery, exterior, climate, health, weather, availability, self._target), more, unread

    async def _car_details(self) -> dict:
        """What never changes for a car (model, software, amp range), read once per session."""
        if self._details is None:
            car = self._vehicle()
            info, limits = await asyncio.gather(car.get_mycars(), self._api.get_charge_amp_limits(car.vin))
            self._details = {
                "info": info,
                "amp_range": None if limits is None or not limits.supported else (limits.min_amps, limits.max_amps),
            }
        return self._details

    @_forgets_a_rejected_login
    async def status(self) -> dict:
        car = self._vehicle()
        readings, (odometer, parked), unread = await self._read(
            {"odometer": car.get_odometer, "parked position": car.get_parked_location},
        )
        data = snapshot.status(readings)
        data["unread"] = unread
        data["odometer_km"] = snapshot.odometer_km(odometer)
        data["parked"] = snapshot.location(parked)
        return data

    @_forgets_a_rejected_login
    async def sensors(self) -> dict:
        car = self._vehicle()
        readings, (odometer, amp, timer, details), unread = await self._read({
            "odometer": car.get_odometer, "amp limit": car.get_amp_limit,
            "charge timer": car.get_charge_timer, "car details": self._car_details,
        })
        details = details or {"info": None, "amp_range": None}
        # The library answers 0 when the car doesn't reply in time; 0 A is never a real limit.
        amps = None if amp is None else amp.amperage_limit or None
        data = snapshot.sensors(readings, odometer, amps, timer, details["info"])
        data["unread"] = unread
        data["charging"]["amp_range"] = None if details["amp_range"] is None else list(details["amp_range"])
        return data

    # -- Commands

    @_forgets_a_rejected_login
    async def climate_start(self, seats: dict, wheel: int) -> dict:
        unknown = set(seats) - SEATS
        if unknown:
            raise CommandError(f"Unknown seats {sorted(unknown)}")
        heat = {key: _heat(seats.get(key, 0)) for key in SEATS}
        return _invocation(await self._vehicle().start_climate(
            front_left_seat=heat["fl"], front_right_seat=heat["fr"],
            rear_left_seat=heat["rl"], rear_right_seat=heat["rr"],
            steering_wheel=_heat(wheel),
        ))

    @_forgets_a_rejected_login
    async def climate_stop(self) -> dict:
        return _invocation(await self._vehicle().stop_climate())

    @_forgets_a_rejected_login
    async def lock(self) -> dict:
        return _invocation(await self._vehicle().lock())

    @_forgets_a_rejected_login
    async def unlock(self) -> dict:
        return _invocation(await self._vehicle().unlock())

    @_forgets_a_rejected_login
    async def flash(self) -> dict:
        return _invocation(await self._vehicle().honk_flash(HonkFlashAction.FLASH))

    @_forgets_a_rejected_login
    async def close_windows(self) -> dict:
        return _invocation(await self._vehicle().close_windows())

    @_forgets_a_rejected_login
    async def set_target_soc(self, level: int) -> dict:
        if not _is_int(level) or not 40 <= level <= 100 or level % 10:
            raise CommandError(f"Charge limit must be 40–100% in steps of 10, got {level}")
        t = self._target
        # An unanswered read comes back as UNSPECIFIED, which the car won't accept as a setting type.
        kind = t.setting_type if t and t.setting_type != ChargeTargetLevelSettingType.UNSPECIFIED else ChargeTargetLevelSettingType.CUSTOM
        result = _chronos(await self._vehicle().set_target_soc(level, kind))
        # So live battery updates show the new limit before the next full read.
        self._target = dataclasses.replace(t, target_level=level, setting_type=kind) if t else TargetSocResponse(target_level=level, setting_type=kind)
        return result

    @_forgets_a_rejected_login
    async def set_amp_limit(self, amps: int) -> dict:
        amp_range = (await self._car_details())["amp_range"]
        if amp_range is None:
            raise CommandError("This car doesn't report the amp limits it accepts")
        low, high = amp_range
        if not _is_int(amps) or not low <= amps <= high:
            raise CommandError(f"Amp limit must be {low}–{high} A, got {amps!r}")
        return _chronos(await self._vehicle().set_amp_limit(amps))

    @_forgets_a_rejected_login
    async def set_charge_timer(self, start: str, stop: str, active: bool) -> dict:
        offset = datetime.now().astimezone().utcoffset()
        zone = TimeZoneOffset(offset_minutes=int(offset.total_seconds() // 60))
        timer = BatteryChargeTimer(start=_daily_time(start, zone), stop=_daily_time(stop, zone), activated=active)
        return _chronos(await self._vehicle().set_charge_timer(timer))

    @_forgets_a_rejected_login
    async def location(self) -> dict | None:
        return snapshot.location(await self._vehicle().get_parked_location())

    # -- Climate timers

    @_forgets_a_rejected_login
    async def climate_timers(self) -> list[dict]:
        return [snapshot.timer(t) for t in await self._vehicle().get_climate_timers()]

    @_forgets_a_rejected_login
    async def set_climate_timer(self, hour: int, minute: int, active: bool, weekdays: list[int], id: str = "") -> dict:
        if not (_is_int(hour) and _is_int(minute) and 0 <= hour <= 23 and 0 <= minute <= 59):
            raise CommandError(f"Invalid time {hour!r}:{minute!r}")
        if not isinstance(weekdays, list) or not all(_is_int(d) and 1 <= d <= 7 for d in weekdays):
            raise CommandError("Weekdays go from 1 (Monday) to 7 (Sunday)")
        days = tuple(Weekday(d) for d in sorted(set(weekdays)))
        async with self._timer_writes:
            existing = await self._vehicle().get_climate_timers()
            mine = next((t for t in existing if t.timer_id == id), None) if id else None
            if id and mine is None:
                raise CommandError("That timer no longer exists on the car")
            used = {t.index for t in existing}
            index = mine.index if mine else next(i for i in range(len(existing) + 1) if i not in used)
            timer = ParkingClimateTimer(
                timer_id=id, index=index, ready_at_hour=hour, ready_at_minute=minute,
                activated=active, repeat=bool(days), weekdays=days,
            )
            return _chronos_code(await self._vehicle().set_climate_timer(timer))

    @_forgets_a_rejected_login
    async def delete_climate_timer(self, id: str) -> dict:
        async with self._timer_writes:
            return _chronos_code(await self._vehicle().delete_climate_timer(id))

    # -- Live battery stream

    async def live(self, on: bool) -> dict:
        if on and self._live_task is None:
            self._vehicle()
            self._live_task = asyncio.create_task(self._stream())
        elif not on and self._live_task is not None:
            task, self._live_task = self._live_task, None
            task.cancel()
            await asyncio.gather(task, return_exceptions=True)
        return {"live": self._live_task is not None}

    async def _stream(self) -> None:
        error = None
        # The library also ends the stream quietly when the connection drops after an update.
        how = "ended on its own"
        updates, last = 0, time.monotonic()
        log.info("Live battery stream started")
        try:
            async for b in self._vehicle().stream_battery():
                updates, last = updates + 1, time.monotonic()
                self._emit("battery", snapshot.battery(b, self._target))
        except asyncio.CancelledError:
            how = "stopped by the app"
            raise
        except Exception as e:
            log.exception("Live battery stream failed")
            how = "failed"
            error = str(e)
        finally:
            log.info("Live battery stream %s after %d updates, quiet for the last %d s", how, updates, time.monotonic() - last)
            # Every end is told, a cancelled one too, so the app never counts on a stream that's gone.
            if self._live_task is asyncio.current_task():
                self._live_task = None
            self._emit("live_ended", {"error": error})
