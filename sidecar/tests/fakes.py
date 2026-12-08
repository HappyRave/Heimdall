from __future__ import annotations

import asyncio

from polestar_api.exceptions import AuthError, MfaRequiredError, NetworkError
from polestar_api.models.availability import Availability, AvailabilityStatus, UsageMode
from polestar_api.models.battery import Battery, ChargerConnectionStatus, ChargingStatus, ChargingType
from polestar_api.models.charging import (
    AmpLimitResponse,
    BatteryChargeTimer,
    ChargeTargetLevelSettingType,
    ChargeTimerResponse,
    DailyTime,
    TargetSocResponse,
)
from polestar_api.models.climate import ClimatizationInfo, ClimatizationRunningStatus
from polestar_api.models.climatization import ClimatizationResponse
from polestar_api.models.common import Coordinate, Location, ResponseStatus, ResponseStatusCode, Timestamp
from polestar_api.models.parking_climate_timer import ParkingClimateTimer
from polestar_api.models.exterior import (
    CentralLockStatus,
    DoorStatus,
    DoorsStatus,
    ExteriorStatus,
    LockStatus,
    OpenStatus,
    WindowStatus,
    WindowsStatus,
)
from polestar_api.models.health import Health, LowVoltageBatteryWarning, ServiceWarning, WasherFluidLevelWarning
from polestar_api.models.invocation import InvocationResponse, InvocationStatus
from polestar_api.models.mycars import CarDetails, MyCarEntry
from polestar_api.models.odometer import OdometerStatus
from polestar_api.models.weather import WeatherReport

CLOSED = OpenStatus.CLOSED


def battery(**kw) -> Battery:
    base = dict(
        timestamp=Timestamp(seconds=1795787736), charge_level=90.0, range_km=320, avg_consumption=22.0,
        charging_status=ChargingStatus.DONE, charger_connection_status=ChargerConnectionStatus.CONNECTED,
        charging_type=ChargingType.AC,
    )
    return Battery(**(base | kw))


def exterior(**kw) -> ExteriorStatus:
    doors = DoorsStatus(**{k: DoorStatus(open_status=CLOSED) for k in ("front_left", "front_right", "rear_left", "rear_right")})
    windows = WindowsStatus(**{k: WindowStatus(open_status=CLOSED) for k in ("front_left", "front_right", "rear_left", "rear_right")})
    base = dict(central_lock=CentralLockStatus(lock_status=LockStatus.LOCKED), doors=doors, windows=windows)
    return ExteriorStatus(**(base | kw))


def health(**kw) -> Health:
    base = dict(
        days_to_service=112, distance_to_service_km=11350, service_warning=ServiceWarning.NO_WARNING,
        washer_fluid_level_warning=WasherFluidLevelWarning.NO_WARNING,
        low_voltage_battery_warning=LowVoltageBatteryWarning.NO_WARNING,
    )
    return Health(**(base | kw))


def invocation(status: InvocationStatus = InvocationStatus.SENT) -> ClimatizationResponse:
    return ClimatizationResponse(response=InvocationResponse(status=status))


def chronos(ok: bool = True) -> TargetSocResponse:
    code = ResponseStatusCode.SUCCESS if ok else ResponseStatusCode.ERROR
    return TargetSocResponse(response_status=ResponseStatus(status=code, status_code=1 if ok else 0))


class FakeCar:
    vin = "VIN0001"

    def __init__(self) -> None:
        self.calls: list[tuple] = []
        self.answer = invocation()
        self.stream: list[Battery] = []
        self.stream_error: Exception | None = None
        self.timers: list[ParkingClimateTimer] = []
        self.chronos_code = 1

    async def get_battery(self):
        return battery()

    async def get_exterior(self):
        return exterior()

    async def get_climate(self):
        return ClimatizationInfo(running_status=ClimatizationRunningStatus.IDLE)

    async def get_health(self):
        return health()

    async def get_weather(self):
        return WeatherReport(temperature_celsius=1.8)

    async def get_availability(self):
        return Availability(availability_status=AvailabilityStatus.AVAILABLE, usage_mode=UsageMode.ABANDONED)

    async def get_target_soc(self):
        return TargetSocResponse(target_level=90, setting_type=ChargeTargetLevelSettingType.CUSTOM)

    async def get_odometer(self):
        return OdometerStatus(odometer_meters=48213000, trip_meter_manual_km=1204.6, trip_meter_automatic_km=12.4)

    async def get_amp_limit(self):
        return AmpLimitResponse(amperage_limit=16)

    async def get_charge_timer(self):
        return ChargeTimerResponse(timer=BatteryChargeTimer(start=DailyTime(hour=1, minute=0), stop=DailyTime(hour=6, minute=0), activated=False))

    async def get_mycars(self):
        return MyCarEntry(details=CarDetails(model_name="Polestar 2", model_year="2021", installed_software_version="5.4.2"))

    async def _record(self, name, *args, **kwargs):
        self.calls.append((name, args, kwargs))
        return self.answer

    async def start_climate(self, **kwargs):
        return await self._record("start_climate", **kwargs)

    async def stop_climate(self):
        return await self._record("stop_climate")

    async def lock(self):
        return await self._record("lock")

    async def unlock(self):
        return await self._record("unlock")

    async def honk_flash(self, action):
        return await self._record("honk_flash", action)

    async def close_windows(self):
        return await self._record("close_windows")

    async def set_target_soc(self, level, kind):
        self.calls.append(("set_target_soc", (level, kind), {}))
        return chronos()

    async def set_amp_limit(self, amps):
        self.calls.append(("set_amp_limit", (amps,), {}))
        return AmpLimitResponse(response_status=ResponseStatus(status=ResponseStatusCode.SUCCESS))

    async def set_charge_timer(self, timer):
        self.calls.append(("set_charge_timer", (timer,), {}))
        return ChargeTimerResponse(response_status=ResponseStatus(status=ResponseStatusCode.SUCCESS))

    async def get_parked_location(self):
        return Location(timestamp=Timestamp(seconds=1795780000), coordinate=Coordinate(longitude=4.35, latitude=50.85), heading=35, altitude=52, speed=3)

    async def get_climate_timers(self):
        return self.timers

    async def set_climate_timer(self, timer):
        self.calls.append(("set_climate_timer", (timer,), {}))
        return self.chronos_code

    async def delete_climate_timer(self, timer_id):
        self.calls.append(("delete_climate_timer", (timer_id,), {}))
        return self.chronos_code

    async def stream_battery(self):
        for b in self.stream:
            yield b
        if self.stream_error is not None:
            raise self.stream_error


class FakeLimits:
    supported = True
    min_amps = 6
    max_amps = 32


class FakeApi:
    def __init__(self, email: str, password: str, cars: list | None = None, token_store=None) -> None:
        self.email, self.password = email, password
        self.cars = [FakeCar()] if cars is None else cars
        self.token_store = token_store
        self.closed = False
        self.limit_reads = 0
        # Set by a test to hold the login open until released.
        self.gate: asyncio.Event | None = None

    async def async_init(self):
        if self.gate is not None:
            await self.gate.wait()
        # The messages the library raises.
        if self.password == "wrong":
            raise AuthError("Invalid username or password")
        if self.password == "mfa":
            raise MfaRequiredError("This account requires multi-factor authentication")
        if self.password == "login page down":
            raise AuthError("Keycloak login failed (status 503, page unknown)")
        if self.password == "offline":
            raise NetworkError("No network")

    async def get_vehicles(self):
        if self.password == "broken":
            raise RuntimeError("Vehicle list failed")
        return self.cars

    async def get_charge_amp_limits(self, vin):
        self.limit_reads += 1
        return FakeLimits()

    async def close(self):
        self.closed = True


class FakeCredentials:
    def __init__(self, saved: tuple[str, str] | None = None) -> None:
        self.saved = saved

    def load(self):
        return self.saved

    def save(self, email, password):
        self.saved = (email, password)

    def clear(self):
        self.saved = None


class FakeTokens:
    def __init__(self) -> None:
        self.cleared = 0

    async def load(self):
        return None

    async def save(self, tokens):
        pass

    def clear(self):
        self.cleared += 1
