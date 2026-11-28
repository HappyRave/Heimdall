from __future__ import annotations

import asyncio
import logging
import re
from collections.abc import Callable
from datetime import datetime

from polestar_api import PolestarApi
from polestar_api.models.charging import BatteryChargeTimer, ChargeTargetLevelSettingType, DailyTime, TimeZoneOffset
from polestar_api.models.climatization import HeatingIntensity
from polestar_api.models.common import CHRONOS_SUCCESS_STATES, ChronosStatus, ResponseStatusCode, Weekday
from polestar_api.models.parking_climate_timer import ParkingClimateTimer
from polestar_api.models.honkflash import HonkFlashAction
from polestar_api.models.invocation import InvocationStatus

from . import snapshot
from .command_error import CommandError
from .readings import Readings

log = logging.getLogger(__name__)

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
TIME = re.compile(r"^([01]\d|2[0-3]):([0-5]\d)$")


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
        status = ChronosStatus.UNKNOWN_ERROR
    if status not in CHRONOS_SUCCESS_STATES:
        raise CommandError(f"Refused by the car ({status.name.lower()})")
    return {"sent": status.name.lower()}


def _daily_time(text: str, zone: TimeZoneOffset) -> DailyTime:
    m = TIME.match(text)
    if m is None:
        raise CommandError(f"Invalid time {text!r}, expected HH:MM")
    return DailyTime(hour=int(m[1]), minute=int(m[2]), time_zone=zone)


class CarService:
    def __init__(self, credentials, emit: Callable[[str, dict], None], api_factory=PolestarApi) -> None:
        self._credentials = credentials
        self._emit = emit
        self._api_factory = api_factory
        self._api = None
        self._car = None
        self._target = None
        self._live_task: asyncio.Task | None = None

    # -- Session

    async def start(self) -> dict:
        saved = self._credentials.load()
        if saved is None:
            return {"signed_in": False, "email": None}
        await self._connect(*saved)
        return {"signed_in": True, "email": saved[0]}

    async def sign_in(self, email: str, password: str) -> dict:
        await self._connect(email, password)
        self._credentials.save(email, password)
        return {"signed_in": True, "email": email}

    async def sign_out(self) -> dict:
        await self._disconnect()
        self._credentials.clear()
        return {"signed_in": False, "email": None}

    async def _connect(self, email: str, password: str) -> None:
        await self._disconnect()
        api = self._api_factory(email=email, password=password)
        await api.async_init()
        cars = await api.get_vehicles()
        if not cars:
            await api.close()
            raise CommandError("No car on this Polestar ID")
        self._api, self._car = api, cars[0]

    async def _disconnect(self) -> None:
        await self.live(False)
        if self._api is not None:
            await self._api.close()
        self._api = self._car = self._target = None

    def _vehicle(self):
        if self._car is None:
            raise CommandError("Not signed in")
        return self._car

    # -- Reads

    async def _readings(self) -> Readings:
        car = self._vehicle()
        battery, exterior, climate, health, weather, availability, target = await asyncio.gather(
            car.get_battery(), car.get_exterior(), car.get_climate(), car.get_health(),
            car.get_weather(), car.get_availability(), car.get_target_soc(),
        )
        self._target = target
        return Readings(battery, exterior, climate, health, weather, availability, target)

    async def status(self) -> dict:
        return snapshot.status(await self._readings())

    async def sensors(self) -> dict:
        car = self._vehicle()
        readings, odometer, amp, timer, info, limits = await asyncio.gather(
            self._readings(), car.get_odometer(), car.get_amp_limit(), car.get_charge_timer(),
            car.get_mycars(), self._api.get_charge_amp_limits(car.vin),
        )
        data = snapshot.sensors(readings, odometer, amp.amperage_limit, timer, info)
        data["charging"]["amp_range"] = None if limits is None or not limits.supported else [limits.min_amps, limits.max_amps]
        return data

    # -- Commands

    async def climate_start(self, seats: dict, wheel: int) -> dict:
        level = lambda key: LEVELS[seats.get(key, 0)]
        return _invocation(await self._vehicle().start_climate(
            front_left_seat=level("fl"), front_right_seat=level("fr"),
            rear_left_seat=level("rl"), rear_right_seat=level("rr"),
            steering_wheel=LEVELS[wheel],
        ))

    async def climate_stop(self) -> dict:
        return _invocation(await self._vehicle().stop_climate())

    async def lock(self) -> dict:
        return _invocation(await self._vehicle().lock())

    async def unlock(self) -> dict:
        return _invocation(await self._vehicle().unlock())

    async def flash(self) -> dict:
        return _invocation(await self._vehicle().honk_flash(HonkFlashAction.FLASH))

    async def close_windows(self) -> dict:
        return _invocation(await self._vehicle().close_windows())

    async def set_target_soc(self, level: int) -> dict:
        if not 40 <= level <= 100 or level % 10:
            raise CommandError(f"Charge limit must be 40–100% in steps of 10, got {level}")
        kind = self._target.setting_type if self._target is not None else ChargeTargetLevelSettingType.CUSTOM
        return _chronos(await self._vehicle().set_target_soc(level, kind))

    async def set_amp_limit(self, amps: int) -> dict:
        return _chronos(await self._vehicle().set_amp_limit(amps))

    async def set_charge_timer(self, start: str, stop: str, active: bool) -> dict:
        offset = datetime.now().astimezone().utcoffset()
        zone = TimeZoneOffset(offset_minutes=int(offset.total_seconds() // 60))
        timer = BatteryChargeTimer(start=_daily_time(start, zone), stop=_daily_time(stop, zone), activated=active)
        return _chronos(await self._vehicle().set_charge_timer(timer))

    async def location(self) -> dict | None:
        return snapshot.location(await self._vehicle().get_parked_location())

    # -- Climate timers

    async def climate_timers(self) -> list[dict]:
        return [snapshot.timer(t) for t in await self._vehicle().get_climate_timers()]

    async def set_climate_timer(self, hour: int, minute: int, active: bool, weekdays: list[int], id: str = "") -> dict:
        if not (0 <= hour <= 23 and 0 <= minute <= 59):
            raise CommandError(f"Invalid time {hour}:{minute:02d}")
        days = tuple(Weekday(d) for d in sorted(set(weekdays)))
        if Weekday.UNSPECIFIED in days:
            raise CommandError("Weekdays go from 1 (Monday) to 7 (Sunday)")
        existing = await self._vehicle().get_climate_timers()
        mine = next((t for t in existing if t.timer_id == id), None) if id else None
        if id and mine is None:
            raise CommandError("That timer no longer exists on the car")
        index = mine.index if mine else next(i for i in range(len(existing) + 1) if i not in {t.index for t in existing})
        timer = ParkingClimateTimer(
            timer_id=id, index=index, ready_at_hour=hour, ready_at_minute=minute,
            activated=active, repeat=bool(days), weekdays=days,
        )
        return _chronos_code(await self._vehicle().set_climate_timer(timer))

    async def delete_climate_timer(self, id: str) -> dict:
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
        try:
            async for b in self._vehicle().stream_battery():
                self._emit("battery", snapshot.battery(b, self._target))
        except asyncio.CancelledError:
            raise
        except Exception as e:
            log.exception("Live battery stream failed")
            error = str(e)
        self._live_task = None
        self._emit("live_ended", {"error": error})
